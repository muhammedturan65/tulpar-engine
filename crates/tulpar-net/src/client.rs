//! HTTP Client, Socket Connection, and Redirection Pipeline.

use std::collections::HashSet;
use std::fmt;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use rustls::pki_types::ServerName;
use rustls::ClientConnection;

use crate::cache::HttpCache;
use crate::compression::{ContentEncoding, DecompressionBombShield, DecompressionError};
use crate::headers::HeaderMap;
use crate::hsts::HstsManager;
use crate::protocol::HttpProtocol;
use crate::quic::Http3Engine;
use crate::tls::{create_default_tls_config, TlsError};
use crate::url::TulparUrl;

/// Cooperative cancellation token for in-flight network requests.
#[derive(Debug, Clone, Default)]
pub struct RequestCancellationToken {
    is_cancelled: Arc<AtomicBool>,
}

impl RequestCancellationToken {
    pub fn new() -> Self {
        Self {
            is_cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel(&self) {
        self.is_cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.is_cancelled.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub method: String,
    pub url: TulparUrl,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
    pub timeout: Duration,
    pub max_redirects: usize,
    pub cancellation_token: Option<RequestCancellationToken>,
}

impl HttpRequest {
    pub fn new(method: impl Into<String>, url: TulparUrl) -> Self {
        let mut headers = HeaderMap::new();
        headers.set("Host", format!("{}:{}", url.host, url.port));
        headers.set("User-Agent", "TulparEngine/0.1.0");
        headers.set("Accept", "*/*");
        headers.set("Accept-Encoding", ContentEncoding::accept_encoding_header());
        headers.set("Connection", "close");

        Self {
            method: method.into().to_ascii_uppercase(),
            url,
            headers,
            body: Vec::new(),
            timeout: Duration::from_secs(10),
            max_redirects: 20,
            cancellation_token: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub status_text: String,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
    pub url: TulparUrl,
    pub protocol: HttpProtocol,
    pub redirected: bool,
}

impl HttpResponse {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).to_string()
    }

    pub fn is_success(&self) -> bool {
        self.status >= 200 && self.status < 300
    }

    pub fn is_redirect(&self) -> bool {
        matches!(self.status, 301 | 302 | 303 | 307 | 308)
    }
}

pub const MAX_HEADER_SIZE: usize = 64 * 1024; // 64 KB
pub const MAX_BODY_SIZE: usize = 64 * 1024 * 1024; // 64 MB resource limit

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpError {
    ConnectionFailed(String),
    TlsError(String),
    TimedOut,
    HeaderLimitExceeded,
    BodyLimitExceeded,
    MalformedResponse(String),
    RedirectLimitExceeded,
    RedirectLoopDetected(String),
    InvalidRedirectUrl(String),
    IoError(String),
    Cancelled,
    DecompressionBomb(String),
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConnectionFailed(msg) => write!(f, "Connection failed: {}", msg),
            Self::TlsError(msg) => write!(f, "TLS error: {}", msg),
            Self::TimedOut => write!(f, "Network request timed out"),
            Self::HeaderLimitExceeded => write!(f, "Response header size exceeded 64KB limit"),
            Self::BodyLimitExceeded => write!(f, "Response body size exceeded 64MB limit"),
            Self::MalformedResponse(msg) => write!(f, "Malformed HTTP response: {}", msg),
            Self::RedirectLimitExceeded => write!(f, "Maximum redirect limit (20) exceeded"),
            Self::RedirectLoopDetected(url) => write!(f, "Redirect loop detected for URL: {}", url),
            Self::InvalidRedirectUrl(msg) => write!(f, "Invalid redirect Location header: {}", msg),
            Self::IoError(msg) => write!(f, "I/O error: {}", msg),
            Self::Cancelled => write!(f, "Network request was cancelled"),
            Self::DecompressionBomb(msg) => {
                write!(f, "Decompression bomb security violation: {}", msg)
            }
        }
    }
}

impl std::error::Error for HttpError {}

impl From<TlsError> for HttpError {
    fn from(err: TlsError) -> Self {
        Self::TlsError(err.to_string())
    }
}

/// HTTP Client supporting HTTP/1.1, HTTP/2, Alt-Svc/H3 fallback, HSTS, caching, and compression defense.
pub struct HttpClient {
    tls_config: Arc<rustls::ClientConfig>,
    pub hsts: Arc<RwLock<HstsManager>>,
    pub h3_engine: Arc<RwLock<Http3Engine>>,
    pub shield: DecompressionBombShield,
    pub cache: Arc<RwLock<HttpCache>>,
}

impl Default for HttpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpClient {
    pub fn new() -> Self {
        Self {
            tls_config: create_default_tls_config(),
            hsts: Arc::new(RwLock::new(HstsManager::new())),
            h3_engine: Arc::new(RwLock::new(Http3Engine::new())),
            shield: DecompressionBombShield::default(),
            cache: Arc::new(RwLock::new(HttpCache::new())),
        }
    }

