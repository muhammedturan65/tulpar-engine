//! Public Suffix List (PSL) parser, rule evaluator, and site isolation engine.
//! Resolves Special Blocker R-005.

use std::collections::HashMap;

/// The category of a public suffix rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuffixKind {
    /// Standard ICANN Top-Level Domain or official registry suffix (e.g. .com, .co.uk, .com.tr).
    Icann,
    /// Private registry suffix operated by platforms (e.g. .github.io, .pages.dev).
    Private,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleEntry {
    pub kind: SuffixKind,
    pub is_wildcard: bool,
    pub is_exception: bool,
}

/// Evaluator for the Public Suffix List rules.
pub struct PublicSuffixList {
    rules: HashMap<String, RuleEntry>,
}

impl Default for PublicSuffixList {
    fn default() -> Self {
        Self::new_builtin()
    }
}

impl PublicSuffixList {
    pub fn new() -> Self {
        Self {
            rules: HashMap::new(),
        }
    }

    /// Initializes a compiled baseline list containing standard ICANN and private domains.
    pub fn new_builtin() -> Self {
        let mut psl = Self::new();
        // Common ICANN suffixes
        psl.add_rule("com", SuffixKind::Icann, false, false);
        psl.add_rule("org", SuffixKind::Icann, false, false);
        psl.add_rule("net", SuffixKind::Icann, false, false);
        psl.add_rule("edu", SuffixKind::Icann, false, false);
        psl.add_rule("gov", SuffixKind::Icann, false, false);
        psl.add_rule("uk", SuffixKind::Icann, false, false);
        psl.add_rule("co.uk", SuffixKind::Icann, false, false);
        psl.add_rule("police.uk", SuffixKind::Icann, false, false);
        psl.add_rule("tr", SuffixKind::Icann, false, false);
        psl.add_rule("com.tr", SuffixKind::Icann, false, false);
        psl.add_rule("org.tr", SuffixKind::Icann, false, false);
        psl.add_rule("edu.tr", SuffixKind::Icann, false, false);
        psl.add_rule("gov.tr", SuffixKind::Icann, false, false);
        psl.add_rule("bel.tr", SuffixKind::Icann, false, false);
        psl.add_rule("jp", SuffixKind::Icann, false, false);
        psl.add_rule("co.jp", SuffixKind::Icann, false, false);
        // IDN suffixes (e.g. .中国 in Punycode: xn--fiqs8s)
        psl.add_rule("xn--fiqs8s", SuffixKind::Icann, false, false);

        // Wildcard example: *.kawasaki.jp
        psl.add_rule("kawasaki.jp", SuffixKind::Icann, true, false);
        // Exception example: !city.kawasaki.jp
        psl.add_rule("city.kawasaki.jp", SuffixKind::Icann, false, true);

        // Private Suffixes (Platform domains)
        psl.add_rule("github.io", SuffixKind::Private, false, false);
        psl.add_rule("pages.dev", SuffixKind::Private, false, false);
        psl.add_rule("s3.amazonaws.com", SuffixKind::Private, false, false);

        psl
    }

    pub fn add_rule(
        &mut self,
        rule_str: &str,
        kind: SuffixKind,
        is_wildcard: bool,
        is_exception: bool,
    ) {
        let normalized = rule_str.trim().to_ascii_lowercase();
        self.rules.insert(
            normalized,
            RuleEntry {
                kind,
                is_wildcard,
                is_exception,
            },
        );
    }

