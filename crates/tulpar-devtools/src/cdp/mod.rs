//! Chrome DevTools Protocol (CDP) Subsystem.

pub mod dispatcher;
pub mod session;
pub mod transport;

pub use dispatcher::CdpDispatcher;
pub use session::{CdpSession, CdpSessionManager};
pub use transport::{
    CdpError, CdpEvent, CdpRequest, CdpResponse, CDP_PRODUCT_NAME, CDP_PROTOCOL_VERSION,
};
