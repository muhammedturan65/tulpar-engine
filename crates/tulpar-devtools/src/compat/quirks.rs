//! Web Compatibility Quirks Engine, Specification Registry, and Vendor Prefix Aliasing.
//! Conforms to WHATWG HTML §13.2 DOCTYPE sniffers, CSS Quirks Mode Level 1, and M029 standards.

use std::collections::HashMap;

/// Document Compatibility Mode classification (WHATWG HTML §13.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentCompatMode {
    /// Full Standards Mode (No-Quirks Mode)
    NoQuirks,
    /// Almost Standards Mode (Limited-Quirks Mode)
    LimitedQuirks,
    /// Quirks Mode (5-Quirks Mode)
    Quirks,
}

/// Specific layout and parsing quirks active when in Quirks Mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuirksLayoutFlags {
    /// Allows hashless hex color values (e.g., `bgcolor="ffffff"` -> `#ffffff`).
    pub hashless_hex_color: bool,
    /// Allows unitless length dimensions in quirks CSS declarations (e.g., `width: 200` -> `200px`).
    pub unitless_length: bool,
    /// Body element 100% height inheritance quirk.
    pub body_height_percentage: bool,
    /// Disables font size inheritance inside tables.
    pub table_font_inheritance_suppressed: bool,
    /// Treats line-height as font height for inline elements containing images.
    pub inline_box_line_height_quirk: bool,
}

impl QuirksLayoutFlags {
    pub fn for_mode(mode: DocumentCompatMode) -> Self {
        match mode {
            DocumentCompatMode::NoQuirks => Self {
                hashless_hex_color: false,
                unitless_length: false,
                body_height_percentage: false,
                table_font_inheritance_suppressed: false,
                inline_box_line_height_quirk: false,
            },
            DocumentCompatMode::LimitedQuirks => Self {
                hashless_hex_color: false,
                unitless_length: false,
                body_height_percentage: false,
                table_font_inheritance_suppressed: false,
                inline_box_line_height_quirk: true, // Only image line-height quirk active
            },
            DocumentCompatMode::Quirks => Self {
                hashless_hex_color: true,
                unitless_length: true,
                body_height_percentage: true,
                table_font_inheritance_suppressed: true,
                inline_box_line_height_quirk: true,
            },
        }
    }
}

/// Normative DOCTYPE Registry and Decision Table.
pub struct DoctypeSnifferRegistry;

impl DoctypeSnifferRegistry {
    /// Evaluates DOCTYPE tokens against normative WHATWG HTML §13.2 decision rules.
    pub fn determine_mode(
        name: Option<&str>,
        public_id: Option<&str>,
        system_id: Option<&str>,
        force_quirks: bool,
    ) -> DocumentCompatMode {
        if force_quirks {
            return DocumentCompatMode::Quirks;
        }

        let name = match name {
            Some(n) => n.to_ascii_lowercase(),
            None => return DocumentCompatMode::Quirks, // Missing DOCTYPE is always Quirks mode
        };

        if name != "html" {
            return DocumentCompatMode::Quirks;
        }

        let pub_id = public_id.map(|s| s.to_ascii_lowercase());
        let sys_id = system_id.map(|s| s.to_ascii_lowercase());

        // Quirks DOCTYPE public identifier prefixes
        const QUIRKS_PUBLIC_PREFIXES: &[&str] = &[
            "+//silmaril//dtd html pro v0r11 19970101//",
            "-//as//dtd html 3.0 aswedit + extensions//",
            "-//advasoft ltd//dtd html 3.0 aswedit + extensions//",
            "-//ietf//dtd html 2.0 level 1//",
            "-//ietf//dtd html 2.0 level 2//",
            "-//ietf//dtd html 2.0 strict level 1//",
            "-//ietf//dtd html 2.0 strict level 2//",
            "-//ietf//dtd html 2.0 strict//",
            "-//ietf//dtd html 2.0//",
            "-//ietf//dtd html 3.0//",
            "-//ietf//dtd html 3.2 final//",
            "-//ietf//dtd html 3.2//",
            "-//ietf//dtd html 3//",
            "-//ietf//dtd html level 0//",
            "-//ietf//dtd html level 1//",
            "-//ietf//dtd html level 2//",
            "-//ietf//dtd html level 3//",
            "-//ietf//dtd html strict level 0//",
            "-//ietf//dtd html strict level 1//",
            "-//ietf//dtd html strict level 2//",
            "-//ietf//dtd html strict level 3//",
            "-//ietf//dtd html strict//",
            "-//ietf//dtd html//",
            "-//metrius//dtd metrius presentational//",
            "-//novell//dtd novell html expert suite//",
            "-//o'reilly and associates//dtd html 2.0//",
            "-//o'reilly and associates//dtd html extended 1.0//",
            "-//spyglass//dtd html 2.0 extended//",
            "-//sq//dtd html 2.0 hotmetal + extensions//",
            "-//sun microsystems corp.//dtd hotjava html//",
            "-//sun microsystems corp.//dtd hotjava strict html//",
            "-//w3c//dtd html 3 1995-03-24//",
            "-//w3c//dtd html 3.2 draft//",
            "-//w3c//dtd html 3.2 final//",
            "-//w3c//dtd html 3.2//",
            "-//w3c//dtd html 3.2s draft//",
            "-//w3c//dtd html 4.0 frameset//",
            "-//w3c//dtd html 4.0 transitional//",
            "-//w3o//dtd w3 html 3.0//",
            "-//webtechs//dtd mozilla html 2.0//",
            "-//webtechs//dtd mozilla html//",
        ];

        if let Some(ref p) = pub_id {
            for prefix in QUIRKS_PUBLIC_PREFIXES {
                if p.starts_with(prefix) {
                    return DocumentCompatMode::Quirks;
                }
            }

            if sys_id.is_none() {
                if p.starts_with("-//w3c//dtd html 4.01 frameset//")
                    || p.starts_with("-//w3c//dtd html 4.01 transitional//")
                {
                    return DocumentCompatMode::Quirks;
                }
            }
        }

        // Limited-Quirks (Almost Standards) conditions
        if let Some(ref p) = pub_id {
            if p.starts_with("-//w3c//dtd xhtml 1.0 frameset//")
                || p.starts_with("-//w3c//dtd xhtml 1.0 transitional//")
            {
                return DocumentCompatMode::LimitedQuirks;
            }

            if sys_id.is_some() {
                if p.starts_with("-//w3c//dtd html 4.01 frameset//")
                    || p.starts_with("-//w3c//dtd html 4.01 transitional//")
                {
                    return DocumentCompatMode::LimitedQuirks;
                }
            }
        }

        // Standard HTML5 DOCTYPE (`<!DOCTYPE html>`)
        DocumentCompatMode::NoQuirks
    }
}

