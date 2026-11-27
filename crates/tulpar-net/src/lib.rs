//! Tulpar Engine Networking, URL, WHATWG Fetch, CORS, and Navigation Stack.
//! Aligned with Milestone M006 and ADR-0004.

pub mod cache;
pub mod client;
pub mod compression;
pub mod cookie;
pub mod cors;
pub mod dns;
pub mod fetch;
pub mod h2;
pub mod headers;
pub mod hsts;
pub mod navigation;
pub mod protocol;
pub mod quic;
pub mod test_server;
pub mod tls;
pub mod url;

pub use cache::{
    CacheControlDirectives, CachePartitionKey, CacheResponseData, CachedResponse, HttpCache,
};
pub use client::{HttpClient, HttpError, HttpRequest, HttpResponse, RequestCancellationToken};
pub use compression::{
    compress_brotli, compress_gzip, compress_zstd, ContentEncoding, DecompressionBombShield,
    DecompressionError,
};
pub use cookie::{Cookie, CookieError, CookieJar, SameSite};
pub use cors::{
    is_cors_safelisted_header, is_cors_safelisted_method, requires_cors_preflight,
    validate_cors_response, validate_preflight_response, CorsError,
};
pub use dns::{
    CaptivePortalDetector, CaptivePortalState, DnsCache, DnsRecord, DnsResolutionResult,
    DnsResolver, DohPolicy, DohResolver, ProxyConfig, ProxyType, SystemDnsResolver,
};
pub use fetch::{
    CredentialsMode, FetchEngine, FetchError, FetchRequest, FetchResponse, ReferrerPolicy,
    RequestMode,
};
pub use h2::{
    flags, FrameType, H2Connection, H2Error, H2Frame, H2Settings, H2SocketSession, H2Stream,
    StreamPriority, StreamState, H2_CLIENT_PREFACE,
};
pub use headers::{HeaderError, HeaderMap, HeaderName};
pub use hsts::{HstsManager, HstsPolicy};
pub use navigation::{HistoryEntry, NavigationController, NavigationState};
pub use protocol::{HttpProtocol, ProtocolCapabilityMatrix};
pub use quic::{AltSvcEntry, Http3Engine, QuicConnectionState, QuicDatagram, QuicUdpEndpoint};
pub use test_server::{LocalTestServer, TestServerRequest, TestServerResponse};
pub use tls::{create_default_tls_config, TlsError};
pub use url::{Origin, TulparUrl, UrlParseError};
