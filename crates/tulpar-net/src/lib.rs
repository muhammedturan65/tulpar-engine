//! Tulpar Engine Networking, URL, WHATWG Fetch, CORS, and Navigation Stack.
//! Aligned with Milestone M006 and ADR-0004.

pub mod client;
pub mod cookie;
pub mod cors;
pub mod fetch;
pub mod headers;
pub mod navigation;
pub mod protocol;
pub mod test_server;
pub mod tls;
pub mod url;

pub use client::{HttpClient, HttpError, HttpRequest, HttpResponse};
pub use cookie::{Cookie, CookieError, CookieJar, SameSite};
pub use cors::{
    is_cors_safelisted_header, is_cors_safelisted_method, requires_cors_preflight,
    validate_cors_response, validate_preflight_response, CorsError,
};
pub use fetch::{
    CredentialsMode, FetchEngine, FetchError, FetchRequest, FetchResponse, ReferrerPolicy,
    RequestMode,
};
pub use headers::{HeaderError, HeaderMap, HeaderName};
pub use navigation::{HistoryEntry, NavigationController, NavigationState};
pub use protocol::{HttpProtocol, ProtocolCapabilityMatrix};
pub use test_server::{LocalTestServer, TestServerRequest, TestServerResponse};
pub use tls::{create_default_tls_config, TlsError};
pub use url::{Origin, TulparUrl, UrlParseError};
