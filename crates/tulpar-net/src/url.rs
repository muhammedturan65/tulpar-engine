//! WHATWG URL Standard implementation and Origin representations.

use std::fmt;
use std::net::Ipv4Addr;
use tulpar_security::PublicSuffixList;

/// Origin representation per WHATWG URL / HTML specifications.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Origin {
    /// Tuple origin consisting of scheme, host, and port.
    SchemeHostPort {
        scheme: String,
        host: String,
        port: u16,
    },
    /// Opaque origin (e.g. data: URLs, sandboxed iframes).
    Opaque(u64),
}

impl Origin {
    pub fn new(scheme: impl Into<String>, host: impl Into<String>, port: u16) -> Self {
        Self::SchemeHostPort {
            scheme: scheme.into().to_lowercase(),
            host: host.into().to_lowercase(),
            port,
        }
    }

    pub fn is_same_origin_with(&self, other: &Origin) -> bool {
        match (self, other) {
            (
                Self::SchemeHostPort {
                    scheme: s1,
                    host: h1,
                    port: p1,
                },
                Self::SchemeHostPort {
                    scheme: s2,
                    host: h2,
                    port: p2,
                },
            ) => s1 == s2 && h1 == h2 && p1 == p2,
            _ => false,
        }
    }

    pub fn is_secure(&self) -> bool {
        match self {
            Self::SchemeHostPort { scheme, host, .. } => {
                scheme == "https" || host == "localhost" || host == "127.0.0.1" || host == "::1"
            }
            Self::Opaque(_) => false,
        }
    }

    pub fn ascii_serialization(&self) -> String {
        match self {
            Self::SchemeHostPort { scheme, host, port } => {
                let default_port = match scheme.as_str() {
                    "http" => 80,
                    "https" => 443,
                    _ => 0,
                };
                if *port == default_port || *port == 0 {
                    format!("{}://{}", scheme, host)
                } else {
                    format!("{}://{}:{}", scheme, host, port)
                }
            }
            Self::Opaque(id) => format!("null-{}", id),
        }
    }
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.ascii_serialization())
    }
}

impl From<&Origin> for tulpar_security::Origin {
    fn from(orig: &Origin) -> Self {
        match orig {
            Origin::SchemeHostPort { scheme, host, port } => tulpar_security::Origin::Tuple {
                scheme: scheme.clone(),
                host: host.clone(),
                port: *port,
            },
            Origin::Opaque(id) => tulpar_security::Origin::Opaque(*id),
        }
    }
}

/// Parsed WHATWG URL representation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TulparUrl {
    pub scheme: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: String,
    pub port: u16,
    pub path: String,
    pub query: Option<String>,
    pub fragment: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlParseError {
    EmptyUrl,
    MissingScheme,
    InvalidScheme,
    MissingHost,
    InvalidPort,
    MalformedIpv6,
}

impl fmt::Display for UrlParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyUrl => write!(f, "URL string is empty"),
            Self::MissingScheme => write!(f, "Missing URL scheme"),
            Self::InvalidScheme => write!(f, "Invalid characters in URL scheme"),
            Self::MissingHost => write!(f, "Missing host in URL"),
            Self::InvalidPort => write!(f, "Invalid port number"),
            Self::MalformedIpv6 => write!(f, "Malformed IPv6 address"),
        }
    }
}

impl std::error::Error for UrlParseError {}

