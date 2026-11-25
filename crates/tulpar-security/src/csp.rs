//! W3C Content Security Policy (CSP Level 3) & Mixed Content Evaluation.
//!
//! Evaluates fetch, script, style, and frame requests against CSP directives
//! and blocks insecure mixed content on secure origins.

use crate::origin::Origin;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CspDirective {
    DefaultSrc,
    ScriptSrc,
    StyleSrc,
    ConnectSrc,
    ImgSrc,
    FontSrc,
    FrameAncestors,
    ObjectSrc,
}

impl CspDirective {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::DefaultSrc => "default-src",
            Self::ScriptSrc => "script-src",
            Self::StyleSrc => "style-src",
            Self::ConnectSrc => "connect-src",
            Self::ImgSrc => "img-src",
            Self::FontSrc => "font-src",
            Self::FrameAncestors => "frame-ancestors",
            Self::ObjectSrc => "object-src",
        }
    }
}

impl std::str::FromStr for CspDirective {
    type Err = ();

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name.to_ascii_lowercase().as_str() {
            "default-src" => Ok(Self::DefaultSrc),
            "script-src" => Ok(Self::ScriptSrc),
            "style-src" => Ok(Self::StyleSrc),
            "connect-src" => Ok(Self::ConnectSrc),
            "img-src" => Ok(Self::ImgSrc),
            "font-src" => Ok(Self::FontSrc),
            "frame-ancestors" => Ok(Self::FrameAncestors),
            "object-src" => Ok(Self::ObjectSrc),
            _ => Err(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CspSource {
    SelfSource,
    NoneSource,
    UnsafeInline,
    UnsafeEval,
    Scheme(String),
    Host {
        scheme: Option<String>,
        host: String,
        port: Option<u16>,
    },
    WildcardHost(String), // e.g. *.example.com
    Wildcard,             // *
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentSecurityPolicy {
    pub default_src: Option<Vec<CspSource>>,
    pub script_src: Option<Vec<CspSource>>,
    pub style_src: Option<Vec<CspSource>>,
    pub connect_src: Option<Vec<CspSource>>,
    pub img_src: Option<Vec<CspSource>>,
    pub font_src: Option<Vec<CspSource>>,
    pub frame_ancestors: Option<Vec<CspSource>>,
    pub object_src: Option<Vec<CspSource>>,
}

impl ContentSecurityPolicy {
    /// Parses a `Content-Security-Policy` header value.
    pub fn parse(header_value: &str) -> Self {
        let mut policy = Self::default();

        for directive_part in header_value.split(';') {
            let trimmed = directive_part.trim();
            if trimmed.is_empty() {
                continue;
            }

            let mut tokens = trimmed.split_whitespace();
            let Some(name) = tokens.next() else { continue };
            let Ok(directive) = name.parse::<CspDirective>() else {
                continue;
            };

            let mut sources = Vec::new();
            for token in tokens {
                let token_clean = token.trim();
                if token_clean.eq_ignore_ascii_case("'self'") {
                    sources.push(CspSource::SelfSource);
                } else if token_clean.eq_ignore_ascii_case("'none'") {
                    sources.push(CspSource::NoneSource);
                } else if token_clean.eq_ignore_ascii_case("'unsafe-inline'") {
                    sources.push(CspSource::UnsafeInline);
                } else if token_clean.eq_ignore_ascii_case("'unsafe-eval'") {
                    sources.push(CspSource::UnsafeEval);
                } else if token_clean == "*" {
                    sources.push(CspSource::Wildcard);
                } else if token_clean.ends_with(':') && !token_clean.contains("://") {
                    // Scheme source (e.g. https:, data:)
                    sources.push(CspSource::Scheme(
                        token_clean.trim_end_matches(':').to_string(),
                    ));
                } else {
                    let mut item_scheme = None;
                    let mut host_part = token_clean;
                    if let Some((s, rem)) = token_clean.split_once("://") {
                        item_scheme = Some(s.to_ascii_lowercase());
                        host_part = rem;
                    }
                    let host_and_port = host_part.split(['/', '?', '#']).next().unwrap_or("");
                    if host_and_port.starts_with("*.") {
                        let suffix = host_and_port.trim_start_matches("*.").to_string();
                        sources.push(CspSource::WildcardHost(suffix));
                    } else if let Some((h, p)) = host_and_port.split_once(':') {
                        let port = p.parse::<u16>().ok();
                        sources.push(CspSource::Host {
                            scheme: item_scheme,
                            host: h.to_string(),
                            port,
                        });
                    } else {
                        sources.push(CspSource::Host {
                            scheme: item_scheme,
                            host: host_and_port.to_string(),
                            port: None,
                        });
                    }
                }
            }

            match directive {
                CspDirective::DefaultSrc => policy.default_src = Some(sources),
                CspDirective::ScriptSrc => policy.script_src = Some(sources),
                CspDirective::StyleSrc => policy.style_src = Some(sources),
                CspDirective::ConnectSrc => policy.connect_src = Some(sources),
                CspDirective::ImgSrc => policy.img_src = Some(sources),
                CspDirective::FontSrc => policy.font_src = Some(sources),
                CspDirective::FrameAncestors => policy.frame_ancestors = Some(sources),
                CspDirective::ObjectSrc => policy.object_src = Some(sources),
            }
        }

        policy
    }

    /// Evaluates if a given target URL is permitted for a directive by this policy.
    /// Follows CSP Level 3 directive fallback: if specific directive is not defined,
    /// falls back to `default-src`.
    pub fn is_allowed(
        &self,
        directive: CspDirective,
        target_url: &str,
        doc_origin: &Origin,
    ) -> bool {
        let sources = match directive {
            CspDirective::ScriptSrc => self.script_src.as_ref().or(self.default_src.as_ref()),
            CspDirective::StyleSrc => self.style_src.as_ref().or(self.default_src.as_ref()),
            CspDirective::ConnectSrc => self.connect_src.as_ref().or(self.default_src.as_ref()),
            CspDirective::ImgSrc => self.img_src.as_ref().or(self.default_src.as_ref()),
            CspDirective::FontSrc => self.font_src.as_ref().or(self.default_src.as_ref()),
            CspDirective::ObjectSrc => self.object_src.as_ref().or(self.default_src.as_ref()),
            CspDirective::FrameAncestors => self.frame_ancestors.as_ref(),
            CspDirective::DefaultSrc => self.default_src.as_ref(),
        };

        let Some(source_list) = sources else {
            // No directive restriction specified -> allowed by default
            return true;
        };

        // If 'none' is present, it denies everything
        if source_list.contains(&CspSource::NoneSource) {
            return false;
        }

        // Parse target URL components simply
        let (target_scheme, target_host, target_port) = parse_simple_url(target_url);

        for src in source_list {
            match src {
                CspSource::Wildcard => return true,
                CspSource::SelfSource => {
                    if let Origin::Tuple { scheme, host, port } = doc_origin {
                        if scheme == &target_scheme && host == &target_host {
                            let doc_port = *port;
                            let tgt_port =
                                target_port.unwrap_or(default_port_for_scheme(&target_scheme));
                            if doc_port == tgt_port {
                                return true;
                            }
                        }
                    }
                }
                CspSource::Scheme(scheme) => {
                    if scheme.eq_ignore_ascii_case(&target_scheme) {
                        return true;
                    }
                }
                CspSource::Host { scheme, host, port } => {
                    let host_matches = host.eq_ignore_ascii_case(&target_host);
                    let scheme_matches = scheme
                        .as_ref()
                        .is_none_or(|s| s.eq_ignore_ascii_case(&target_scheme));
                    let port_matches = match port {
                        Some(p) => {
                            let tgt_port =
                                target_port.unwrap_or(default_port_for_scheme(&target_scheme));
                            *p == tgt_port
                        }
                        None => true,
                    };
                    if host_matches && scheme_matches && port_matches {
                        return true;
                    }
                }
                CspSource::WildcardHost(domain_suffix)
                    if target_host.ends_with(domain_suffix)
                        && (target_host.len() == domain_suffix.len()
                            || target_host.as_bytes()
                                [target_host.len() - domain_suffix.len() - 1]
                                == b'.') =>
                {
                    return true;
                }
                _ => {}
            }
        }

        false
    }
}

fn parse_simple_url(url: &str) -> (String, String, Option<u16>) {
    let mut scheme = "http".to_string();
    let mut remainder = url;
    if let Some((s, rem)) = url.split_once("://") {
        scheme = s.to_ascii_lowercase();
        remainder = rem;
    }

    let host_and_port = remainder.split(['/', '?', '#']).next().unwrap_or("");
    if let Some((h, p)) = host_and_port.split_once(':') {
        let port = p.parse::<u16>().ok();
        (scheme, h.to_ascii_lowercase(), port)
    } else {
        (scheme, host_and_port.to_ascii_lowercase(), None)
    }
}

fn default_port_for_scheme(scheme: &str) -> u16 {
    match scheme {
        "https" => 443,
        "http" => 80,
        _ => 0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixedContentType {
    /// Active mixed content: Scripts, Fetch, XHR, WebSockets, iframes. Must be BLOCKED.
    Blockable,
    /// Passive mixed content: Images, audio, video.
    OptionallyBlockable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixedContentDecision {
    Allowed,
    BlockedActiveMixedContent,
    WarnPassiveMixedContent,
}

pub struct MixedContentChecker;

impl MixedContentChecker {
    /// Evaluates whether a subresource request violates W3C Mixed Content specification.
    pub fn evaluate(
        doc_origin: &Origin,
        target_url: &str,
        content_type: MixedContentType,
    ) -> MixedContentDecision {
        let Origin::Tuple { scheme, .. } = doc_origin else {
            return MixedContentDecision::Allowed;
        };

        // If the top-level document is NOT loaded over secure HTTPS, mixed content rules do not trigger
        if scheme != "https" {
            return MixedContentDecision::Allowed;
        }

        let (target_scheme, _, _) = parse_simple_url(target_url);

        // If target resource is also secure HTTPS or data URL, it is allowed
        if target_scheme == "https" || target_scheme == "data" {
            return MixedContentDecision::Allowed;
        }

        // Target is insecure (HTTP) while parent is HTTPS!
        match content_type {
            MixedContentType::Blockable => MixedContentDecision::BlockedActiveMixedContent,
            MixedContentType::OptionallyBlockable => MixedContentDecision::WarnPassiveMixedContent,
        }
    }
}
