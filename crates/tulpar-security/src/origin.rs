//! Origin representation according to WHATWG HTML and RFC 6454.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Origin {
    /// An opaque origin, generated for unique contexts (e.g. data: URLs, sandboxed iframes).
    Opaque(u64),
    /// A tuple origin (scheme, host, port).
    Tuple {
        scheme: String,
        host: String,
        port: u16,
    },
}

impl Origin {
    pub fn new_opaque(nonce: u64) -> Self {
        Self::Opaque(nonce)
    }

    pub fn new_tuple(scheme: impl Into<String>, host: impl Into<String>, port: u16) -> Self {
        Self::Tuple {
            scheme: scheme.into().to_ascii_lowercase(),
            host: host.into().to_ascii_lowercase(),
            port,
        }
    }

    pub fn is_same_origin(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Tuple {
                    scheme: s1,
                    host: h1,
                    port: p1,
                },
                Self::Tuple {
                    scheme: s2,
                    host: h2,
                    port: p2,
                },
            ) => s1 == s2 && h1 == h2 && p1 == p2,
            _ => false, // Opaque origins never match any other origin, even with same nonce
        }
    }

    pub fn host(&self) -> Option<&str> {
        match self {
            Self::Tuple { host, .. } => Some(host.as_str()),
            Self::Opaque(_) => None,
        }
    }

    pub fn scheme(&self) -> Option<&str> {
        match self {
            Self::Tuple { scheme, .. } => Some(scheme.as_str()),
            Self::Opaque(_) => None,
        }
    }

    pub fn port(&self) -> Option<u16> {
        match self {
            Self::Tuple { port, .. } => Some(*port),
            Self::Opaque(_) => None,
        }
    }
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Opaque(_) => write!(f, "null"),
            Self::Tuple { scheme, host, port } => {
                let default_port = match scheme.as_str() {
                    "http" => 80,
                    "https" => 443,
                    _ => 0,
                };
                if *port == default_port || *port == 0 {
                    write!(f, "{}://{}", scheme, host)
                } else {
                    write!(f, "{}://{}:{}", scheme, host, port)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_same_origin() {
        let o1 = Origin::new_tuple("https", "example.com", 443);
        let o2 = Origin::new_tuple("https", "EXAMPLE.com", 443);
        let o3 = Origin::new_tuple("http", "example.com", 80);
        let o4 = Origin::new_tuple("https", "example.com", 8443);

        assert!(o1.is_same_origin(&o2));
        assert!(!o1.is_same_origin(&o3));
        assert!(!o1.is_same_origin(&o4));
    }

    #[test]
    fn test_opaque_origin_isolation() {
        let op1 = Origin::new_opaque(1);
        let op2 = Origin::new_opaque(1);

        assert!(!op1.is_same_origin(&op2));
        assert_eq!(format!("{}", op1), "null");
    }
}
