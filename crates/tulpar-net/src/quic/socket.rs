//! Live UDP Socket Transport for HTTP/3 and QUIC (RFC 9000 / RFC 9114).

use std::net::{SocketAddr, UdpSocket};
use std::time::Duration;

/// Encapsulated QUIC Datagram over UDP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuicDatagram {
    pub connection_id: u64,
    pub packet_number: u64,
    pub payload: Vec<u8>,
}

impl QuicDatagram {
    pub const HEADER_LEN: usize = 16;

    pub fn new(connection_id: u64, packet_number: u64, payload: Vec<u8>) -> Self {
        Self {
            connection_id,
            packet_number,
            payload,
        }
    }

    /// Serializes the QUIC datagram to wire format.
    pub fn serialize(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(Self::HEADER_LEN + self.payload.len());
        buf.extend_from_slice(&self.connection_id.to_be_bytes());
        buf.extend_from_slice(&self.packet_number.to_be_bytes());
        buf.extend_from_slice(&self.payload);
        buf
    }

    /// Parses a QUIC datagram from incoming UDP bytes.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < Self::HEADER_LEN {
            return None;
        }
        let connection_id = u64::from_be_bytes(bytes[0..8].try_into().ok()?);
        let packet_number = u64::from_be_bytes(bytes[8..16].try_into().ok()?);
        let payload = bytes[Self::HEADER_LEN..].to_vec();

        Some(Self {
            connection_id,
            packet_number,
            payload,
        })
    }
}

/// Real UDP socket client and endpoint for HTTP/3 and QUIC data transfer.
pub struct QuicUdpEndpoint {
    pub socket: UdpSocket,
    pub local_addr: SocketAddr,
}

impl QuicUdpEndpoint {
    /// Binds a live UDP socket on the specified address.
    pub fn bind(addr: &str) -> Result<Self, std::io::Error> {
        let socket = UdpSocket::bind(addr)?;
        socket.set_read_timeout(Some(Duration::from_secs(3)))?;
        socket.set_write_timeout(Some(Duration::from_secs(3)))?;
        let local_addr = socket.local_addr()?;
        Ok(Self { socket, local_addr })
    }

    /// Sends a QUIC datagram to the target peer address over UDP.
    pub fn send_to(&self, datagram: &QuicDatagram, target: SocketAddr) -> Result<usize, std::io::Error> {
        let wire = datagram.serialize();
        self.socket.send_to(&wire, target)
    }

    /// Receives a QUIC datagram from the UDP socket.
    pub fn recv_from(&self) -> Result<(QuicDatagram, SocketAddr), std::io::Error> {
        let mut buf = [0u8; 65535];
        let (len, src) = self.socket.recv_from(&mut buf)?;
        let datagram = QuicDatagram::parse(&buf[..len])
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "Malformed QUIC datagram"))?;
        Ok((datagram, src))
    }
}