impl TulparUrl {
    /// Parses a URL string conforming to WHATWG URL parsing principles.
    pub fn parse(input: &str) -> Result<Self, UrlParseError> {
        let input = input.trim();
        if input.is_empty() {
            return Err(UrlParseError::EmptyUrl);
        }

        // 1. Extract fragment if any
        let (without_fragment, fragment) = match input.split_once('#') {
            Some((rest, frag)) => (rest, Some(frag.to_string())),
            None => (input, None),
        };

        // 2. Extract query if any
        let (without_query, query) = match without_fragment.split_once('?') {
            Some((rest, q)) => (rest, Some(q.to_string())),
            None => (without_fragment, None),
        };

        // 3. Extract scheme
        let (scheme_raw, after_scheme) = without_query
            .split_once(':')
            .ok_or(UrlParseError::MissingScheme)?;

        let scheme = scheme_raw.to_lowercase();
        if !scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.')
        {
            return Err(UrlParseError::InvalidScheme);
        }

        // Special schemes: http, https, ws, wss, ftp, file
        let is_special = matches!(scheme.as_str(), "http" | "https" | "ws" | "wss" | "ftp");

        let authority_and_path = after_scheme.strip_prefix("//").unwrap_or(after_scheme);

        let (authority, path_raw) = match authority_and_path.find('/') {
            Some(idx) => (&authority_and_path[..idx], &authority_and_path[idx..]),
            None => (authority_and_path, "/"),
        };

        let path = if path_raw.is_empty() {
            "/".to_string()
        } else {
            path_raw.to_string()
        };

        // 4. Extract userinfo if any
        let (userinfo, host_port) = match authority.rfind('@') {
            Some(idx) => (Some(&authority[..idx]), &authority[idx + 1..]),
            None => (None, authority),
        };

        let (username, password) = match userinfo {
            Some(uinfo) => match uinfo.split_once(':') {
                Some((u, p)) => (Some(u.to_string()), Some(p.to_string())),
                None => (Some(uinfo.to_string()), None),
            },
            None => (None, None),
        };

        // 5. Extract host and port
        let (host_raw, port_opt) = if host_port.starts_with('[') {
            // IPv6
            let close_bracket = host_port.find(']').ok_or(UrlParseError::MalformedIpv6)?;
            let ipv6_str = &host_port[1..close_bracket];
            let after_bracket = &host_port[close_bracket + 1..];
            let port = if let Some(p_str) = after_bracket.strip_prefix(':') {
                Some(
                    p_str
                        .parse::<u16>()
                        .map_err(|_| UrlParseError::InvalidPort)?,
                )
            } else {
                None
            };
            (format!("[{}]", ipv6_str.to_lowercase()), port)
        } else {
            match host_port.split_once(':') {
                Some((h, p_str)) => {
                    let port = p_str
                        .parse::<u16>()
                        .map_err(|_| UrlParseError::InvalidPort)?;
                    (h.to_lowercase(), Some(port))
                }
                None => (host_port.to_lowercase(), None),
            }
        };

        if host_raw.is_empty() && is_special {
            return Err(UrlParseError::MissingHost);
        }

        let default_port = match scheme.as_str() {
            "http" => 80,
            "https" => 443,
            "ws" => 80,
            "wss" => 443,
            "ftp" => 21,
            _ => 0,
        };

        let port = port_opt.unwrap_or(default_port);

        Ok(Self {
            scheme,
            username,
            password,
            host: host_raw,
            port,
            path,
            query,
            fragment,
        })
    }

    /// Resolves a relative URL against this base URL.
    pub fn join(&self, relative: &str) -> Result<Self, UrlParseError> {
        let rel = relative.trim();
        if rel.is_empty() {
            return Ok(self.clone());
        }

        // If relative URL has its own scheme, parse it directly
        if rel.contains("://")
            || (rel.contains(':')
                && !rel.starts_with('/')
                && !rel.starts_with('#')
                && !rel.starts_with('?'))
        {
            if let Ok(u) = Self::parse(rel) {
                return Ok(u);
            }
        }

        // Protocol-relative URL e.g. //example.com/path
        if let Some(without_slashes) = rel.strip_prefix("//") {
            return Self::parse(&format!("{}:/{}", self.scheme, without_slashes));
        }

        // Fragment only
        if let Some(frag) = rel.strip_prefix('#') {
            let mut clone = self.clone();
            clone.fragment = Some(frag.to_string());
            return Ok(clone);
        }

        // Query only
        if let Some(q) = rel.strip_prefix('?') {
            let mut clone = self.clone();
            clone.query = Some(q.to_string());
            clone.fragment = None;
            return Ok(clone);
        }

        // Absolute path
        if rel.starts_with('/') {
            let mut clone = self.clone();
            let (path, query, fragment) = parse_path_query_fragment(rel);
            clone.path = path;
            clone.query = query;
            clone.fragment = fragment;
            return Ok(clone);
        }

        // Relative path
        let base_dir = match self.path.rfind('/') {
            Some(idx) => &self.path[..idx + 1],
            None => "/",
        };
        let combined = format!("{}{}", base_dir, rel);
        let normalized_path = normalize_path_segments(&combined);
        let (path, query, fragment) = parse_path_query_fragment(&normalized_path);

        let mut clone = self.clone();
        clone.path = path;
        clone.query = query;
        clone.fragment = fragment;
        Ok(clone)
    }

    /// Computes the Origin of this URL per WHATWG Fetch / HTML.
    pub fn origin(&self) -> Origin {
        match self.scheme.as_str() {
            "http" | "https" | "ws" | "wss" | "ftp" => {
                Origin::new(&self.scheme, &self.host, self.port)
            }
            _ => Origin::Opaque(0),
        }
    }

    /// Full serialized URL string.
    pub fn serialize(&self) -> String {
        let mut out = format!("{}://", self.scheme);
        if let Some(ref u) = self.username {
            out.push_str(u);
            if let Some(ref p) = self.password {
                out.push(':');
                out.push_str(p);
            }
            out.push('@');
        }
        out.push_str(&self.host);

        let default_port = match self.scheme.as_str() {
            "http" => 80,
            "https" => 443,
            _ => 0,
        };
        if self.port != default_port && self.port != 0 {
            out.push(':');
            out.push_str(&self.port.to_string());
        }

        out.push_str(&self.path);
        if let Some(ref q) = self.query {
            out.push('?');
            out.push_str(q);
        }
        if let Some(ref f) = self.fragment {
            out.push('#');
            out.push_str(f);
        }
        out
    }

