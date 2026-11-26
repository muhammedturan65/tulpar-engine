//! HTTP Cache Engine with Double-Keyed Partitioning.

pub mod http_cache;

pub use http_cache::{
    CacheControlDirectives, CachePartitionKey, CacheResponseData, CachedResponse, HttpCache,
};
