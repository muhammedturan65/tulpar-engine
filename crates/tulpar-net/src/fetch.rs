//! WHATWG Fetch Standard Pipeline implementation.

use std::fmt;
use std::sync::{Arc, Mutex};
use tulpar_security::PublicSuffixList;

use crate::client::{HttpClient, HttpError, HttpRequest};
use crate::cookie::CookieJar;
use crate::cors::{
    is_cors_safelisted_header, requires_cors_preflight, validate_cors_response,
    validate_preflight_response, CorsError,
};
use crate::headers::HeaderMap;
use crate::url::{Origin, TulparUrl};

/// Request mode per WHATWG Fetch §2.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestMode {
    SameOrigin,
    Cors,
    NoCors,
    Navigate,
}

impl RequestMode {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "same-origin" => Self::SameOrigin,
            "no-cors" => Self::NoCors,
            "navigate" => Self::Navigate,
            _ => Self::Cors, // Default is cors per WHATWG Fetch
        }
    }
}

/// Request credentials mode per WHATWG Fetch §2.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialsMode {
    Omit,
    SameOrigin,
    Include,
}

impl CredentialsMode {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "omit" => Self::Omit,
            "include" => Self::Include,
            _ => Self::SameOrigin, // Default is same-origin per WHATWG Fetch
        }
    }
}

/// Referrer policy per W3C Referrer Policy / WHATWG Fetch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferrerPolicy {
    NoReferrer,
    SameOrigin,
    StrictOriginWhenCrossOrigin,
}

impl ReferrerPolicy {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "no-referrer" => Self::NoReferrer,
            "same-origin" => Self::SameOrigin,
            _ => Self::StrictOriginWhenCrossOrigin,
        }
    }
}

/// A request to be processed by the Fetch algorithm.
#[derive(Debug, Clone)]
pub struct FetchRequest {
    pub url: TulparUrl,
    pub method: String,
    pub headers: HeaderMap,
    pub body: Option<Vec<u8>>,
    pub mode: RequestMode,
    pub credentials: CredentialsMode,
    pub client_origin: Origin,
    pub referrer: Option<String>,
    pub referrer_policy: ReferrerPolicy,
    pub csp: Option<tulpar_security::ContentSecurityPolicy>,
}

impl FetchRequest {
    pub fn new(url: TulparUrl, client_origin: Origin) -> Self {
        Self {
            url,
            method: "GET".to_string(),
            headers: HeaderMap::new(),
            body: None,
            mode: RequestMode::Cors,
            credentials: CredentialsMode::SameOrigin,
            client_origin,
            referrer: None,
            referrer_policy: ReferrerPolicy::StrictOriginWhenCrossOrigin,
            csp: None,
        }
    }

    pub fn with_csp(mut self, csp: tulpar_security::ContentSecurityPolicy) -> Self {
        self.csp = Some(csp);
        self
    }
}

/// The response resulting from a fetch operation.
#[derive(Debug, Clone)]
pub struct FetchResponse {
    pub status: u16,
    pub status_text: String,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
    pub url: TulparUrl,
    pub redirected: bool,
    pub ok: bool,
}

impl FetchResponse {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    UnsupportedScheme(String),
    SameOriginViolation,
    CorsError(CorsError),
    HttpError(HttpError),
    BlockedByContentSecurityPolicy(String),
    BlockedActiveMixedContent(String),
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedScheme(s) => write!(f, "Unsupported URL scheme: '{}'", s),
            Self::SameOriginViolation => write!(
                f,
                "Cross-origin request blocked by same-origin request mode"
            ),
            Self::CorsError(e) => write!(f, "CORS policy violation: {}", e),
            Self::HttpError(e) => write!(f, "Network error: {}", e),
            Self::BlockedByContentSecurityPolicy(msg) => {
                write!(f, "Content Security Policy violation: {}", msg)
            }
            Self::BlockedActiveMixedContent(msg) => write!(f, "Mixed content violation: {}", msg),
        }
    }
}

impl std::error::Error for FetchError {}

impl From<CorsError> for FetchError {
    fn from(err: CorsError) -> Self {
        Self::CorsError(err)
    }
}

