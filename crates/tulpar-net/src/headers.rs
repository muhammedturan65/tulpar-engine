//! HTTP Headers representation and WHATWG Fetch Header Policies.

use std::collections::BTreeMap;
use std::fmt;

/// Case-insensitive HTTP Header name conforming to RFC 7230 / WHATWG Fetch.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HeaderName(String);

impl HeaderName {
    pub fn new(name: impl Into<String>) -> Result<Self, HeaderError> {
        let s = name.into();
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return Err(HeaderError::EmptyName);
        }
        if !trimmed.chars().all(|c| c.is_ascii_graphic() && c != ':') {
            return Err(HeaderError::InvalidName(trimmed.to_string()));
        }
        Ok(Self(trimmed.to_ascii_lowercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for HeaderName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl<T: Into<String>> From<T> for HeaderName {
    fn from(s: T) -> Self {
        Self(s.into().trim().to_ascii_lowercase())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderError {
    EmptyName,
    InvalidName(String),
    ForbiddenHeaderName(String),
}

impl fmt::Display for HeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "Header name cannot be empty"),
            Self::InvalidName(n) => write!(f, "Invalid characters in header name: '{}'", n),
            Self::ForbiddenHeaderName(n) => {
                write!(f, "Forbidden header name cannot be modified: '{}'", n)
            }
        }
    }
}

impl std::error::Error for HeaderError {}

/// Case-insensitive HTTP Header map supporting multi-values per RFC 7230.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeaderMap {
    entries: BTreeMap<HeaderName, Vec<String>>,
}

impl HeaderMap {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn get(&self, name: impl Into<HeaderName>) -> Option<&str> {
        let hn = name.into();
        self.entries
            .get(&hn)
            .and_then(|v| v.first().map(|s| s.as_str()))
    }

    pub fn get_all(&self, name: impl Into<HeaderName>) -> &[String] {
        let hn = name.into();
        self.entries.get(&hn).map(|v| v.as_slice()).unwrap_or(&[])
    }

    pub fn get_joined(&self, name: impl Into<HeaderName>, delimiter: &str) -> Option<String> {
        let hn = name.into();
        self.entries.get(&hn).map(|v| v.join(delimiter))
    }

    pub fn set(&mut self, name: impl Into<HeaderName>, value: impl Into<String>) {
        let hn = name.into();
        let val = value.into().trim().to_string();
        self.entries.insert(hn, vec![val]);
    }

    pub fn append(&mut self, name: impl Into<HeaderName>, value: impl Into<String>) {
        let hn = name.into();
        let val = value.into().trim().to_string();
        self.entries.entry(hn).or_default().push(val);
    }

    pub fn remove(&mut self, name: impl Into<HeaderName>) -> bool {
        let hn = name.into();
        self.entries.remove(&hn).is_some()
    }

    pub fn contains(&self, name: impl Into<HeaderName>) -> bool {
        let hn = name.into();
        self.entries.contains_key(&hn)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&HeaderName, &[String])> {
        self.entries.iter().map(|(k, v)| (k, v.as_slice()))
    }

    /// Serializes headers into HTTP/1.1 wire format lines (e.g. "Host: example.com\r\n").
    pub fn to_http1_wire(&self) -> String {
        let mut out = String::new();
        for (name, values) in &self.entries {
            for val in values {
                out.push_str(&format!("{}: {}\r\n", name, val));
            }
        }
        out
    }

    /// Checks if a header name is a forbidden request header per WHATWG Fetch §2.2.
    pub fn is_forbidden_request_header(name: &str) -> bool {
        let lower = name.to_ascii_lowercase();
        if lower.starts_with("proxy-") || lower.starts_with("sec-") {
            return true;
        }
        matches!(
            lower.as_str(),
            "accept-charset"
                | "accept-encoding"
                | "access-control-request-headers"
                | "access-control-request-method"
                | "connection"
                | "content-length"
                | "cookie"
                | "cookie2"
                | "date"
                | "dnt"
                | "expect"
                | "host"
                | "keep-alive"
                | "origin"
                | "referer"
                | "te"
                | "trailer"
                | "transfer-encoding"
                | "upgrade"
                | "via"
        )
    }

    /// Checks if a header name is a forbidden response header per WHATWG Fetch §2.2.
    pub fn is_forbidden_response_header(name: &str) -> bool {
        let lower = name.to_ascii_lowercase();
        matches!(lower.as_str(), "set-cookie" | "set-cookie2")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_header_case_insensitivity() {
        let mut headers = HeaderMap::new();
        headers.set("Content-Type", "text/html; charset=utf-8");
        assert_eq!(
            headers.get("content-type"),
            Some("text/html; charset=utf-8")
        );
        assert_eq!(
            headers.get("CONTENT-TYPE"),
            Some("text/html; charset=utf-8")
        );

        headers.append("Accept", "text/html");
        headers.append("accept", "application/json");
        assert_eq!(
            headers.get_all("accept"),
            &["text/html", "application/json"]
        );
        assert_eq!(
            headers.get_joined("accept", ", ").unwrap(),
            "text/html, application/json"
        );
    }

    #[test]
    fn test_forbidden_header_detection() {
        assert!(HeaderMap::is_forbidden_request_header("Host"));
        assert!(HeaderMap::is_forbidden_request_header("Sec-Fetch-Mode"));
        assert!(HeaderMap::is_forbidden_request_header(
            "Proxy-Authorization"
        ));
        assert!(!HeaderMap::is_forbidden_request_header("X-Custom-Header"));

        assert!(HeaderMap::is_forbidden_response_header("Set-Cookie"));
        assert!(!HeaderMap::is_forbidden_response_header("Content-Type"));
    }
}