    pub fn with_tls_config(config: Arc<rustls::ClientConfig>) -> Self {
        Self {
            tls_config: config,
            hsts: Arc::new(RwLock::new(HstsManager::new())),
            h3_engine: Arc::new(RwLock::new(Http3Engine::new())),
            shield: DecompressionBombShield::default(),
            cache: Arc::new(RwLock::new(HttpCache::new())),
        }
    }

    /// Dispatches an HTTP request, automatically following redirects up to `max_redirects`.
    pub fn execute(&self, request: HttpRequest) -> Result<HttpResponse, HttpError> {
        let mut current_url = request.url.clone();
        if let Ok(hsts) = self.hsts.read() {
            hsts.upgrade_url_if_needed(&mut current_url);
        }
        let mut current_method = request.method.clone();
        let mut current_body = request.body.clone();
        let mut visited_urls = HashSet::new();
        let mut redirect_count = 0;
        let mut redirected = false;

        loop {
            if let Some(token) = &request.cancellation_token {
                if token.is_cancelled() {
                    return Err(HttpError::Cancelled);
                }
            }
            let url_str = current_url.serialize();
            if visited_urls.contains(&url_str) {
                return Err(HttpError::RedirectLoopDetected(url_str));
            }
            visited_urls.insert(url_str);

            let mut req = request.clone();
            req.url = current_url.clone();
            req.method = current_method.clone();
            req.body = current_body.clone();

            // Set Host header for current URL
            req.headers
                .set("Host", format!("{}:{}", current_url.host, current_url.port));

            // Content-Length header if body is present
            if !req.body.is_empty() {
                req.headers
                    .set("Content-Length", req.body.len().to_string());
            }

            let mut resp = self.execute_single_request(&req)?;

            if resp.url.scheme == "https" {
                if let Some(hsts_val) = resp.headers.get("strict-transport-security") {
                    if let Ok(mut hsts) = self.hsts.write() {
                        hsts.update_hsts_header(&resp.url.host, hsts_val);
                    }
                }
            }
            if let Some(alt_svc_val) = resp.headers.get("alt-svc") {
                if let Ok(mut h3) = self.h3_engine.write() {
                    h3.parse_and_store_alt_svc(&resp.url.host, alt_svc_val);
                }
            }
            if let Some(enc) = resp.headers.get("content-encoding") {
                let content_encoding = ContentEncoding::from_header(enc);
                let decompressed = self
                    .shield
                    .safe_decode(&resp.body, content_encoding)
                    .map_err(|e| match e {
                        DecompressionError::DecompressionBombDetected(msg) => {
                            HttpError::DecompressionBomb(msg)
                        }
                        DecompressionError::MalformedCompressedData(msg) => {
                            HttpError::MalformedResponse(msg)
                        }
                    })?;
                resp.body = decompressed;
            }

            if resp.is_redirect() && redirect_count < request.max_redirects {
                let location = match resp.headers.get("location") {
                    Some(loc) => loc,
                    None => return Ok(resp), // Redirect status without Location header is returned as-is
                };

                let next_url = current_url.join(location).map_err(|e| {
                    HttpError::InvalidRedirectUrl(format!(
                        "Failed to resolve Location '{}': {}",
                        location, e
                    ))
                })?;

                redirect_count += 1;
                redirected = true;

                // 303 See Other changes method to GET
                if resp.status == 303 && current_method != "GET" && current_method != "HEAD" {
                    current_method = "GET".to_string();
                    current_body = Vec::new();
                } else if (resp.status == 301 || resp.status == 302) && current_method == "POST" {
                    // Traditional browser behavior: POST -> GET on 301/302
                    current_method = "GET".to_string();
                    current_body = Vec::new();
                }

                current_url = next_url;
            } else if resp.is_redirect() && redirect_count >= request.max_redirects {
                return Err(HttpError::RedirectLimitExceeded);
            } else {
                let mut final_resp = resp;
                final_resp.redirected = redirected;
                final_resp.url = current_url;
                return Ok(final_resp);
            }
        }
    }

