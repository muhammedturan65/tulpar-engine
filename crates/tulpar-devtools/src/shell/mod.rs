//! Browser UI Shell, Tab, Window, Omnibox, and Input Subsystem.

pub mod accessibility;
pub mod forms;
pub mod input_router;
pub mod omnibox;
pub mod platform_window;
pub mod tab;
pub mod ui_shell;
pub mod window;

pub use accessibility::{
    AccessibilitySupportMatrix, AxNode, AxRole, AxState, AxTree, LinuxAtSpiBridge,
    MacOsAccessibilityBridge, PlatformAccessibilityBridge, WindowsUiaBridge,
};
pub use forms::{ButtonType, FormControl, FormControlType, FormManager, ImeState, TextInputType};
pub use input_router::{InputEvent, InputRouter};
pub use omnibox::{Omnibox, OmniboxAction};
pub use platform_window::{HeadlessPlatformWindow, PlatformWindow};
pub use tab::{NavigationEntry, Tab, TabId, TabNavigationHistory, TabStrip};
pub use ui_shell::UiShell;
pub use window::{BrowserWindow, WindowId, WindowManager, WindowState};
