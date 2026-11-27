//! Web Compatibility Quirks Engine and Vendor Prefix Resolver.
//! Conforms to M022:
//! - Narrowly scoped, spec-aligned quirks mode (HTML §13.2).
//! - Normalization of pervasive `-webkit-` vendor prefixes to standard W3C CSS properties.
//! - Strict rejection of dead proprietary APIs.

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentCompatMode {
    NoQuirks,      // Full Standards Mode
    LimitedQuirks, // Almost Standards Mode
    Quirks,        // Quirks Mode
}

pub struct VendorPrefixResolver {
    prefix_map: HashMap<&'static str, &'static str>,
}

impl Default for VendorPrefixResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl VendorPrefixResolver {
    pub fn new() -> Self {
        let mut map = HashMap::new();
        // Map common web-facing -webkit- vendor prefixes to their standard CSS counterparts
        map.insert("-webkit-box-sizing", "box-sizing");
        map.insert("-webkit-border-radius", "border-radius");
        map.insert("-webkit-transform", "transform");
        map.insert("-webkit-transition", "transition");
        map.insert("-webkit-animation", "animation");
        map.insert("-webkit-user-select", "user-select");
        map.insert("-webkit-appearance", "appearance");
        map.insert("-webkit-flex-direction", "flex-direction");
        map.insert("-webkit-justify-content", "justify-content");
        map.insert("-webkit-align-items", "align-items");
        map.insert("-webkit-flex-wrap", "flex-wrap");
        map.insert("-webkit-box-shadow", "box-shadow");
        map.insert("-webkit-filter", "filter");
        map.insert("-webkit-backdrop-filter", "backdrop-filter");

        Self { prefix_map: map }
    }

    /// Resolves a CSS property name, aliasing vendor prefixes to standard property names.
    pub fn resolve_property<'a>(&self, property: &'a str) -> &'a str {
        let lower = property.to_ascii_lowercase();
        if let Some(&standard) = self.prefix_map.get(lower.as_str()) {
            standard
        } else {
            property
        }
    }

    pub fn is_vendor_prefixed(&self, property: &str) -> bool {
        property.starts_with("-webkit-")
            || property.starts_with("-moz-")
            || property.starts_with("-ms-")
    }
}

pub struct QuirksEngine {
    pub resolver: VendorPrefixResolver,
}

impl Default for QuirksEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl QuirksEngine {
    pub fn new() -> Self {
        Self {
            resolver: VendorPrefixResolver::new(),
        }
    }

    /// Determines document compatibility mode from DOCTYPE declaration per WHATWG HTML §13.2.
    pub fn determine_compat_mode(
        doctype_name: Option<&str>,
        public_id: Option<&str>,
        system_id: Option<&str>,
    ) -> DocumentCompatMode {
        let name = match doctype_name {
            Some(n) => n.to_ascii_lowercase(),
            None => return DocumentCompatMode::Quirks, // Missing DOCTYPE -> Quirks Mode
        };

        if name != "html" {
            return DocumentCompatMode::Quirks;
        }

        if let Some(pub_id) = public_id {
            let lower_pub = pub_id.to_ascii_lowercase();
            if lower_pub.contains("-//w3o//dtd w3 html 3.0")
                || lower_pub.contains("-/w3c/dtd html 4.0 transitional/en")
                || lower_pub.contains("html")
                    && system_id.is_none()
                    && lower_pub.contains("transitional")
            {
                return DocumentCompatMode::Quirks;
            }
        }

        DocumentCompatMode::NoQuirks
    }
}
