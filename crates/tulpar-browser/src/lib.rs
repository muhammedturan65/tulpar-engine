//! Tulpar Browser Desktop Shell, Extension Platform, and Runtime Orchestration.

pub mod benchmark;
pub mod extensions;
pub mod gui;

pub use gui::{run_desktop_browser, BrowserGuiState};

pub use extensions::{
    ActionConfig, BackgroundConfig, CompatibilityStatus, ContentScriptConfig,
    DeclarativeNetRequestConfig, DnrDecision, DnrEngine, DnrError, DnrRule, DnrRulesetConfig,
    ExecutionWorldId, ExtensionApiEntry, ExtensionCallerContext, ExtensionCompatibilityMatrix,
    ExtensionCsp, ExtensionCspViolation, ExtensionEngine, ExtensionError, ExtensionManifestV3,
    ExtensionPermissions, ExtensionSecurityGate, ExtensionTrustManager, HeaderModification,
    HeaderOperation, HostMatchPattern, InstalledExtension, IsolatedWorldManager, ManifestError,
    PrivilegeViolation, ResourceType, RuleAction, RuleCondition, RunAt, ScriptExecutionScope,
    SigningError,
};