    /// Finds the public suffix for a given host according to standard PSL matching algorithm.
    pub fn find_public_suffix<'a>(&self, host: &'a str) -> Option<&'a str> {
        let host = host.trim().trim_end_matches('.');
        if host.is_empty() {
            return None;
        }

        // Check if IP literal or localhost
        if host == "localhost" || is_ip_literal(host) {
            return None;
        }

        let labels: Vec<&str> = host.split('.').collect();
        if labels.is_empty() {
            return None;
        }

        let mut matched_suffix_len = 0;

        // Iterate suffixes from longest to shortest
        for i in 0..labels.len() {
            let candidate_suffix = labels[i..].join(".");
            let candidate_suffix_lower = candidate_suffix.to_ascii_lowercase();

            // Check exact exception rule
            if let Some(rule) = self.rules.get(&candidate_suffix_lower) {
                if rule.is_exception {
                    // For an exception rule, the public suffix is one label shorter
                    let suffix_labels = &labels[i + 1..];
                    let suffix_start_idx = host.len() - suffix_labels.join(".").len();
                    return Some(&host[suffix_start_idx..]);
                }
            }

            // Check exact match rule
            if let Some(rule) = self.rules.get(&candidate_suffix_lower) {
                if !rule.is_wildcard && !rule.is_exception {
                    let cur_len = labels.len() - i;
                    if cur_len > matched_suffix_len {
                        matched_suffix_len = cur_len;
                    }
                }
            }

            // Check parent wildcard rule
            if i + 1 < labels.len() {
                let parent_suffix = labels[i + 1..].join(".").to_ascii_lowercase();
                if let Some(rule) = self.rules.get(&parent_suffix) {
                    if rule.is_wildcard {
                        let cur_len = labels.len() - i;
                        if cur_len > matched_suffix_len {
                            matched_suffix_len = cur_len;
                        }
                    }
                }
            }
        }

        if matched_suffix_len > 0 {
            let suffix_labels = &labels[labels.len() - matched_suffix_len..];
            let suffix_str_len = suffix_labels.join(".").len();
            let start = host.len() - suffix_str_len;
            return Some(&host[start..]);
        }

        // Fail-closed safe fallback:
        // If no rule matches, treat the last label (top-level domain) as the suffix.
        // This ensures unknown domains are not incorrectly treated as belonging to the same site.
        if labels.len() > 1 {
            let last_label = labels[labels.len() - 1];
            let start = host.len() - last_label.len();
            Some(&host[start..])
        } else {
            None
        }
    }

    /// Extracts the registrable domain (eTLD+1) for a given host.
    pub fn get_registrable_domain<'a>(&self, host: &'a str) -> Option<&'a str> {
        let host = host.trim().trim_end_matches('.');
        if host.is_empty() {
            return None;
        }

        // IP literals and localhost are their own registrable domain
        if host == "localhost" || is_ip_literal(host) {
            return Some(host);
        }

        let suffix = self.find_public_suffix(host)?;
        if suffix.len() == host.len() {
            // The host is itself a public suffix, so it has no registrable domain!
            return None;
        }

        let host_without_suffix = &host[..host.len() - suffix.len()].trim_end_matches('.');
        let labels: Vec<&str> = host_without_suffix.split('.').collect();
        let last_label = labels.last()?;

        let total_len = last_label.len() + 1 + suffix.len();
        let start = host.len() - total_len;
        Some(&host[start..])
    }
}

fn is_ip_literal(host: &str) -> bool {
    // IPv4 check
    if host.split('.').count() == 4 && host.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return true;
    }
    // IPv6 check
    if host.starts_with('[') && host.ends_with(']') || host.contains(':') {
        return true;
    }
    false
}

