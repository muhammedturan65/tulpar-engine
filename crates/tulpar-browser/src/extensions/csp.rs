//! Manifest V3 Content Security Policy (CSP) Evaluator (ADR-0030).
//!
//! Enforces the W3C / Chrome MV3 security boundary:
//! - Disallows remote code execution (`script-src 'self' 'wasm-unsafe-eval'`).
//! - Disallows `unsafe-eval` for arbitrary JavaScript execution.
//! - Disallows `unsafe-inline` scripts in extension pages.
//! - Disallows plugins (`object-src 'self'`).

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtensionCspViolation {
    RemoteScriptDisallowed(String),
    InlineScriptDisallowed,
    EvalDisallowed,
    DisallowedPluginObject(String),
}

impl std::fmt::Display for ExtensionCspViolation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RemoteScriptDisallowed(src) => write!(
                f,
                "Extension CSP Violation: Remote script loading is disallowed in Manifest V3 ('{}'). All code must be bundled within the extension package.",
                src
            ),
            Self::InlineScriptDisallowed => write!(
                f,
                "Extension CSP Violation: Inline script execution is disallowed in Manifest V3. Use external bundled script files."
            ),
            Self::EvalDisallowed => write!(
                f,
                "Extension CSP Violation: 'eval()' and dynamic string code evaluation are disallowed in Manifest V3."
            ),
            Self::DisallowedPluginObject(src) => write!(
                f,
                "Extension CSP Violation: Object/plugin loading ('{}') is disallowed.",
                src
            ),
        }
    }
}

impl std::error::Error for ExtensionCspViolation {}

/// Extension CSP Manager implementing Manifest V3 baseline.
#[derive(Debug, Clone)]
pub struct ExtensionCsp {
    extension_id: String,
}

impl ExtensionCsp {
    pub fn new(extension_id: &str) -> Self {
        Self {
            extension_id: extension_id.to_string(),
        }
    }

    /// Evaluates whether a script source URI is permitted to execute inside an extension page.
    pub fn validate_script_source(&self, src: &str) -> Result<(), ExtensionCspViolation> {
        let trimmed = src.trim();

        // 1. Disallow inline scripts
        if trimmed.is_empty() || trimmed.starts_with("javascript:") {
            return Err(ExtensionCspViolation::InlineScriptDisallowed);
        }

        // 2. Disallow remote scripts (http:// or https:// or ftp://)
        if trimmed.starts_with("http://")
            || trimmed.starts_with("https://")
            || trimmed.starts_with("//")
            || trimmed.starts_with("ftp://")
        {
            return Err(ExtensionCspViolation::RemoteScriptDisallowed(trimmed.to_string()));
        }

        // 3. Allow self-extension sources (relative or extension://<id>/...)
        let expected_origin = format!("extension://{}/", self.extension_id);
        if trimmed.starts_with(&expected_origin)
            || (!trimmed.contains("://") && !trimmed.starts_with("//"))
        {
            return Ok(());
        }

        // Disallow other extensions or foreign schemes
        Err(ExtensionCspViolation::RemoteScriptDisallowed(trimmed.to_string()))
    }

    /// Checks if dynamic code evaluation (eval / Function) is allowed. Always false in MV3.
    pub fn is_eval_allowed(&self) -> Result<(), ExtensionCspViolation> {
        Err(ExtensionCspViolation::EvalDisallowed)
    }

    /// Checks if WebAssembly compilation is allowed ('wasm-unsafe-eval' is permitted in MV3).
    pub fn is_wasm_eval_allowed(&self) -> bool {
        true
    }
}
