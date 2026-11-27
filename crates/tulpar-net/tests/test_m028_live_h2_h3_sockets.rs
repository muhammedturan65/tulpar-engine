//! Live Socket Verification for HTTP/2 (TCP) and HTTP/3 (QUIC/UDP) for Milestone M028.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

use tulpar_net::{
    flags, FrameType, H2Frame, H2SocketSession, H2_CLIENT_PREFACE,
    QuicDatagram, QuicUdpEndpoint,
};

#[test]
fn test_m028_live_http2_tcp_socket_roundtrip() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("Failed to bind live TCP listener");
    let addr = listener.local_addr().unwrap();

    let server_handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("Accept failed");
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();

        // 1. Read preface
        let mut preface_buf = vec![0u8; H2_CLIENT_PREFACE.len()];
        stream.read_exact(&mut preface_buf).expect("Read preface failed");
        assert_eq!(&preface_buf[..], H2_CLIENT_PREFACE);

        // 2. Read client SETTINGS frame
        let mut frame_hdr = [0u8; 9];
        stream.read_exact(&mut frame_hdr).expect("Read frame header failed");
        let (client_settings, _) = H2Frame::parse(&frame_hdr).expect("Parse client settings failed");
        assert_eq!(client_settings.frame_type, FrameType::Settings);

        // 3. Send server SETTINGS frame
        let server_settings = H2Frame::settings(&[]);
        stream.write_all(&server_settings.serialize()).expect("Write server settings failed");

        // 4. Send SETTINGS ACK
        let ack = H2Frame::settings_ack();
        stream.write_all(&ack.serialize()).expect("Write settings ack failed");

        // 5. Send HEADERS + DATA frame (response)
        let headers_payload = b"\x88"; // Indexed header representation
        let resp_headers = H2Frame::headers(1, headers_payload.to_vec(), flags::END_HEADERS, None);
        stream.write_all(&resp_headers.serialize()).expect("Write headers failed");

        let resp_data = H2Frame::data(1, b"Hello HTTP/2 Live Socket!".to_vec(), flags::END_STREAM);
        stream.write_all(&resp_data.serialize()).expect("Write data failed");
        stream.flush().unwrap();

        // Keep reading until EOF or client close
        let mut sink = [0u8; 1024];
        while let Ok(n) = stream.read(&mut sink) {
            if n == 0 {
                break;
            }
        }
    });

    // Client connects using H2SocketSession
    let mut session = H2SocketSession::connect(addr, Duration::from_secs(5))
        .expect("Client failed to connect and send preface");

    // Expect server settings
    let frame1 = session.read_next_frame().expect("Read server settings frame failed");
    assert_eq!(frame1.frame_type, FrameType::Settings);

    // Expect settings ack
    let frame2 = session.read_next_frame().expect("Read ack frame failed");
    assert_eq!(frame2.frame_type, FrameType::Settings);
    assert_ne!(frame2.flags & flags::ACK, 0);

    // Expect response headers
    let frame3 = session.read_next_frame().expect("Read headers failed");
    assert_eq!(frame3.frame_type, FrameType::Headers);
    assert_eq!(frame3.stream_id, 1);

    // Expect response data
    let frame4 = session.read_next_frame().expect("Read data failed");
    assert_eq!(frame4.frame_type, FrameType::Data);
    assert_eq!(frame4.stream_id, 1);
    assert_eq!(&frame4.payload[..], b"Hello HTTP/2 Live Socket!");

    session.close(0).expect("Graceful close failed");
    server_handle.join().expect("Server thread panicked");
}

#[test]
fn test_m028_live_http3_udp_socket_roundtrip() {
    let server_endpoint = QuicUdpEndpoint::bind("127.0.0.1:0").expect("Failed to bind UDP server");
    let server_addr = server_endpoint.local_addr;

    let client_endpoint = QuicUdpEndpoint::bind("127.0.0.1:0").expect("Failed to bind UDP client");

    // Client sends QUIC datagram containing HTTP/3 SETTINGS frame payload
    let h3_settings_payload = vec![0x04, 0x04, 0x06, 0x80, 0x01, 0x00, 0x00];
    let client_datagram = QuicDatagram::new(0x1122334455667788, 1, h3_settings_payload.clone());
    client_endpoint
        .send_to(&client_datagram, server_addr)
        .expect("Client failed to send QUIC datagram");

    // Server receives QUIC datagram
    let (received_datagram, client_addr) = server_endpoint
        .recv_from()
        .expect("Server failed to receive QUIC datagram");

    assert_eq!(received_datagram.connection_id, 0x1122334455667788);
    assert_eq!(received_datagram.packet_number, 1);
    assert_eq!(received_datagram.payload, h3_settings_payload);

    // Server replies with H3 DATA payload
    let h3_response_payload = b"HTTP/3 Live QUIC UDP Response!".to_vec();
    let server_reply = QuicDatagram::new(0x1122334455667788, 2, h3_response_payload.clone());
    server_endpoint
        .send_to(&server_reply, client_addr)
        .expect("Server failed to send reply");

    // Client receives response
    let (client_recv, _) = client_endpoint
        .recv_from()
        .expect("Client failed to receive reply");
    assert_eq!(client_recv.connection_id, 0x1122334455667788);
    assert_eq!(client_recv.packet_number, 2);
    assert_eq!(client_recv.payload, h3_response_payload);
}