/// Computes the Schemeful Site (Scheme + eTLD+1) for origin isolation.
pub fn get_schemeful_site(psl: &PublicSuffixList, scheme: &str, host: &str) -> String {
    let reg_domain = psl.get_registrable_domain(host).unwrap_or(host);
    format!(
        "{}://{}",
        scheme.to_ascii_lowercase(),
        reg_domain.to_ascii_lowercase()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_icann_domains() {
        let psl = PublicSuffixList::default();

        assert_eq!(psl.find_public_suffix("example.com"), Some("com"));
        assert_eq!(
            psl.get_registrable_domain("example.com"),
            Some("example.com")
        );
        assert_eq!(
            psl.get_registrable_domain("a.b.example.com"),
            Some("example.com")
        );

        assert_eq!(psl.find_public_suffix("api.finans.com.tr"), Some("com.tr"));
        assert_eq!(
            psl.get_registrable_domain("api.finans.com.tr"),
            Some("finans.com.tr")
        );

        assert_eq!(
            psl.find_public_suffix("portal.ankara.bel.tr"),
            Some("bel.tr")
        );
        assert_eq!(
            psl.get_registrable_domain("portal.ankara.bel.tr"),
            Some("ankara.bel.tr")
        );

        assert_eq!(
            psl.find_public_suffix("service.police.uk"),
            Some("police.uk")
        );
        assert_eq!(
            psl.get_registrable_domain("service.police.uk"),
            Some("service.police.uk")
        );
    }

    #[test]
    fn test_private_domains_isolation() {
        let psl = PublicSuffixList::default();

        // Critical security requirement: github.io is a Private Suffix!
        // user1.github.io and user2.github.io must NOT be the same site!
        assert_eq!(
            psl.find_public_suffix("tulpar.github.io"),
            Some("github.io")
        );
        assert_eq!(
            psl.get_registrable_domain("tulpar.github.io"),
            Some("tulpar.github.io")
        );
        assert_eq!(
            psl.get_registrable_domain("sub.tulpar.github.io"),
            Some("tulpar.github.io")
        );
        assert_eq!(
            psl.get_registrable_domain("malicious.github.io"),
            Some("malicious.github.io")
        );

        let site1 = get_schemeful_site(&psl, "https", "tulpar.github.io");
        let site2 = get_schemeful_site(&psl, "https", "malicious.github.io");
        assert_ne!(
            site1, site2,
            "Private suffix subdomains must have distinct Schemeful Sites!"
        );
    }

    #[test]
    fn test_wildcard_and_exceptions() {
        let psl = PublicSuffixList::default();

        // Wildcard *.kawasaki.jp
        assert_eq!(
            psl.find_public_suffix("foo.kawasaki.jp"),
            Some("foo.kawasaki.jp")
        );
        assert_eq!(
            psl.get_registrable_domain("bar.foo.kawasaki.jp"),
            Some("bar.foo.kawasaki.jp")
        );

        // Exception !city.kawasaki.jp
        assert_eq!(
            psl.find_public_suffix("city.kawasaki.jp"),
            Some("kawasaki.jp")
        );
        assert_eq!(
            psl.get_registrable_domain("city.kawasaki.jp"),
            Some("city.kawasaki.jp")
        );
    }

    #[test]
    fn test_idn_punycode_domains() {
        let psl = PublicSuffixList::default();

        // Punycode for Chinese IDN .中国 is xn--fiqs8s
        assert_eq!(
            psl.find_public_suffix("site.xn--fiqs8s"),
            Some("xn--fiqs8s")
        );
        assert_eq!(
            psl.get_registrable_domain("site.xn--fiqs8s"),
            Some("site.xn--fiqs8s")
        );
        assert_eq!(
            psl.get_registrable_domain("sub.site.xn--fiqs8s"),
            Some("site.xn--fiqs8s")
        );
    }

    #[test]
    fn test_ip_literals_and_localhost() {
        let psl = PublicSuffixList::default();

        assert_eq!(psl.find_public_suffix("localhost"), None);
        assert_eq!(psl.get_registrable_domain("localhost"), Some("localhost"));

        assert_eq!(psl.find_public_suffix("192.168.1.1"), None);
        assert_eq!(
            psl.get_registrable_domain("192.168.1.1"),
            Some("192.168.1.1")
        );

        assert_eq!(psl.find_public_suffix("[::1]"), None);
        assert_eq!(psl.get_registrable_domain("[::1]"), Some("[::1]"));
    }

    #[test]
    fn test_fail_closed_safe_fallback() {
        let psl = PublicSuffixList::default();

        // Unknown top-level domain .unknown
        // Fail-closed fallback treats .unknown as suffix, separating subdomains safely
        assert_eq!(psl.find_public_suffix("foo.unknown"), Some("unknown"));
        assert_eq!(
            psl.get_registrable_domain("foo.unknown"),
            Some("foo.unknown")
        );
        assert_eq!(
            psl.get_registrable_domain("sub.foo.unknown"),
            Some("foo.unknown")
        );
    }
}
