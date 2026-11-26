//! DNS Resolution Engine and In-Memory TTL Cache.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};
use std::time::{Duration, Instant};

/// DNS Record Entry stored in cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsRecord {
    pub host: String,
    pub addresses: Vec<IpAddr>,
    pub ttl: Duration,
    pub resolved_at: Instant,
}

impl DnsRecord {
    pub fn is_expired(&self) -> bool {
        self.resolved_at.elapsed() > self.ttl
    }
}

/// DNS Resolution result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DnsResolutionResult {
    Resolved(Vec<IpAddr>),
    NxDomain,
    Timeout,
    Error(String),
}

/// In-memory DNS cache with TTL enforcement.
pub struct DnsCache {
    entries: HashMap<String, DnsRecord>,
}

impl DnsCache {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    pub fn get(&self, host: &str) -> Option<Vec<IpAddr>> {
        if let Some(record) = self.entries.get(host) {
            if !record.is_expired() {
                return Some(record.addresses.clone());
            }
        }
        None
    }

    pub fn insert(&mut self, host: impl Into<String>, addresses: Vec<IpAddr>, ttl: Duration) {
        let host = host.into();
        self.entries.insert(
            host.clone(),
            DnsRecord {
                host,
                addresses,
                ttl,
                resolved_at: Instant::now(),
            },
        );
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl Default for DnsCache {
    fn default() -> Self {
        Self::new()
    }
}

/// Pluggable DNS Resolver Interface.
pub trait DnsResolver: Send + Sync {
    fn resolve(&self, host: &str) -> DnsResolutionResult;
}

/// Standard System DNS Resolver backed by the OS network stack.
pub struct SystemDnsResolver;

impl DnsResolver for SystemDnsResolver {
    fn resolve(&self, host: &str) -> DnsResolutionResult {
        // Parse IP directly if already formatted
        if let Ok(ipv4) = host.parse::<Ipv4Addr>() {
            return DnsResolutionResult::Resolved(vec![IpAddr::V4(ipv4)]);
        }
        if let Ok(ipv6) = host.parse::<Ipv6Addr>() {
            return DnsResolutionResult::Resolved(vec![IpAddr::V6(ipv6)]);
        }

        let socket_query = format!("{}:80", host);
        match socket_query.to_socket_addrs() {
            Ok(iter) => {
                let addrs: Vec<IpAddr> = iter.map(|s| s.ip()).collect();
                if addrs.is_empty() {
                    DnsResolutionResult::NxDomain
                } else {
                    DnsResolutionResult::Resolved(addrs)
                }
            }
            Err(e) => {
                if e.kind() == std::io::ErrorKind::TimedOut {
                    DnsResolutionResult::Timeout
                } else {
                    DnsResolutionResult::Error(e.to_string())
                }
            }
        }
    }
}
