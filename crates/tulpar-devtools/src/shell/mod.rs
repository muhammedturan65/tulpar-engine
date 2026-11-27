//! Browser UI Shell, Tab, Window, Omnibox, and Input Subsystem.

pub mod accessibility;
pub mod bookmarks;
pub mod downloads;
pub mod extensions;
pub mod forms;
pub mod history;
pub mod input_router;
pub mod omnibox;
pub mod passwords;
pub mod permissions;
pub mod platform_window;
pub mod profile;
pub mod session_recovery;
pub mod tab;
pub mod ui_shell;
pub mod update;
pub mod window;

pub use accessibility::{
    AccessibilitySupportMatrix, AxNode, AxRole, AxState, AxTree, LinuxAtSpiBridge,
    MacOsAccessibilityBridge, PlatformAccessibilityBridge, WindowsUiaBridge,
};
pub use bookmarks::{Bookmark, BookmarkFolder, BookmarksManager};
pub use downloads::{DownloadItem, DownloadManager, DownloadState, SafeDownloadPolicy};
pub use extensions::{
    ContentScriptEntry, Extension, ExtensionManager, ExtensionManifestV3, ExtensionState,
};
pub use forms::{ButtonType, FormControl, FormControlType, FormManager, ImeState, TextInputType};
pub use history::{HistoryEntry, HistoryManager};
pub use input_router::{InputEvent, InputRouter};
pub use omnibox::{Omnibox, OmniboxAction};
pub use passwords::{EncryptedCredential, PasswordManager};
pub use permissions::{CertificateDetails, PermissionState, PermissionType, PermissionsManager};
pub use platform_window::{HeadlessPlatformWindow, PlatformWindow};
pub use profile::{IncognitoSession, ProfileManager, UserProfile};
pub use session_recovery::{SessionRecoveryManager, SessionSnapshot, TabCheckpoint};
pub use tab::{NavigationEntry, Tab, TabId, TabNavigationHistory, TabStrip};
pub use ui_shell::UiShell;
pub use update::{PartitionSlot, UpdateManager, UpdateManifest};
pub use window::{BrowserWindow, WindowId, WindowManager, WindowState};
