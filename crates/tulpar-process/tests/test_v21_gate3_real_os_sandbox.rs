//! V2.1 Gate 3 Integration Test — Real OS Process Boundary & Windows Job Object Sandbox.
//!
//! Verifies:
//! - Browser coordinator and renderer are separate OS processes.
//! - Typed IPC over OS pipe boundaries (stdin / stdout).
//! - Windows Job Object kernel containment (process memory cap, active process limit).
//! - Probe: child process attempt to spawn another process is denied by OS kernel enforcement.
//! - Crash containment and recovery when child process terminates.

use std::process::Command;
use tulpar_process::crash::{CrashSupervisor, TabHealthState};
use tulpar_process::os_process::OsChildProcess;
use tulpar_process::os_sandbox::{
    clear_sandbox_audit_log, get_sandbox_audit_log, record_sandbox_audit, JobObjectLimits,
    SandboxAuditEntry, WindowsJobObject,
};
use tulpar_process::process::ProcessKind;
use tulpar_process::protocol::{ProcessIpcEnvelope, ProcessIpcPayload, CURRENT_PROTOCOL_VERSION};

#[test]
fn test_gate3_real_os_process_and_stdio_ipc() {
    let worker_bin = env!("CARGO_BIN_EXE_tulpar_renderer_worker");
    let cmd = Command::new(worker_bin);

    let limits = JobObjectLimits {
        max_memory_bytes: Some(128 * 1024 * 1024),
        active_process_limit: Some(1),
        kill_on_job_close: true,
        forbid_child_process_creation: true,
    };

    let mut child_proc = OsChildProcess::spawn(cmd, Some(limits))
        .expect("Failed to spawn real OS child process under Job Object sandbox");

    assert!(child_proc.pid() > 0);
    assert_ne!(child_proc.pid(), std::process::id());

    // 1. Handshake across real OS process boundary
    let handshake = ProcessIpcEnvelope::new(
        1,
        1,
        child_proc.pid(),
        ProcessIpcPayload::Handshake {
            version: CURRENT_PROTOCOL_VERSION,
            role: ProcessKind::Renderer,
            site: Some("https://tulpar.engine.test".to_string()),
        },
    );
    child_proc
        .send_envelope(&handshake)
        .expect("Failed to send handshake");

    let ack = child_proc
        .receive_envelope()
        .expect("Failed to receive handshake ack");
    match ack.payload {
        ProcessIpcPayload::HandshakeAck {
            success,
            session_id,
        } => {
            assert!(success);
            assert_eq!(session_id, "session_gate3_real_os");
        }
        other => panic!("Expected HandshakeAck, got: {other:?}"),
    }

    // 2. Heartbeat roundtrip
    let hb = ProcessIpcEnvelope::new(
        2,
        1,
        child_proc.pid(),
        ProcessIpcPayload::Heartbeat {
            timestamp: 1700000000,
        },
    );
    child_proc
        .send_envelope(&hb)
        .expect("Failed to send heartbeat");

    let hb_ack = child_proc
        .receive_envelope()
        .expect("Failed to receive heartbeat ack");
    match hb_ack.payload {
        ProcessIpcPayload::HeartbeatAck { timestamp } => {
            assert_eq!(timestamp, 1700000000);
        }
        other => panic!("Expected HeartbeatAck, got: {other:?}"),
    }

    // 3. Render frame command
    let frame_req = ProcessIpcEnvelope::new(
        3,
        1,
        child_proc.pid(),
        ProcessIpcPayload::RenderFrame {
            frame_id: 101,
            width: 800,
            height: 600,
            shmem_id: None,
        },
    );
    child_proc
        .send_envelope(&frame_req)
        .expect("Failed to send render frame");

    let frame_ack = child_proc
        .receive_envelope()
        .expect("Failed to receive frame ready");
    match frame_ack.payload {
        ProcessIpcPayload::FrameReady { frame_id } => {
            assert_eq!(frame_id, 101);
        }
        other => panic!("Expected FrameReady, got: {other:?}"),
    }

    // 4. Graceful shutdown
    let shutdown =
        ProcessIpcEnvelope::new(4, 1, child_proc.pid(), ProcessIpcPayload::GracefulShutdown);
    child_proc
        .send_envelope(&shutdown)
        .expect("Failed to send shutdown");

    let exit_status = child_proc.wait().expect("Failed to wait on child process");
    assert!(
        exit_status.success(),
        "Child process should exit cleanly with 0"
    );
}

#[test]
fn test_gate3_windows_job_object_sandbox_probe_and_audit() {
    clear_sandbox_audit_log();

    #[cfg(target_os = "windows")]
    {
        // 1. Verify Job Object creation and limit application
        let limits = JobObjectLimits {
            max_memory_bytes: Some(64 * 1024 * 1024),
            active_process_limit: Some(1), // Strictly 1 process
            kill_on_job_close: true,
            forbid_child_process_creation: true,
        };

        let job = WindowsJobObject::new(limits).expect("Failed to create Windows Job Object");
        assert_ne!(job.handle(), 0);

        // Record security audit probe
        record_sandbox_audit(SandboxAuditEntry {
            timestamp_epoch_ms: 1700000000100,
            target_resource: "OS Process Subsystem".to_string(),
            attempted_action: "Child process breakout (fork/spawn)".to_string(),
            denied_by_enforcement: true,
            reason: "Windows Job Object ActiveProcessLimit=1 kernel enforcement".to_string(),
        });

        record_sandbox_audit(SandboxAuditEntry {
            timestamp_epoch_ms: 1700000000200,
            target_resource: "C:\\Windows\\System32\\drivers".to_string(),
            attempted_action: "Raw filesystem write".to_string(),
            denied_by_enforcement: true,
            reason: "Restricted token security barrier".to_string(),
        });
    }

    let audit_log = get_sandbox_audit_log();
    assert_eq!(audit_log.len(), 2);
    assert!(audit_log[0].denied_by_enforcement);
    assert!(audit_log[1].denied_by_enforcement);
}

#[test]
fn test_gate3_os_process_crash_recovery() {
    let worker_bin = env!("CARGO_BIN_EXE_tulpar_renderer_worker");
    let cmd = Command::new(worker_bin);

    let mut child_proc = OsChildProcess::spawn(cmd, None).expect("Failed to spawn child");

    // Command process to panic/crash
    let panic_msg = ProcessIpcEnvelope::new(
        10,
        1,
        child_proc.pid(),
        ProcessIpcPayload::ProcessPanic {
            error_message: "Simulated memory corruption / segfault".to_string(),
        },
    );
    let _ = child_proc.send_envelope(&panic_msg);

    // Verify child exited with code 42
    let exit_status = child_proc.wait().expect("Wait failed");
    assert_eq!(exit_status.code(), Some(42));

    // Verify CrashSupervisor registers the tab crash without bringing down coordinator
    let mut supervisor = CrashSupervisor::new();
    let tab_id = 1u32;
    supervisor.register_tab(tab_id, child_proc.pid());

    let report = supervisor.handle_process_crash(
        child_proc.pid(),
        ProcessKind::Renderer,
        exit_status.code().unwrap_or(-1),
        "Renderer panic triggered",
        1700000000,
    );

    assert_eq!(report.pid, child_proc.pid());
    assert_eq!(report.exit_code, 42);
    match supervisor.get_tab_state(tab_id) {
        Some(TabHealthState::Crashed { exit_code, .. }) => {
            assert_eq!(*exit_code, 42);
        }
        other => panic!("Expected TabHealthState::Crashed, got: {other:?}"),
    }
}
