//! Manifest V3 Extensions Platform, Security Engine, and Runtime Manager (ADR-0030).
//!
//! Subsystems:
//! - Manifest V3 Schema Validator (`manifest`)
//! - Permissions & Host Match Pattern Engine (`permissions`)
//! - Extension CSP Enforcer (`csp`)
//! - DeclarativeNetRequest Rule Engine (`dnr`)
//! - Content Script Isolated Worlds (`isolated_world`)
//! - Package Signing, Revocation, and Anti-Downgrade (`signing`)
//! - Privilege Escalation Defense & Threat Model (`threat_model`)
//! - Method/Event/Permission Compatibility Matrix (`compatibility_matrix`)

pub mod compatibility_matrix;
pub mod csp;
pub mod dnr;
pub mod isolated_world;
pub mod manifest;
pub mod permissions;
pub mod signing;
pub mod threat_model;

pub use compatibility_matrix::{
    ApiMemberKind, CompatibilityStatus, ExtensionApiEntry, ExtensionCompatibilityMatrix,
};
pub use csp::{ExtensionCsp, ExtensionCspViolation};
pub use dnr::{
    DnrDecision, DnrEngine, DnrError, DnrRule, HeaderModification, HeaderOperation, ResourceType,
    RuleAction, RuleCondition, MAX_DYNAMIC_RULES, MAX_SESSION_RULES, MAX_STATIC_RULES,
};
pub use isolated_world::{ExecutionWorldId, IsolatedWorldManager, ScriptExecutionScope};
pub use manifest::{
    ActionConfig, BackgroundConfig, ContentScriptConfig, DeclarativeNetRequestConfig,
    DnrRulesetConfig, ExtensionManifestV3, ManifestError, RunAt,
};
pub use permissions::{
    ExtensionPermissions, HostMatchPattern, PERM_ALARMS, PERM_CONTEXT_MENUS, PERM_COOKIES,
    PERM_DECLARATIVE_NET_REQUEST, PERM_DOWNLOADS, PERM_NOTIFICATIONS, PERM_RUNTIME, PERM_SCRIPTING,
    PERM_STORAGE, PERM_TABS, PERM_WEB_NAVIGATION,
};
pub use signing::{is_version_greater, ExtensionTrustManager, SigningError};
pub use threat_model::{ExtensionCallerContext, ExtensionSecurityGate, PrivilegeViolation};

use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtensionError {
    ManifestError(ManifestError),
    SigningError(SigningError),
    PermissionError(String),
    DnrError(DnrError),
    NotFound(String),
}

impl fmt::Display for ExtensionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ManifestError(e) => write!(f, "Extension Manifest Error: {}", e),
            Self::SigningError(e) => write!(f, "Extension Signing Error: {}", e),
            Self::PermissionError(e) => write!(f, "Extension Permission Error: {}", e),
            Self::DnrError(e) => write!(f, "Extension DNR Error: {}", e),
            Self::NotFound(id) => write!(f, "Extension '{}' not found", id),
        }
    }
}

impl std::error::Error for ExtensionError {}

/// Installed extension instance.
#[derive(Debug, Clone)]
pub struct InstalledExtension {
    pub id: String,
    pub manifest: ExtensionManifestV3,
    pub permissions: ExtensionPermissions,
    pub csp: ExtensionCsp,
}

/// The centralized Manifest V3 Extensions Platform and Runtime Engine.
#[derive(Debug, Clone, Default)]
pub struct ExtensionEngine {
    pub trust_manager: ExtensionTrustManager,
    pub dnr_engine: DnrEngine,
    pub isolated_worlds: IsolatedWorldManager,
    extensions: HashMap<String, InstalledExtension>,
}

impl ExtensionEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn installed_count(&self) -> usize {
        self.extensions.len()
    }

    pub fn get_extension(&self, id: &str) -> Option<&InstalledExtension> {
        self.extensions.get(id)
    }

    /// Installs and authorizes an extension package bundle.
    pub fn install_extension(
        &mut self,
        public_key_bytes: &[u8],
        package_payload: &[u8],
        signature_bytes: &[u8],
        manifest_json: &str,
    ) -> Result<String, ExtensionError> {
        // 1. Parse and validate manifest schema
        let manifest = ExtensionManifestV3::parse_and_validate(manifest_json)
            .map_err(ExtensionError::ManifestError)?;

        // 2. Cryptographic signature and revocation validation
        let extension_id = self
            .trust_manager
            .verify_and_authorize_package(
                public_key_bytes,
                package_payload,
                signature_bytes,
                &manifest.version,
            )
            .map_err(ExtensionError::SigningError)?;

        // 3. Initialize permissions
        let perms = ExtensionPermissions::new(
            &manifest.permissions,
            &manifest.optional_permissions,
            &manifest.host_permissions,
        )
        .map_err(ExtensionError::PermissionError)?;

        // 4. Initialize CSP
        let csp = ExtensionCsp::new(&extension_id);

        // 5. Initialize isolated world
        self.isolated_worlds.get_or_create_extension_scope(&extension_id);

        // 6. Record installed version
        self.trust_manager
            .register_installed_version(&extension_id, &manifest.version);

        let inst = InstalledExtension {
            id: extension_id.clone(),
            manifest,
            permissions: perms,
            csp,
        };

        self.extensions.insert(extension_id.clone(), inst);

        Ok(extension_id)
    }

    /// Evaluates network requests against DNR rules.
    pub fn evaluate_network_request(
        &self,
        url: &str,
        resource_type: ResourceType,
        initiator_domain: Option<&str>,
    ) -> DnrDecision {
        self.dnr_engine.evaluate(url, resource_type, initiator_domain)
    }

    /// Authorizes an API call from an extension.
    pub fn authorize_api_call(
        &self,
        extension_id: &str,
        caller: ExtensionCallerContext,
        api_method: &'static str,
        target_url: Option<&str>,
    ) -> Result<(), PrivilegeViolation> {
        let ext = self
            .extensions
            .get(extension_id)
            .ok_or(PrivilegeViolation::MissingPermission {
                required: "valid_extension_instance",
                api_method,
            })?;

        ExtensionSecurityGate::authorize_api_call(&ext.permissions, caller, api_method, target_url)
    }
}
