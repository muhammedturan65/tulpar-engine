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
    BrowserWindow, HeadlessPlatformWindow, InputEvent, InputRouter, NavigationEntry, Omnibox,
    OmniboxAction, PlatformWindow, Tab, TabId, TabNavigationHistory, TabStrip, UiShell, WindowId,
    WindowManager, WindowState,
};
