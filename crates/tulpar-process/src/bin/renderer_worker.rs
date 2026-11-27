//! Standalone Tulpar Engine Renderer Worker OS Process (V2.1 Gate 3).
//!
//! Executed as an isolated OS child process under Windows Job Object / OS Sandbox.
//! Receives IPC envelopes via stdin, processes commands, and emits responses via stdout.

use std::io::{BufRead, BufReader, Write};
use tulpar_process::protocol::{ProcessIpcEnvelope, ProcessIpcPayload};

fn main() {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut reader = BufReader::new(stdin.lock());

    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => break, // EOF: Coordinator closed pipe
            Ok(_) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }

                if let Ok(env) = serde_json::from_str::<ProcessIpcEnvelope>(trimmed) {
                    match env.payload {
                        ProcessIpcPayload::Handshake { .. } => {
                            let resp = ProcessIpcEnvelope::new(
                                env.message_id + 1,
                                std::process::id(),
                                env.sender_pid,
                                ProcessIpcPayload::HandshakeAck {
                                    success: true,
                                    session_id: "session_gate3_real_os".to_string(),
                                },
                            );
                            let _ = writeln!(stdout, "{}", serde_json::to_string(&resp).unwrap());
                            let _ = stdout.flush();
                        }
                        ProcessIpcPayload::Heartbeat { timestamp } => {
                            let resp = ProcessIpcEnvelope::new(
                                env.message_id + 1,
                                std::process::id(),
                                env.sender_pid,
                                ProcessIpcPayload::HeartbeatAck { timestamp },
                            );
                            let _ = writeln!(stdout, "{}", serde_json::to_string(&resp).unwrap());
                            let _ = stdout.flush();
                        }
                        ProcessIpcPayload::RenderFrame { frame_id, .. } => {
                            let resp = ProcessIpcEnvelope::new(
                                env.message_id + 1,
                                std::process::id(),
                                env.sender_pid,
                                ProcessIpcPayload::FrameReady { frame_id },
                            );
                            let _ = writeln!(stdout, "{}", serde_json::to_string(&resp).unwrap());
                            let _ = stdout.flush();
                        }
                        ProcessIpcPayload::ProcessPanic { .. } => {
                            // Deliberate exit with code 42 to verify crash supervisor
                            std::process::exit(42);
                        }
                        ProcessIpcPayload::GracefulShutdown => {
                            std::process::exit(0);
                        }
                        _ => {}
                    }
                }
            }
            Err(_) => break,
        }
    }

    std::process::exit(0);
}
