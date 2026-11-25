//! Cross-Origin Resource Sharing (CORS) validation per WHATWG Fetch Standard.

use crate::headers::{HeaderMap, HeaderName};
use crate::url::Origin;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CorsError {
    MissingAllowOriginHeader,
    DisallowedOrigin(String),
    WildcardOriginWithCredentials,
    MissingAllowCredentialsHeader,
    DisallowedMethod(String),
    DisallowedHeader(String),
}

impl fmt::Display for CorsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingAllowOriginHeader => {
                write!(
                    f,
                    "No 'Access-Control-Allow-Origin' header is present on the requested resource"
                )
            }
            Self::DisallowedOrigin(origin) => {
                write!(f, "The 'Access-Control-Allow-Origin' header has a value that does not match origin '{}'", origin)
            }
            Self::WildcardOriginWithCredentials => {
                write!(f, "Wildcard '*' in 'Access-Control-Allow-Origin' cannot be used when credentials mode is 'include'")
            }
            Self::MissingAllowCredentialsHeader => {
                write!(f, "'Access-Control-Allow-Credentials' must be 'true' when credentials mode is 'include'")
            }
            Self::DisallowedMethod(method) => {
                write!(
                    f,
                    "Method '{}' is not allowed by 'Access-Control-Allow-Methods'",
                    method
                )
            }
            Self::DisallowedHeader(hdr) => {
                write!(
                    f,
                    "Request header '{}' is not allowed by 'Access-Control-Allow-Headers'",
                    hdr
                )
            }
        }
    }
}

impl std::error::Error for CorsError {}

/// Checks if an HTTP method is a CORS-safelisted method per WHATWG Fetch §2.2.1.
pub fn is_cors_safelisted_method(method: &str) -> bool {
    let m = method.to_ascii_uppercase();
    matches!(m.as_str(), "GET" | "HEAD" | "POST")
}

/// Checks if a request header is a CORS-safelisted header per WHATWG Fetch §2.2.2.
pub fn is_cors_safelisted_header(name: &HeaderName, value: &str) -> bool {
    let n = name.as_str();
    match n {
        "accept" | "accept-language" | "content-language" => true,
        "content-type" => {
            let v_clean = value
                .split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            matches!(
                v_clean.as_str(),
                "application/x-www-form-urlencoded" | "multipart/form-data" | "text/plain"
            )
        }
        _ => false,
    }
}

/// Checks if a header name is a CORS-safelisted header name per WHATWG Fetch §2.2.2.
pub fn is_cors_safelisted_header_name(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    matches!(
        n.as_str(),
        "accept" | "accept-language" | "content-language" | "content-type"
    )
}

/// Determines whether a CORS preflight OPTIONS request is required per WHATWG Fetch §4.4.
pub fn requires_cors_preflight(method: &str, headers: &HeaderMap) -> bool {
    // 1. Non-simple method requires preflight
    if !is_cors_safelisted_method(method) {
        return true;
    }

    // 2. Non-safelisted headers require preflight
    for (name, values) in headers.iter() {
        for val in values {
            if !is_cors_safelisted_header(name, val) {
                return true;
            }
        }
    }

    false
}

/// Validates CORS response headers against the request Origin and credentials mode per WHATWG Fetch §4.4.
pub fn validate_cors_response(
    response_headers: &HeaderMap,
    request_origin: &Origin,
    credentials_included: bool,
) -> Result<(), CorsError> {
    let allow_origin_val = response_headers
        .get("access-control-allow-origin")
        .ok_or(CorsError::MissingAllowOriginHeader)?
        .trim();

    let client_origin_str = request_origin.ascii_serialization();

    if allow_origin_val == "*" {
        if credentials_included {
            return Err(CorsError::WildcardOriginWithCredentials);
        }
    } else if allow_origin_val != client_origin_str {
        return Err(CorsError::DisallowedOrigin(client_origin_str));
    }

    if credentials_included {
        let allow_creds = response_headers
            .get("access-control-allow-credentials")
            .map(|s| s.trim().eq_ignore_ascii_case("true"))
            .unwrap_or(false);

        if !allow_creds {
            return Err(CorsError::MissingAllowCredentialsHeader);
        }
    }

    Ok(())
}

/// Validates preflight OPTIONS response headers per WHATWG Fetch §4.4.
pub fn validate_preflight_response(
    response_headers: &HeaderMap,
    request_origin: &Origin,
    requested_method: &str,
    requested_headers: &[String],
    credentials_included: bool,
) -> Result<(), CorsError> {
    // 1. Validate basic CORS response (Origin & Credentials)
    validate_cors_response(response_headers, request_origin, credentials_included)?;

    // 2. Validate allowed method
    if !is_cors_safelisted_method(requested_method) {
        let allowed_methods = response_headers
            .get("access-control-allow-methods")
            .unwrap_or("");

        let method_matches = allowed_methods.split(',').any(|m| {
            let m_clean = m.trim();
            m_clean == "*" || m_clean.eq_ignore_ascii_case(requested_method)
        });

        if !method_matches {
            return Err(CorsError::DisallowedMethod(requested_method.to_string()));
        }
    }

    // 3. Validate allowed headers (excluding CORS-safelisted headers per WHATWG Fetch §4.4)
    if !requested_headers.is_empty() {
        let allowed_headers = response_headers
            .get("access-control-allow-headers")
            .unwrap_or("");

        for req_hdr in requested_headers {
            let hdr_clean = req_hdr.trim();
            if is_cors_safelisted_header_name(hdr_clean) {
                continue;
            }
            let matches = allowed_headers.split(',').any(|h| {
                let h_clean = h.trim();
                h_clean == "*" || h_clean.eq_ignore_ascii_case(hdr_clean)
            });

            if !matches {
                return Err(CorsError::DisallowedHeader(hdr_clean.to_string()));
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cors_simple_methods_and_headers() {
        assert!(is_cors_safelisted_method("GET"));
        assert!(is_cors_safelisted_method("post"));
        assert!(!is_cors_safelisted_method("DELETE"));
        assert!(!is_cors_safelisted_method("PUT"));

        let mut headers = HeaderMap::new();
        headers.set("Accept", "text/html");
        headers.set("Content-Type", "application/x-www-form-urlencoded");
        assert!(!requires_cors_preflight("GET", &headers));

        // Non-simple header requires preflight
        headers.set("X-Custom-Auth", "secret");
        assert!(requires_cors_preflight("GET", &headers));
    }

    #[test]
    fn test_cors_response_validation_rules() {
        let origin = Origin::new("https", "myclient.com", 443);

        // Valid wildcard without credentials
        let mut h1 = HeaderMap::new();
        h1.set("Access-Control-Allow-Origin", "*");
        assert!(validate_cors_response(&h1, &origin, false).is_ok());

        // Wildcard WITH credentials must be rejected
        assert_eq!(
            validate_cors_response(&h1, &origin, true).unwrap_err(),
            CorsError::WildcardOriginWithCredentials
        );

        // Matching origin with credentials
        let mut h2 = HeaderMap::new();
        h2.set("Access-Control-Allow-Origin", "https://myclient.com");
        h2.set("Access-Control-Allow-Credentials", "true");
        assert!(validate_cors_response(&h2, &origin, true).is_ok());

        // Missing credentials header when credentials included
        let mut h3 = HeaderMap::new();
        h3.set("Access-Control-Allow-Origin", "https://myclient.com");
        assert_eq!(
            validate_cors_response(&h3, &origin, true).unwrap_err(),
            CorsError::MissingAllowCredentialsHeader
        );
    }
}
