//! Proxy Configuration, PAC (Proxy Auto-Config), and Bypass Rules.

/// Proxy Scheme and Type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyType {
    Direct,
    Http { host: String, port: u16 },
    Https { host: String, port: u16 },
    Socks5 { host: String, port: u16 },
    Pac { script_url: String },
}

/// Proxy Configuration with bypass list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyConfig {
    pub proxy_type: ProxyType,
    pub bypass_hosts: Vec<String>,
}

impl Default for ProxyConfig {
    fn default() -> Self {
        Self {
            proxy_type: ProxyType::Direct,
            bypass_hosts: vec![
                "localhost".to_string(),
                "127.0.0.1".to_string(),
                "::1".to_string(),
            ],
        }
    }
}

impl ProxyConfig {
    pub fn new_direct() -> Self {
        Self::default()
    }

    pub fn new_http(host: impl Into<String>, port: u16) -> Self {
        Self {
            proxy_type: ProxyType::Http {
                host: host.into(),
                port,
            },
            ..Self::default()
        }
    }

    pub fn new_socks5(host: impl Into<String>, port: u16) -> Self {
        Self {
            proxy_type: ProxyType::Socks5 {
                host: host.into(),
                port,
            },
            ..Self::default()
        }
    }

    /// Evaluates if a given target host should bypass the proxy.
    pub fn should_bypass(&self, host: &str) -> bool {
        for bypass in &self.bypass_hosts {
            if let Some(suffix) = bypass.strip_prefix('*') {
                if host.ends_with(suffix) {
                    return true;
                }
            } else if bypass.eq_ignore_ascii_case(host) {
                return true;
            }
        }
        false
    }

    /// Resolves the effective proxy action for a host.
    pub fn resolve_proxy_for_host(&self, host: &str) -> ProxyType {
        if self.should_bypass(host) {
            ProxyType::Direct
        } else {
            self.proxy_type.clone()
        }
    }
}
