//! Origin and Site partitioning keys per ADR-0006.

use std::fmt;
use tulpar_security::{get_schemeful_site, PublicSuffixList};

/// Storage partition key isolating WebStorage, Cookies, and Cache per Origin & Top-Level Site.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StoragePartitionKey {
    /// Serialized origin (e.g. "https://example.com:443" or "http://localhost:8080")
    pub origin: String,
    /// Optional top-level site for double-keyed partitioning (CHIPS / Partitioned Storage)
    pub top_level_site: Option<String>,
}

impl StoragePartitionKey {
    /// Creates a first-party partition key scoped solely to the origin.
    pub fn for_origin(origin: impl Into<String>) -> Self {
        Self {
            origin: origin.into().to_lowercase(),
            top_level_site: None,
        }
    }

    /// Creates a double-keyed partition key scoped to origin and top-level site.
    pub fn for_origin_and_site(
        origin: impl Into<String>,
        top_level_site: impl Into<String>,
    ) -> Self {
        Self {
            origin: origin.into().to_lowercase(),
            top_level_site: Some(top_level_site.into().to_lowercase()),
        }
    }

    /// Derives the schemeful site for this partition key using the Public Suffix List.
    pub fn schemeful_site(&self, psl: &PublicSuffixList) -> String {
        let (scheme, host) = split_origin(&self.origin);
        get_schemeful_site(psl, scheme, host)
    }

    /// Serialized partition string for SQLite database indexing.
    pub fn as_storage_key(&self) -> String {
        match &self.top_level_site {
            Some(site) => format!("{}|{}", self.origin, site),
            None => self.origin.clone(),
        }
    }
}

pub fn split_origin(origin: &str) -> (&str, &str) {
    let (scheme, rest) = origin.split_once("://").unwrap_or(("https", origin));
    let host = if rest.starts_with('[') {
        if let Some(end_bracket) = rest.find(']') {
            &rest[..=end_bracket]
        } else {
            rest
        }
    } else {
        rest.split(':').next().unwrap_or(rest)
    };
    (scheme, host)
}

impl fmt::Display for StoragePartitionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_storage_key())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_partition_key_first_party_and_double_keyed() {
        let pk1 = StoragePartitionKey::for_origin("https://example.com");
        assert_eq!(pk1.as_storage_key(), "https://example.com");
        assert_eq!(pk1.to_string(), "https://example.com");

        let pk2 = StoragePartitionKey::for_origin_and_site(
            "https://cdn.example.com",
            "https://example.com",
        );
        assert_eq!(
            pk2.as_storage_key(),
            "https://cdn.example.com|https://example.com"
        );
    }

    #[test]
    fn test_schemeful_site_derivation() {
        let psl = PublicSuffixList::default();
        let pk = StoragePartitionKey::for_origin("https://shop.sub.example.co.uk:443");
        assert_eq!(pk.schemeful_site(&psl), "https://example.co.uk");

        let (scheme, host) = split_origin("http://[::1]:8080");
        assert_eq!(scheme, "http");
        assert_eq!(host, "[::1]");
    }
}
