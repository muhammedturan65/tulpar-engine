//! Tulpar Engine DevTools, Chrome DevTools Protocol (CDP) & UI Shell (M011).
//!
//! Subsystems:
//! - `shell`: WindowManager, TabStrip, Omnibox, and InputRouter.
//! - `cdp`: JSON-RPC transport, session management, and domain dispatchers
//!   (Browser, Target, Page, Runtime, DOM, CSS, Network, Log, Input).

pub mod cdp;
pub mod shell;

pub use cdp::{
    CdpDispatcher, CdpError, CdpEvent, CdpRequest, CdpResponse, CdpSession, CdpSessionManager,
    CDP_PRODUCT_NAME, CDP_PROTOCOL_VERSION,
};
pub use shell::{
    AccessibilitySupportMatrix, AxNode, AxRole, AxState, AxTree, BrowserWindow, ButtonType,
    FormControl, FormControlType, FormManager, HeadlessPlatformWindow, ImeState, InputEvent,
    InputRouter, LinuxAtSpiBridge, MacOsAccessibilityBridge, NavigationEntry, Omnibox,
    OmniboxAction, PlatformAccessibilityBridge, PlatformWindow, Tab, TabId, TabNavigationHistory,
    TabStrip, TextInputType, UiShell, WindowId, WindowManager, WindowState, WindowsUiaBridge,
};
