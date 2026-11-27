//! HTTP/3 (QUIC) Engine and Protocol Negotiation (RFC 9114).

pub mod h3;
pub mod socket;

pub use h3::{AltSvcEntry, Http3Engine, QuicConnectionState};
pub use socket::{QuicDatagram, QuicUdpEndpoint};