    /// Returns the HTTP request target: path + optional query (e.g. "/path?key=val").
    pub fn request_target(&self) -> String {
        let mut target = if self.path.is_empty() {
            "/".to_string()
        } else {
            self.path.clone()
        };
        if let Some(ref q) = self.query {
            target.push('?');
            target.push_str(q);
        }
        target
    }

    /// Checks if this URL is same-origin with another URL.
    /// Per WHATWG URL / HTML, opaque origins are never same-origin with any origin (including themselves).
    pub fn is_same_origin_with(&self, other: &TulparUrl) -> bool {
        self.origin().is_same_origin_with(&other.origin())
    }

    /// Extracts the eTLD+1 (registrable domain) using the Public Suffix List.
    pub fn registrable_domain(&self, psl: &PublicSuffixList) -> Option<String> {
        let host = &self.host;
        // Check if host is IP address
        if host.parse::<Ipv4Addr>().is_ok() || host.starts_with('[') {
            return None;
        }

        let root = psl.get_registrable_domain(host)?;
        Some(root.to_string())
    }
}

impl fmt::Display for TulparUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.serialize())
    }
}

fn parse_path_query_fragment(input: &str) -> (String, Option<String>, Option<String>) {
    let (without_frag, frag) = match input.split_once('#') {
        Some((r, f)) => (r, Some(f.to_string())),
        None => (input, None),
    };
    let (path, q) = match without_frag.split_once('?') {
        Some((p, query)) => (p.to_string(), Some(query.to_string())),
        None => (without_frag.to_string(), None),
    };
    (path, q, frag)
}

fn normalize_path_segments(path: &str) -> String {
    let mut segments = Vec::new();
    for seg in path.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        } else if seg == ".." {
            segments.pop();
        } else {
            segments.push(seg);
        }
    }
    format!("/{}", segments.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_url_parse_basic_and_ports() {
        let u = TulparUrl::parse("https://example.com/foo/bar?q=1#title").unwrap();
        assert_eq!(u.scheme, "https");
        assert_eq!(u.host, "example.com");
        assert_eq!(u.port, 443);
        assert_eq!(u.path, "/foo/bar");
        assert_eq!(u.query.as_deref(), Some("q=1"));
        assert_eq!(u.fragment.as_deref(), Some("title"));
        assert_eq!(u.serialize(), "https://example.com/foo/bar?q=1#title");

        let u_port = TulparUrl::parse("http://example.com:8080/test").unwrap();
        assert_eq!(u_port.port, 8080);
        assert_eq!(u_port.serialize(), "http://example.com:8080/test");
    }

    #[test]
    fn test_url_origin_and_same_origin() {
        let u1 = TulparUrl::parse("https://example.com/page1").unwrap();
        let u2 = TulparUrl::parse("https://example.com/page2?x=y").unwrap();
        let u3 = TulparUrl::parse("http://example.com/page1").unwrap();
        let u4 = TulparUrl::parse("https://sub.example.com/page1").unwrap();

        assert!(u1.is_same_origin_with(&u2));
        assert!(!u1.is_same_origin_with(&u3)); // Different scheme
        assert!(!u1.is_same_origin_with(&u4)); // Different host
    }

    #[test]
    fn test_url_join_relative() {
        let base = TulparUrl::parse("https://example.com/docs/api/index.html").unwrap();

        let rel1 = base.join("guide.html").unwrap();
        assert_eq!(rel1.serialize(), "https://example.com/docs/api/guide.html");

        let rel2 = base.join("../overview.html").unwrap();
        assert_eq!(rel2.serialize(), "https://example.com/docs/overview.html");

        let rel3 = base.join("/root.html?a=b").unwrap();
        assert_eq!(rel3.serialize(), "https://example.com/root.html?a=b");
    }

    #[test]
    fn test_url_request_target() {
        let u1 = TulparUrl::parse("https://example.com/api/v1/users?page=2&limit=50").unwrap();
        assert_eq!(u1.request_target(), "/api/v1/users?page=2&limit=50");

        let u2 = TulparUrl::parse("https://example.com/status").unwrap();
        assert_eq!(u2.request_target(), "/status");

        let u3 = TulparUrl::parse("https://example.com").unwrap();
        assert_eq!(u3.request_target(), "/");
    }

    #[test]
    fn test_opaque_origins_are_never_same_origin() {
        let d1 = TulparUrl::parse("data:text/plain;base64,AAA").unwrap();
        let d2 = TulparUrl::parse("data:text/plain;base64,BBB").unwrap();
        assert!(!d1.is_same_origin_with(&d2));
        assert!(!d1.is_same_origin_with(&d1));
    }

    #[test]
    fn test_psl_registrable_domain() {
        let psl = PublicSuffixList::default();
        let u = TulparUrl::parse("https://sub.mybank.co.uk/account").unwrap();
        assert_eq!(u.registrable_domain(&psl), Some("mybank.co.uk".to_string()));
    }
}