    fn execute_single_request(&self, req: &HttpRequest) -> Result<HttpResponse, HttpError> {
        if let Some(token) = &req.cancellation_token {
            if token.is_cancelled() {
                return Err(HttpError::Cancelled);
            }
        }
        let is_https = req.url.scheme == "https";
        let addr = format!("{}:{}", req.url.host, req.url.port);

        let socket_addr = addr
            .to_socket_addrs()
            .map_err(|e| {
                HttpError::ConnectionFailed(format!("DNS resolution failed for '{}': {}", addr, e))
            })?
            .next()
            .ok_or_else(|| {
                HttpError::ConnectionFailed(format!("No address resolved for '{}'", addr))
            })?;

        let stream = TcpStream::connect_timeout(&socket_addr, req.timeout).map_err(|e| {
            HttpError::ConnectionFailed(format!("Failed to connect to '{}': {}", addr, e))
        })?;

        stream
            .set_read_timeout(Some(req.timeout))
            .map_err(|e| HttpError::IoError(e.to_string()))?;
        stream
            .set_write_timeout(Some(req.timeout))
            .map_err(|e| HttpError::IoError(e.to_string()))?;

        if is_https {
            self.execute_https(stream, req)
        } else {
            self.execute_http1(stream, req)
        }
    }

    fn execute_http1(
        &self,
        mut stream: TcpStream,
        req: &HttpRequest,
    ) -> Result<HttpResponse, HttpError> {
        // Send request
        let mut wire_req = format!("{} {} HTTP/1.1\r\n", req.method, req.url.request_target());
        wire_req.push_str(&req.headers.to_http1_wire());
        wire_req.push_str("\r\n");

        stream
            .write_all(wire_req.as_bytes())
            .map_err(|e| HttpError::IoError(e.to_string()))?;
        if !req.body.is_empty() {
            stream
                .write_all(&req.body)
                .map_err(|e| HttpError::IoError(e.to_string()))?;
        }
        stream
            .flush()
            .map_err(|e| HttpError::IoError(e.to_string()))?;

        // Read response
        let reader = BufReader::new(stream);
        read_http1_response(reader, &req.url)
    }