impl From<HttpError> for FetchError {
    fn from(err: HttpError) -> Self {
        Self::HttpError(err)
    }
}

/// The WHATWG Fetch Engine coordinating cookies, CORS, preflight, and network execution.
pub struct FetchEngine {
    client: HttpClient,
    cookie_jar: Arc<Mutex<CookieJar>>,
    psl: PublicSuffixList,
}

impl FetchEngine {
    pub fn new() -> Self {
        Self {
            client: HttpClient::new(),
            cookie_jar: Arc::new(Mutex::new(CookieJar::new())),
            psl: PublicSuffixList::default(),
        }
    }

    pub fn with_client(client: HttpClient, cookie_jar: Arc<Mutex<CookieJar>>) -> Self {
        Self {
            client,
            cookie_jar,
            psl: PublicSuffixList::default(),
        }
    }

    pub fn cookie_jar(&self) -> Arc<Mutex<CookieJar>> {
        self.cookie_jar.clone()
    }

    /// Executes the WHATWG Fetch algorithm on the given request.
    pub fn fetch(&self, req: &FetchRequest) -> Result<FetchResponse, FetchError> {
        let scheme = req.url.scheme.as_str();

        // 1. Data URLs
        if scheme == "data" {
            return self.fetch_data_url(req);
        }

        // Scheme validation
        if scheme != "http" && scheme != "https" {
            return Err(FetchError::UnsupportedScheme(scheme.to_string()));
        }

        // 1.1 Mixed content check: Active subresource fetch over plain HTTP from secure HTTPS origin
        // (Excludes localhost/127.0.0.1 which are defined as potentially trustworthy in W3C Secure Contexts)
        if let Origin::SchemeHostPort {
            scheme: client_scheme,
            ..
        } = &req.client_origin
        {
            let is_target_loopback =
                req.url.host == "localhost" || req.url.host == "127.0.0.1" || req.url.host == "::1";
            if client_scheme == "https" && scheme == "http" && !is_target_loopback {
                return Err(FetchError::BlockedActiveMixedContent(format!(
                    "Insecure HTTP fetch to '{}' blocked from secure HTTPS origin '{}'",
                    req.url.serialize(),
                    req.client_origin
                )));
            }
        }

        // 1.2 Content Security Policy (connect-src directive) check
        if let Some(ref csp) = req.csp {
            let sec_origin: tulpar_security::Origin = (&req.client_origin).into();
            let target_url_str = req.url.serialize();
            if !csp.is_allowed(
                tulpar_security::CspDirective::ConnectSrc,
                &target_url_str,
                &sec_origin,
            ) {
                return Err(FetchError::BlockedByContentSecurityPolicy(format!(
                    "Fetch to '{}' blocked by CSP connect-src policy",
                    target_url_str
                )));
            }
        }

        let target_origin = req.url.origin();
        let is_same_origin = req.client_origin.is_same_origin_with(&target_origin);

        // 2. Same-origin mode check
        if req.mode == RequestMode::SameOrigin && !is_same_origin {
            return Err(FetchError::SameOriginViolation);
        }

        let is_cors = req.mode == RequestMode::Cors && !is_same_origin;

        // 3. Credentials determination
        let credentials_included = match req.credentials {
            CredentialsMode::Include => true,
            CredentialsMode::SameOrigin => is_same_origin,
            CredentialsMode::Omit => false,
        };

        // 4. CORS Preflight Check if required
        if is_cors && requires_cors_preflight(&req.method, &req.headers) {
            let mut preflight_req = HttpRequest::new("OPTIONS", req.url.clone());
            preflight_req
                .headers
                .set("Origin", req.client_origin.ascii_serialization());
            preflight_req
                .headers
                .set("Access-Control-Request-Method", req.method.clone());

            let custom_headers: Vec<String> = req
                .headers
                .iter()
                .filter(|(k, v)| {
                    !k.as_str().starts_with(':')
                        && !v.iter().all(|val| is_cors_safelisted_header(k, val))
                })
                .map(|(k, _)| k.to_string())
                .collect();

            if !custom_headers.is_empty() {
                preflight_req
                    .headers
                    .set("Access-Control-Request-Headers", custom_headers.join(", "));
            }

            let preflight_resp = self.client.execute(preflight_req)?;
            validate_preflight_response(
                &preflight_resp.headers,
                &req.client_origin,
                &req.method,
                &custom_headers,
                credentials_included,
            )?;
        }

        // 5. Construct actual HTTP request
        let mut http_req = HttpRequest::new(&req.method, req.url.clone());
        for (k, v) in req.headers.iter() {
            if let Some(first_val) = v.first() {
                http_req.headers.set(k.clone(), first_val.clone());
            }
        }
        if let Some(ref b) = req.body {
            http_req.body = b.clone();
        }

        // Origin header injection for CORS / cross-origin requests
        if is_cors {
            http_req
                .headers
                .set("Origin", req.client_origin.ascii_serialization());
        }

        // Cookie header injection
        if credentials_included {
            let is_safe_method = req.method == "GET" || req.method == "HEAD";
            if let Some(cookie_hdr) = self.cookie_jar.lock().unwrap().get_cookie_header(
                &req.url,
                !is_same_origin,
                is_safe_method,
            ) {
                http_req.headers.set("Cookie", cookie_hdr);
            }
        }

        // Referrer policy injection
        if let Some(ref ref_url) = req.referrer {
            match req.referrer_policy {
                ReferrerPolicy::NoReferrer => {}
                ReferrerPolicy::SameOrigin => {
                    if is_same_origin {
                        http_req.headers.set("Referer", ref_url.clone());
                    }
                }
                ReferrerPolicy::StrictOriginWhenCrossOrigin => {
                    if is_same_origin {
                        http_req.headers.set("Referer", ref_url.clone());
                    } else if req.client_origin.is_secure() || !req.url.origin().is_secure() {
                        http_req
                            .headers
                            .set("Referer", req.client_origin.ascii_serialization());
                    }
                }
            }
        }

        // 6. Execute network request
        let http_resp = self.client.execute(http_req)?;

        // 7. Validate CORS response if CORS mode
        if is_cors {
            validate_cors_response(&http_resp.headers, &req.client_origin, credentials_included)?;
        }

        // 8. Extract Set-Cookie headers into CookieJar
        for cookie_str in http_resp.headers.get_all("set-cookie") {
            let _ = self.cookie_jar.lock().unwrap().store_set_cookie(
                cookie_str,
                &http_resp.url,
                &self.psl,
            );
        }

        let ok = http_resp.status >= 200 && http_resp.status < 300;

        Ok(FetchResponse {
            status: http_resp.status,
            status_text: http_resp.status_text,
            headers: http_resp.headers,
            body: http_resp.body,
            url: http_resp.url,
            redirected: http_resp.redirected,
            ok,
        })
    }

