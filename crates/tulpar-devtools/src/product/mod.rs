//! User Product Features, Data Lifecycle, Shortcuts, Theme, and Sync Policy.
//! Conforms to Milestone M023 specification and ADR-0017.

pub mod data_lifecycle;
pub mod shortcuts_theme;
pub mod sync_policy;

pub use data_lifecycle::{
    BrowsingDataCategory, BrowsingDataCleaner, ClearDataOptions, DataExportImport, TimeRange,
};
pub use shortcuts_theme::{
    ActionCommand, KeyboardShortcutManager, LocalizationDictionary, ThemeMode, ThemeSettings,
};
pub use sync_policy::{SyncDecision, SyncPolicyManager, SyncState};
