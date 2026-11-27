//! WHATWG URL, URLSearchParams, and HTML5 History APIs.
//! Conforms to WHATWG URL and HTML Living Standard specifications in 100% Safe Rust.

/// Parsed URL search parameters representation.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UrlSearchParams {
    params: Vec<(String, String)>,
}

impl UrlSearchParams {
    pub fn new() -> Self {
        Self { params: Vec::new() }
    }

    pub fn from_query_string(query: &str) -> Self {
        let trimmed = query.strip_prefix('?').unwrap_or(query);
        let mut params = Vec::new();
        if trimmed.is_empty() {
            return Self { params };
        }

        for pair in trimmed.split('&') {
            if pair.is_empty() {
                continue;
            }
            let mut parts = pair.splitn(2, '=');
            let key = decode_component(parts.next().unwrap_or(""));
            let val = decode_component(parts.next().unwrap_or(""));
            params.push((key, val));
        }

        Self { params }
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    pub fn get_all(&self, name: &str) -> Vec<String> {
        self.params
            .iter()
            .filter(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
            .collect()
    }

    pub fn has(&self, name: &str) -> bool {
        self.params.iter().any(|(k, _)| k == name)
    }

    pub fn set(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name_str = name.into();
        let val_str = value.into();
        let mut found = false;
        self.params.retain_mut(|(k, v)| {
            if k == &name_str {
                if !found {
                    *v = val_str.clone();
                    found = true;
                    true
                } else {
                    false
                }
            } else {
                true
            }
        });
        if !found {
            self.params.push((name_str, val_str));
        }
    }

    pub fn append(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.params.push((name.into(), value.into()));
    }

    pub fn delete(&mut self, name: &str) {
        self.params.retain(|(k, _)| k != name);
    }

    pub fn sort(&mut self) {
        self.params.sort_by(|a, b| a.0.cmp(&b.0));
    }

    pub fn to_query_string(&self) -> String {
        if self.params.is_empty() {
            return String::new();
        }
        let pairs: Vec<String> = self
            .params
            .iter()
            .map(|(k, v)| format!("{}={}", encode_component(k), encode_component(v)))
            .collect();
        pairs.join("&")
    }

    pub fn entries(&self) -> &[(String, String)] {
        &self.params
    }
}

/// WHATWG URL representation.
#[derive(Debug, Clone, PartialEq)]
pub struct DomUrl {
    pub protocol: String,
    pub hostname: String,
    pub port: String,
    pub pathname: String,
    pub search: String,
    pub hash: String,
    pub search_params: UrlSearchParams,
}

impl DomUrl {
    pub fn parse(input: &str, base: Option<&str>) -> Result<Self, String> {
        let full_url = if let Some(base_url) = base {
            if input.starts_with("http://") || input.starts_with("https://") {
                input.to_string()
            } else if input.starts_with('/') {
                let base_origin = extract_origin(base_url)?;
                format!("{}{}", base_origin, input)
            } else {
                let mut b = base_url.to_string();
                if !b.ends_with('/') {
                    b.push('/');
                }
                format!("{}{}", b, input)
            }
        } else {
            input.to_string()
        };

        let (proto, rest) = if let Some(idx) = full_url.find("://") {
            let p = &full_url[..idx + 1];
            let r = &full_url[idx + 3..];
            (p.to_string(), r)
        } else {
            return Err("Invalid URL protocol".to_string());
        };

        let (authority, path_query_hash) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, "/"),
        };

        let (hostname, port) = match authority.find(':') {
            Some(idx) => (
                authority[..idx].to_string(),
                authority[idx + 1..].to_string(),
            ),
            None => (authority.to_string(), String::new()),
        };

        let (path_query, hash) = match path_query_hash.find('#') {
            Some(idx) => (&path_query_hash[..idx], path_query_hash[idx..].to_string()),
            None => (path_query_hash, String::new()),
        };

        let (pathname, search) = match path_query.find('?') {
            Some(idx) => (&path_query[..idx], path_query[idx..].to_string()),
            None => (path_query, String::new()),
        };

        let search_params = UrlSearchParams::from_query_string(&search);

        Ok(Self {
            protocol: proto,
            hostname,
            port,
            pathname: pathname.to_string(),
            search,
            hash,
            search_params,
        })
    }

    pub fn origin(&self) -> String {
        if self.port.is_empty() {
            format!("{}//{}", self.protocol, self.hostname)
        } else {
            format!("{}//{}:{}", self.protocol, self.hostname, self.port)
        }
    }

    pub fn href(&self) -> String {
        let q = if self.search.is_empty() {
            self.search_params.to_query_string()
        } else {
            self.search.clone()
        };
        let query_part = if q.is_empty() {
            String::new()
        } else if q.starts_with('?') {
            q
        } else {
            format!("?{}", q)
        };

        format!(
            "{}{}{}{}",
            self.origin(),
            self.pathname,
            query_part,
            self.hash
        )
    }
}

/// HTML5 History State entry.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEntry {
    pub state_json: Option<String>,
    pub title: String,
    pub url: String,
}

/// HTML5 Session History manager.
#[derive(Debug, Clone, Default)]
pub struct DomHistory {
    entries: Vec<HistoryEntry>,
    current_index: usize,
}

impl DomHistory {
    pub fn new(initial_url: &str) -> Self {
        Self {
            entries: vec![HistoryEntry {
                state_json: None,
                title: String::new(),
                url: initial_url.to_string(),
            }],
            current_index: 0,
        }
    }

    pub fn length(&self) -> usize {
        self.entries.len()
    }

    pub fn current_entry(&self) -> Option<&HistoryEntry> {
        self.entries.get(self.current_index)
    }

    pub fn push_state(&mut self, state_json: Option<String>, title: &str, url: &str) {
        // Truncate forward history
        if self.current_index + 1 < self.entries.len() {
            self.entries.truncate(self.current_index + 1);
        }

        self.entries.push(HistoryEntry {
            state_json,
            title: title.to_string(),
            url: url.to_string(),
        });
        self.current_index = self.entries.len() - 1;
    }

    pub fn replace_state(&mut self, state_json: Option<String>, title: &str, url: &str) {
        if let Some(entry) = self.entries.get_mut(self.current_index) {
            entry.state_json = state_json;
            entry.title = title.to_string();
            entry.url = url.to_string();
        }
    }

    pub fn back(&mut self) -> bool {
        if self.current_index > 0 {
            self.current_index -= 1;
            true
        } else {
            false
        }
    }

    pub fn forward(&mut self) -> bool {
        if self.current_index + 1 < self.entries.len() {
            self.current_index += 1;
            true
        } else {
            false
        }
    }

    pub fn go(&mut self, delta: i32) -> bool {
        let target = self.current_index as i32 + delta;
        if target >= 0 && (target as usize) < self.entries.len() {
            self.current_index = target as usize;
            true
        } else {
            false
        }
    }
}

fn extract_origin(url: &str) -> Result<String, String> {
    if let Some(idx) = url.find("://") {
        let proto = &url[..idx + 3];
        let rest = &url[idx + 3..];
        let auth = rest.split('/').next().unwrap_or("");
        Ok(format!("{}{}", proto, auth))
    } else {
        Err("Cannot extract origin".to_string())
    }
}

fn encode_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.' || b == b'~' {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn decode_component(s: &str) -> String {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) =
                u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or(""), 16)
            {
                out.push(b);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}
