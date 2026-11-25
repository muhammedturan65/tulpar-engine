//! HTTP State Management (Cookies) conforming to RFC 6265bis and PSL site isolation.

use crate::url::TulparUrl;
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};
use tulpar_security::PublicSuffixList;

/// Cookie SameSite policy per RFC 6265bis §5.3.7.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SameSite {
    Strict,
    Lax,
    None,
}

impl SameSite {
    pub fn parse(val: &str) -> Self {
        match val.trim().to_ascii_lowercase().as_str() {
            "strict" => Self::Strict,
            "none" => Self::None,
            _ => Self::Lax, // Default is Lax per modern RFC 6265bis
        }
    }
}

/// An individual HTTP cookie entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    pub secure: bool,
    pub http_only: bool,
    pub same_site: SameSite,
    pub max_age: Option<i64>,
    pub creation_time_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CookieError {
    MalformedSetCookie,
    PublicSuffixDomainRejected,
    DomainMismatch,
    SecureFlagOnInsecureOrigin,
}

impl fmt::Display for CookieError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MalformedSetCookie => write!(f, "Malformed Set-Cookie header"),
            Self::PublicSuffixDomainRejected => {
                write!(f, "Cannot set cookie for a public suffix domain")
            }
            Self::DomainMismatch => write!(f, "Cookie domain does not match request origin"),
            Self::SecureFlagOnInsecureOrigin => {
                write!(f, "Cannot set Secure cookie from insecure origin")
            }
        }
    }
}

impl std::error::Error for CookieError {}

impl Cookie {
    /// Parses a `Set-Cookie` header value received from `request_url`.
    pub fn parse_set_cookie(
        header_val: &str,
        request_url: &TulparUrl,
        psl: &PublicSuffixList,
    ) -> Result<Self, CookieError> {
        let mut parts = header_val.split(';');

        let name_value_part = parts.next().ok_or(CookieError::MalformedSetCookie)?.trim();
        let (name, value) = name_value_part
            .split_once('=')
            .ok_or(CookieError::MalformedSetCookie)?;
        let name = name.trim().to_string();
        let value = value.trim().to_string();

        if name.is_empty() {
            return Err(CookieError::MalformedSetCookie);
        }

        let mut domain_opt = None;
        let mut path_opt = None;
        let mut secure = false;
        let mut http_only = false;
        let mut same_site = SameSite::Lax;
        let mut max_age = None;

        for attr in parts {
            let attr = attr.trim();
            if attr.is_empty() {
                continue;
            }

            if let Some((k, v)) = attr.split_once('=') {
                let k_lower = k.trim().to_ascii_lowercase();
                let v_clean = v.trim();
                match k_lower.as_str() {
                    "domain" => {
                        let dom = v_clean.trim_start_matches('.').to_ascii_lowercase();
                        domain_opt = Some(dom);
                    }
                    "path" => {
                        path_opt = Some(v_clean.to_string());
                    }
                    "max-age" => {
                        if let Ok(ma) = v_clean.parse::<i64>() {
                            max_age = Some(ma);
                        }
                    }
                    "samesite" => {
                        same_site = SameSite::parse(v_clean);
                    }
                    _ => {}
                }
            } else {
                let attr_lower = attr.to_ascii_lowercase();
                match attr_lower.as_str() {
                    "secure" => secure = true,
                    "httponly" => http_only = true,
                    _ => {}
                }
            }
        }

        // Domain matching and PSL validation per RFC 6265bis §5.4
        let request_host = request_url.host.to_ascii_lowercase();
        let domain = match domain_opt {
            Some(dom) => {
                // Reject public suffix domains (e.g. .com, .co.uk, .github.io)
                if psl.find_public_suffix(&dom) == Some(dom.as_str()) {
                    return Err(CookieError::PublicSuffixDomainRejected);
                }

                // Check domain-match: request_host must end with dom
                if request_host != dom && !request_host.ends_with(&format!(".{}", dom)) {
                    return Err(CookieError::DomainMismatch);
                }
                dom
            }
            None => request_host.clone(),
        };

        // Path default per RFC 6265bis §5.1.4
        let path = match path_opt {
            Some(p) if p.starts_with('/') => p,
            _ => {
                let p = &request_url.path;
                match p.rfind('/') {
                    Some(0) => "/".to_string(),
                    Some(idx) => p[..idx].to_string(),
                    None => "/".to_string(),
                }
            }
        };

        // Secure flag validation: cannot set Secure cookie from non-secure origin
        if secure
            && request_url.scheme != "https"
            && request_host != "localhost"
            && request_host != "127.0.0.1"
        {
            return Err(CookieError::SecureFlagOnInsecureOrigin);
        }

        let creation_time_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        Ok(Self {
            name,
            value,
            domain,
            path,
            secure,
            http_only,
            same_site,
            max_age,
            creation_time_secs,
        })
    }

    /// Checks if this cookie is expired.
    pub fn is_expired(&self, current_time_secs: u64) -> bool {
        if let Some(ma) = self.max_age {
            if ma <= 0 {
                return true;
            }
            if current_time_secs > self.creation_time_secs + (ma as u64) {
                return true;
            }
        }
        false
    }

