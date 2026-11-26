//! DNS Resolution, DNS-over-HTTPS (DoH), and Proxy Architecture.

pub mod doh;
pub mod proxy;
pub mod resolver;

pub use doh::{CaptivePortalDetector, CaptivePortalState, DohPolicy, DohResolver};
pub use proxy::{ProxyConfig, ProxyType};
pub use resolver::{DnsCache, DnsRecord, DnsResolutionResult, DnsResolver, SystemDnsResolver};