/// Vendor Prefix Aliasing Engine.
/// Maps `-webkit-`, `-moz-`, `-ms-` prefixes to standard W3C CSS properties.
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
        // WebKit prefixes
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
        map.insert("-webkit-flex", "flex");
        map.insert("-webkit-box-shadow", "box-shadow");
        map.insert("-webkit-filter", "filter");
        map.insert("-webkit-backdrop-filter", "backdrop-filter");
        // Mozilla prefixes
        map.insert("-moz-box-sizing", "box-sizing");
        map.insert("-moz-border-radius", "border-radius");
        map.insert("-moz-transform", "transform");
        map.insert("-moz-transition", "transition");
        map.insert("-moz-animation", "animation");
        map.insert("-moz-box-shadow", "box-shadow");
        map.insert("-moz-user-select", "user-select");
        // Microsoft prefixes
        map.insert("-ms-transform", "transform");
        map.insert("-ms-flexbox", "flex");
        map.insert("-ms-user-select", "user-select");

        Self { prefix_map: map }
    }

    /// Resolves property name, aliasing vendor prefixes to standard property names.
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

/// Intervention Type for Web Compatibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompatInterventionType {
    UserAgentSpoof,
    CssOverride,
    JsPolyfill,
}

/// An explicit Web Compatibility Intervention record.
#[derive(Debug, Clone)]
pub struct CompatIntervention {
    pub target_domain: &'static str,
    pub intervention_type: CompatInterventionType,
    pub rationale: &'static str,
    pub expiry_date: &'static str,
    pub bug_id: &'static str,
}

/// Explicit Registry of Web Compatibility Interventions.
pub struct CompatInterventionRegistry;

impl CompatInterventionRegistry {
    pub fn all_interventions() -> Vec<CompatIntervention> {
        vec![
            CompatIntervention {
                target_domain: "maps.google.com",
                intervention_type: CompatInterventionType::UserAgentSpoof,
                rationale: "Supply Chrome-compatible token to enable WebGL2 tile rendering",
                expiry_date: "2027-12-31",
                bug_id: "COMPAT-101",
            },
            CompatIntervention {
                target_domain: "m.youtube.com",
                intervention_type: CompatInterventionType::CssOverride,
                rationale: "Normalize touch action viewport scroll behavior",
                expiry_date: "2027-12-31",
                bug_id: "COMPAT-102",
            },
            CompatIntervention {
                target_domain: "twitter.com",
                intervention_type: CompatInterventionType::UserAgentSpoof,
                rationale: "Prevent legacy IE/Edge redirection fallback",
                expiry_date: "2027-06-30",
                bug_id: "COMPAT-103",
            },
        ]
    }

    /// Checks if a domain has an active compatibility intervention.
    pub fn find_intervention(domain: &str) -> Option<CompatIntervention> {
        for intervention in Self::all_interventions() {
            if domain.contains(intervention.target_domain) {
                return Some(intervention);
            }
        }
        None
    }
}

/// Unified Quirks & Compatibility Engine.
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

    pub fn determine_compat_mode(
        doctype_name: Option<&str>,
        public_id: Option<&str>,
        system_id: Option<&str>,
    ) -> DocumentCompatMode {
        DoctypeSnifferRegistry::determine_mode(doctype_name, public_id, system_id, false)
    }

    pub fn get_layout_flags(mode: DocumentCompatMode) -> QuirksLayoutFlags {
        QuirksLayoutFlags::for_mode(mode)
    }
}