    fn fetch_data_url(&self, req: &FetchRequest) -> Result<FetchResponse, FetchError> {
        let full_url = req.url.serialize();
        let payload = full_url.strip_prefix("data:").unwrap_or("");
        let (metadata, data) = match payload.split_once(',') {
            Some((m, d)) => (m, d),
            None => ("", payload),
        };

        let is_base64 = metadata.ends_with(";base64");
        let mime_type = if is_base64 {
            metadata.strip_suffix(";base64").unwrap_or("text/plain")
        } else if metadata.is_empty() {
            "text/plain"
        } else {
            metadata
        };

        let body_bytes = if is_base64 {
            // Simplified standard base64 decoding
            decode_base64(data)
        } else {
            data.as_bytes().to_vec()
        };

        let mut headers = HeaderMap::new();
        headers.set("Content-Type", mime_type);

        Ok(FetchResponse {
            status: 200,
            status_text: "OK".to_string(),
            headers,
            body: body_bytes,
            url: req.url.clone(),
            redirected: false,
            ok: true,
        })
    }
}

impl Default for FetchEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn decode_base64(input: &str) -> Vec<u8> {
    const B64_CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace() && *b != b'=')
        .collect();
    let mut out = Vec::new();

    for chunk in clean.chunks(4) {
        let mut acc = 0u32;
        let mut bits = 0;
        for &b in chunk {
            if let Some(pos) = B64_CHARS.iter().position(|&x| x == b) {
                acc = (acc << 6) | (pos as u32);
                bits += 6;
            }
        }
        while bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xFF) as u8);
        }
    }
    out
}
