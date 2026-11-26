//! HTTP Disk Cache with Double-Keyed Partitioning (RFC 9111 & WICG Double-Key Cache).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::headers::HeaderMap;
use crate::url::TulparUrl;

/// Double-keyed cache partition key to prevent cross-site tracking.
/// Partitions resources by `(top_level_schemeful_site, resource_origin)`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CachePartitionKey {
    pub top_level_site: String,  // e.g. "https://example.com"
    pub resource_origin: String, // e.g. "https://cdn.example.net"
}

impl CachePartitionKey {
    pub fn new(top_level_site: impl Into<String>, resource_origin: impl Into<String>) -> Self {
        Self {
            top_level_site: top_level_site.into(),
            resource_origin: resource_origin.into(),
        }
    }

    /// Derives the partition key from the top-level page URL and the request resource URL.
    pub fn derive(top_level_url: &TulparUrl, resource_url: &TulparUrl) -> Self {
        Self {
            top_level_site: format!("{}://{}", top_level_url.scheme, top_level_url.host),
            resource_origin: format!("{}://{}", resource_url.scheme, resource_url.host),
        }
    }
}

/// Parsed directives from `Cache-Control` header (RFC 9111 Section 5.2).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CacheControlDirectives {
    pub no_store: bool,
    pub no_cache: bool,
    pub must_revalidate: bool,
    pub is_public: bool,
    pub is_private: bool,
    pub max_age: Option<Duration>,
}

impl CacheControlDirectives {
    pub fn parse(header_value: &str) -> Self {
        let mut d = Self::default();
        for token in header_value.split(',') {
            let token = token.trim();
            if token.eq_ignore_ascii_case("no-store") {
                d.no_store = true;
            } else if token.eq_ignore_ascii_case("no-cache") {
                d.no_cache = true;
            } else if token.eq_ignore_ascii_case("must-revalidate") {
                d.must_revalidate = true;
            } else if token.eq_ignore_ascii_case("public") {
                d.is_public = true;
            } else if token.eq_ignore_ascii_case("private") {
                d.is_private = true;
            } else if let Some((k, v)) = token.split_once('=') {
                if k.trim().eq_ignore_ascii_case("max-age") {
                    if let Ok(secs) = v.trim().parse::<u64>() {
                        d.max_age = Some(Duration::from_secs(secs));
                    }
                }
            }
        }
        d
    }
}

/// Cached HTTP response entry.
#[derive(Debug, Clone)]
pub struct CachedResponse {
    pub status: u16,
    pub status_text: String,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
    pub cached_at: Instant,
    pub directives: CacheControlDirectives,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub vary_fields: Vec<String>,
    pub request_headers_snapshot: HeaderMap,
}

impl CachedResponse {
    /// Determines whether the cached entry is fresh enough to serve without revalidation.
    pub fn is_fresh(&self) -> bool {
        if self.directives.no_cache || self.directives.no_store {
            return false;
        }
        if let Some(max_age) = self.directives.max_age {
            return self.cached_at.elapsed() <= max_age;
        }
        false
    }

    /// Checks if request headers match the `Vary` requirements.
    pub fn matches_vary(&self, current_request_headers: &HeaderMap) -> bool {
        for vary in &self.vary_fields {
            if vary == "*" {
                return false; // Vary: * cannot be cached
            }
            let prev_val = self.request_headers_snapshot.get(vary);
            let curr_val = current_request_headers.get(vary);
            if prev_val != curr_val {
                return false;
            }
        }
        true
    }

    /// Slices body for HTTP Range requests (206 Partial Content).
    pub fn slice_range(&self, start: usize, end: usize) -> Option<Vec<u8>> {
        if start <= end && end < self.body.len() {
            Some(self.body[start..=end].to_vec())
        } else {
            None
        }
    }
}

/// Cache input payload for storing an HTTP response.
#[derive(Debug, Clone)]
pub struct CacheResponseData {
    pub status: u16,
    pub status_text: String,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl CacheResponseData {
    pub fn new(
        status: u16,
        status_text: impl Into<String>,
        headers: HeaderMap,
        body: Vec<u8>,
    ) -> Self {
        Self {
            status,
            status_text: status_text.into(),
            headers,
            body,
        }
    }
}

/// HTTP Disk Cache with double-keyed partitioning.
pub struct HttpCache {
    /// Partitioned store: PartitionKey -> (Resource URL String -> CachedResponse)
    partitions: HashMap<CachePartitionKey, HashMap<String, CachedResponse>>,
}

impl HttpCache {
    pub fn new() -> Self {
        Self {
            partitions: HashMap::new(),
        }
    }

    /// Retrieves a cached response if present, fresh, and matching `Vary`.
    pub fn get(
        &self,
        partition_key: &CachePartitionKey,
        resource_url: &str,
        request_headers: &HeaderMap,
    ) -> Option<&CachedResponse> {
        let partition = self.partitions.get(partition_key)?;
        let entry = partition.get(resource_url)?;
        if entry.is_fresh() && entry.matches_vary(request_headers) {
            Some(entry)
        } else {
            None
        }
    }

    /// Stores a response if `Cache-Control: no-store` is not set.
    pub fn put(
        &mut self,
        partition_key: CachePartitionKey,
        resource_url: String,
        response: CacheResponseData,
        request_headers: HeaderMap,
    ) {
        let cc_header = response.headers.get("cache-control").unwrap_or("");
        let directives = CacheControlDirectives::parse(cc_header);

        // Do not cache if no-store is set
        if directives.no_store {
            return;
        }

        let etag = response.headers.get("etag").map(|s| s.to_string());
        let last_modified = response.headers.get("last-modified").map(|s| s.to_string());
        let vary_fields = response
            .headers
            .get("vary")
            .map(|v| {
                v.split(',')
                    .map(|s| s.trim().to_ascii_lowercase())
                    .collect()
            })
            .unwrap_or_default();

        let cached_resp = CachedResponse {
            status: response.status,
            status_text: response.status_text,
            headers: response.headers,
            body: response.body,
            cached_at: Instant::now(),
            directives,
            etag,
            last_modified,
            vary_fields,
            request_headers_snapshot: request_headers,
        };

        self.partitions
            .entry(partition_key)
            .or_default()
            .insert(resource_url, cached_resp);
    }

    /// Updates freshness when server returns 304 Not Modified.
    pub fn revalidate_304(
        &mut self,
        partition_key: &CachePartitionKey,
        resource_url: &str,
        new_headers: &HeaderMap,
    ) -> bool {
        if let Some(partition) = self.partitions.get_mut(partition_key) {
            if let Some(entry) = partition.get_mut(resource_url) {
                entry.cached_at = Instant::now();
                if let Some(cc) = new_headers.get("cache-control") {
                    entry.directives = CacheControlDirectives::parse(cc);
                }
                return true;
            }
        }
        false
    }

    pub fn clear(&mut self) {
        self.partitions.clear();
    }
}

impl Default for HttpCache {
    fn default() -> Self {
        Self::new()
    }
}