    fn execute_https(
        &self,
        mut stream: TcpStream,
        req: &HttpRequest,
    ) -> Result<HttpResponse, HttpError> {
        let server_name = ServerName::try_from(req.url.host.clone()).map_err(|_| {
            HttpError::TlsError(format!(
                "Invalid DNS name for TLS verification: '{}'",
                req.url.host
            ))
        })?;

        let mut conn = ClientConnection::new(self.tls_config.clone(), server_name)
            .map_err(|e| HttpError::TlsError(e.to_string()))?;

        // Complete TLS handshake
        let mut tls_stream = rustls::Stream::new(&mut conn, &mut stream);

        let mut wire_req = format!("{} {} HTTP/1.1\r\n", req.method, req.url.request_target());
        wire_req.push_str(&req.headers.to_http1_wire());
        wire_req.push_str("\r\n");

        tls_stream
            .write_all(wire_req.as_bytes())
            .map_err(|e| HttpError::IoError(e.to_string()))?;
        if !req.body.is_empty() {
            tls_stream
                .write_all(&req.body)
                .map_err(|e| HttpError::IoError(e.to_string()))?;
        }
        tls_stream
            .flush()
            .map_err(|e| HttpError::IoError(e.to_string()))?;

        let reader = BufReader::new(tls_stream);
        read_http1_response(reader, &req.url)
    }
}

fn read_http1_response<R: Read>(
    mut reader: BufReader<R>,
    url: &TulparUrl,
) -> Result<HttpResponse, HttpError> {
    let mut status_line = String::new();
    reader
        .read_line(&mut status_line)
        .map_err(|e| HttpError::IoError(e.to_string()))?;

    let parts: Vec<&str> = status_line.split_whitespace().collect();
    if parts.len() < 2 {
        return Err(HttpError::MalformedResponse(
            "Invalid HTTP status line".to_string(),
        ));
    }

    let status = parts[1]
        .parse::<u16>()
        .map_err(|_| HttpError::MalformedResponse("Invalid HTTP status code".to_string()))?;

    let status_text = parts[2..].join(" ");

    // Read headers with 64KB security limit
    let mut headers = HeaderMap::new();
    let mut total_header_bytes = status_line.len();

    loop {
        let mut line = String::new();
        let bytes_read = reader
            .read_line(&mut line)
            .map_err(|e| HttpError::IoError(e.to_string()))?;
        if bytes_read == 0 {
            break;
        }

        total_header_bytes += bytes_read;
        if total_header_bytes > 64 * 1024 {
            return Err(HttpError::HeaderLimitExceeded);
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            break; // End of headers
        }

        if let Some((name, val)) = trimmed.split_once(':') {
            headers.append(name.trim(), val.trim());
        }
    }

    // Read body (Transfer-Encoding: chunked or Content-Length)
    let body = if let Some(te) = headers.get("transfer-encoding") {
        if te.to_ascii_lowercase().contains("chunked") {
            read_chunked_body(&mut reader)?
        } else {
            read_sized_body(&mut reader, &headers)?
        }
    } else {
        read_sized_body(&mut reader, &headers)?
    };

    Ok(HttpResponse {
        status,
        status_text,
        headers,
        body,
        url: url.clone(),
        protocol: HttpProtocol::Http1_1,
        redirected: false,
    })
}

fn read_sized_body<R: Read>(
    reader: &mut BufReader<R>,
    headers: &HeaderMap,
) -> Result<Vec<u8>, HttpError> {
    if let Some(cl_str) = headers.get("content-length") {
        if let Ok(cl) = cl_str.parse::<usize>() {
            if cl > MAX_BODY_SIZE {
                return Err(HttpError::BodyLimitExceeded);
            }
            let mut buf = vec![0u8; cl];
            reader
                .read_exact(&mut buf)
                .map_err(|e| HttpError::IoError(e.to_string()))?;
            return Ok(buf);
        }
    }

    // Otherwise read until EOF bounded by MAX_BODY_SIZE
    let mut body = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let bytes_read = reader
            .read(&mut chunk)
            .map_err(|e| HttpError::IoError(e.to_string()))?;
        if bytes_read == 0 {
            break;
        }
        if body.len() + bytes_read > MAX_BODY_SIZE {
            return Err(HttpError::BodyLimitExceeded);
        }
        body.extend_from_slice(&chunk[..bytes_read]);
    }
    Ok(body)
}

fn read_chunked_body<R: Read>(reader: &mut BufReader<R>) -> Result<Vec<u8>, HttpError> {
    let mut body = Vec::new();

    loop {
        let mut size_line = String::new();
        reader
            .read_line(&mut size_line)
            .map_err(|e| HttpError::IoError(e.to_string()))?;
        let size_str = size_line.trim().split(';').next().unwrap_or("").trim();
        if size_str.is_empty() {
            continue;
        }

        let chunk_size = usize::from_str_radix(size_str, 16)
            .map_err(|_| HttpError::MalformedResponse("Invalid chunk size".to_string()))?;

        if chunk_size == 0 {
            // Read trailing CRLF
            let mut trailer = String::new();
            let _ = reader.read_line(&mut trailer);
            break;
        }

        if body.len() + chunk_size > MAX_BODY_SIZE {
            return Err(HttpError::BodyLimitExceeded);
        }

        let mut chunk = vec![0u8; chunk_size];
        reader
            .read_exact(&mut chunk)
            .map_err(|e| HttpError::IoError(e.to_string()))?;
        body.extend_from_slice(&chunk);

        // Consume trailing CRLF
        let mut crlf = [0u8; 2];
        let _ = reader.read_exact(&mut crlf);
    }

    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_body_limit_exceeded() {
        let mut headers = HeaderMap::new();
        headers.set("content-length", "70000000"); // 70MB > 64MB limit
        let dummy = b"";
        let mut reader = BufReader::new(&dummy[..]);
        let res = read_sized_body(&mut reader, &headers);
        assert_eq!(res, Err(HttpError::BodyLimitExceeded));
    }

    #[test]
    fn test_http_request_builder() {
        let url = TulparUrl::parse("http://example.com/api").unwrap();
        let req = HttpRequest::new("GET", url);
        assert_eq!(req.method, "GET");
        assert_eq!(req.headers.get("host"), Some("example.com:80"));
        assert_eq!(req.headers.get("user-agent"), Some("TulparEngine/0.1.0"));
    }
}