    /// Checks if this cookie domain-matches the target host per RFC 6265bis §5.1.3.
    pub fn domain_matches(&self, host: &str) -> bool {
        let h = host.to_ascii_lowercase();
        let d = self.domain.to_ascii_lowercase();
        h == d || h.ends_with(&format!(".{}", d))
    }

    /// Checks if this cookie path-matches the target path per RFC 6265bis §5.1.4.
    pub fn path_matches(&self, path: &str) -> bool {
        if path == self.path {
            return true;
        }
        if path.starts_with(&self.path)
            && (self.path.ends_with('/') || path[self.path.len()..].starts_with('/'))
        {
            return true;
        }
        false
    }
}

/// Thread-safe in-memory Cookie Jar maintaining origin and site-isolated cookies.
#[derive(Debug, Clone, Default)]
pub struct CookieJar {
    cookies: Vec<Cookie>,
}

impl CookieJar {
    pub fn new() -> Self {
        Self {
            cookies: Vec::new(),
        }
    }

    /// Stores a cookie from a Set-Cookie header.
    pub fn store_set_cookie(
        &mut self,
        header_val: &str,
        request_url: &TulparUrl,
        psl: &PublicSuffixList,
    ) -> Result<bool, CookieError> {
        let cookie = Cookie::parse_set_cookie(header_val, request_url, psl)?;

        // If max_age <= 0, remove matching cookie if exists
        if let Some(ma) = cookie.max_age {
            if ma <= 0 {
                self.cookies.retain(|c| {
                    !(c.name == cookie.name && c.domain == cookie.domain && c.path == cookie.path)
                });
                return Ok(true);
            }
        }

        // Replace existing matching cookie or insert new
        if let Some(pos) = self.cookies.iter().position(|c| {
            c.name == cookie.name && c.domain == cookie.domain && c.path == cookie.path
        }) {
            self.cookies[pos] = cookie;
        } else {
            self.cookies.push(cookie);
        }

        Ok(true)
    }

    /// Retrieves matching cookies formatted as an HTTP `Cookie: name=val; ...` string.
    pub fn get_cookie_header(
        &self,
        request_url: &TulparUrl,
        is_cross_origin: bool,
        is_safe_method: bool,
    ) -> Option<String> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let mut matching = Vec::new();

        for c in &self.cookies {
            if c.is_expired(now) {
                continue;
            }

            // Domain match
            if !c.domain_matches(&request_url.host) {
                continue;
            }

            // Path match
            if !c.path_matches(&request_url.path) {
                continue;
            }

            // Secure match
            if c.secure && !request_url.origin().is_secure() {
                continue;
            }

            // SameSite policy check
            if is_cross_origin {
                match c.same_site {
                    SameSite::Strict => continue,
                    SameSite::Lax => {
                        // Lax only sent on top-level safe (GET/HEAD) navigations
                        if !is_safe_method {
                            continue;
                        }
                    }
                    SameSite::None => {
                        // SameSite=None requires Secure
                        if !c.secure {
                            continue;
                        }
                    }
                }
            }

            matching.push(format!("{}={}", c.name, c.value));
        }

        if matching.is_empty() {
            None
        } else {
            Some(matching.join("; "))
        }
    }

    pub fn len(&self) -> usize {
        self.cookies.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cookies.is_empty()
    }

    pub fn clear(&mut self) {
        self.cookies.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cookie_parsing_and_attributes() {
        let psl = PublicSuffixList::default();
        let url = TulparUrl::parse("https://app.example.com/api/users").unwrap();

        let raw = "session=xyz123; Domain=example.com; Path=/api; Secure; HttpOnly; SameSite=Strict; Max-Age=3600";
        let cookie = Cookie::parse_set_cookie(raw, &url, &psl).unwrap();

        assert_eq!(cookie.name, "session");
        assert_eq!(cookie.value, "xyz123");
        assert_eq!(cookie.domain, "example.com");
        assert_eq!(cookie.path, "/api");
        assert!(cookie.secure);
        assert!(cookie.http_only);
        assert_eq!(cookie.same_site, SameSite::Strict);
        assert_eq!(cookie.max_age, Some(3600));
    }

    #[test]
    fn test_reject_public_suffix_cookie_domain() {
        let psl = PublicSuffixList::default();
        let url = TulparUrl::parse("https://site.co.uk/").unwrap();

        // Attempting to set cookie on public suffix ".co.uk" must be rejected per RFC 6265bis §5.4
        let res = Cookie::parse_set_cookie("id=bad; Domain=co.uk", &url, &psl);
        assert_eq!(res.unwrap_err(), CookieError::PublicSuffixDomainRejected);
    }

    #[test]
    fn test_cookie_jar_domain_and_path_matching() {
        let psl = PublicSuffixList::default();
        let mut jar = CookieJar::new();
        let url = TulparUrl::parse("https://example.com/app/index.html").unwrap();

        jar.store_set_cookie("user=alice; Domain=example.com; Path=/app", &url, &psl)
            .unwrap();

        // Matching path
        let hdr = jar.get_cookie_header(&url, false, true);
        assert_eq!(hdr, Some("user=alice".to_string()));

        // Non-matching path
        let other_url = TulparUrl::parse("https://example.com/other").unwrap();
        let hdr_other = jar.get_cookie_header(&other_url, false, true);
        assert_eq!(hdr_other, None);
    }
}
