//! Chrome DevTools Protocol (CDP) Subsystem.

pub mod dispatcher;
pub mod live_transport;
pub mod session;
pub mod tracing;
pub mod transport;

pub use dispatcher::CdpDispatcher;
pub use live_transport::{CdpWebSocketConnection, LiveDevToolsServer, WebSocketConnectionState};
pub use session::{CdpSession, CdpSessionManager};
pub use tracing::{ChromeTraceEvent, PerformanceTracer};
pub use transport::{
    CdpError, CdpEvent, CdpRequest, CdpResponse, CDP_PRODUCT_NAME, CDP_PROTOCOL_VERSION,
};
