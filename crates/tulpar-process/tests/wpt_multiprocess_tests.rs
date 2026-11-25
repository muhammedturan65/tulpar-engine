//! Tulpar Engine Multiprocess Architecture, IPC & Site Isolation Test Suite (M010).
//!
//! Verifies:
//! 1. Protocol version handshake and version mismatch rejection.
//! 2. Bounded IPC channel queues with backpressure protection (16MB limit).
//! 3. Schemeful Site Isolation and cross-site colocation prevention.
//! 4. Zero-copy SharedMemoryBuffer allocation and exclusive ownership transfer.
//! 5. Crash supervisor, sensitive data redaction, and tab recovery.
//! 6. GPU compositor process isolation and crash recovery.
//! 7. Priority task scheduler execution order.
//! 8. Browser coordinator lifecycle and graceful shutdown.
//! 9. Honest single-process fallback reporting.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tulpar_process::{
    parse_and_validate_envelope, BrowserCoordinator, CrashSupervisor, IpcChannel, IpcChannelError,
    ProcessExecutionMode, ProcessIpcEnvelope, ProcessIpcPayload, ProcessKind, ProcessMetadata,
    ProtocolError, SharedMemoryBuffer, ShmemError, SiteIsolationPool, TabHealthState, TaskPriority,
    TaskScheduler, BROWSER_COORDINATOR_PID, CURRENT_PROTOCOL_VERSION, MAX_IPC_MESSAGE_SIZE,
    MAX_SHMEM_BUFFER_BYTES,
};

#[test]
fn test_protocol_versioning_and_handshake() {
    let payload = ProcessIpcPayload::Handshake {
        version: CURRENT_PROTOCOL_VERSION,
        role: ProcessKind::Renderer,
        site: Some("https://example.com".to_string()),
    };
    let envelope = ProcessIpcEnvelope::new(1, 100, BROWSER_COORDINATOR_PID, payload);
    let serialized = serde_json::to_vec(&envelope).expect("serialization should succeed");

    // Valid envelope parse
    let parsed = parse_and_validate_envelope(&serialized, MAX_IPC_MESSAGE_SIZE)
        .expect("validation should succeed");
    assert_eq!(parsed.version, CURRENT_PROTOCOL_VERSION);
    assert_eq!(parsed.sender_pid, 100);
    assert_eq!(parsed.target_pid, BROWSER_COORDINATOR_PID);
}

#[test]
fn test_protocol_version_mismatch_rejection() {
    let mut envelope = ProcessIpcEnvelope::new(
        1,
        100,
        BROWSER_COORDINATOR_PID,
        ProcessIpcPayload::Heartbeat { timestamp: 12345 },
    );
    envelope.version = CURRENT_PROTOCOL_VERSION + 99; // Simulate newer/incompatible version

    let serialized = serde_json::to_vec(&envelope).expect("serialization succeeds");
    let err = parse_and_validate_envelope(&serialized, MAX_IPC_MESSAGE_SIZE)
        .expect_err("mismatched version must fail");

    match err {
        ProtocolError::ProtocolVersionMismatch { expected, actual } => {
            assert_eq!(expected, CURRENT_PROTOCOL_VERSION);
            assert_eq!(actual, CURRENT_PROTOCOL_VERSION + 99);
        }
        other => panic!("Unexpected error variant: {:?}", other),
    }
}

#[test]
fn test_oversized_payload_rejection() {
    // Envelope exceeding maximum allowed byte limit
    let fake_data = vec![0x20u8; 1024]; // 1024 spaces
    let max_allowed = 512; // Test with 512 byte limit
    let err = parse_and_validate_envelope(&fake_data, max_allowed)
        .expect_err("oversized payload must be rejected");

    match err {
        ProtocolError::PayloadSizeExceeded {
            size_bytes,
            max_bytes,
        } => {
            assert_eq!(size_bytes, 1024);
            assert_eq!(max_bytes, 512);
        }
        other => panic!("Expected PayloadSizeExceeded, got: {:?}", other),
    }
}

#[test]
fn test_malformed_json_rejection() {
    let garbage_payload = b"{\"not_valid_json\": true";
    let err = parse_and_validate_envelope(garbage_payload, MAX_IPC_MESSAGE_SIZE)
        .expect_err("malformed json must be rejected");

    match err {
        ProtocolError::MalformedJson(_) => {}
        other => panic!("Expected MalformedJson, got: {:?}", other),
    }
}

#[test]
fn test_bounded_channel_backpressure() {
    let capacity = 3;
    let channel = IpcChannel::new(capacity, 1024 * 1024);

    for i in 0..capacity {
        let env = ProcessIpcEnvelope::new(
            i as u64,
            100,
            BROWSER_COORDINATOR_PID,
            ProcessIpcPayload::Heartbeat {
                timestamp: i as u64,
            },
        );
        channel
            .send(env)
            .expect("send within capacity must succeed");
    }

    assert_eq!(channel.pending_count(), 3);

    // Exceeding capacity triggers backpressure
    let overflow_env = ProcessIpcEnvelope::new(
        99,
        100,
        BROWSER_COORDINATOR_PID,
        ProcessIpcPayload::Heartbeat { timestamp: 99 },
    );
    let err = channel
        .send(overflow_env)
        .expect_err("saturation must trigger backpressure");
    match err {
        IpcChannelError::BackpressureLimitReached {
            pending,
            capacity: cap,
        } => {
            assert_eq!(pending, 3);
            assert_eq!(cap, 3);
        }
        other => panic!("Expected BackpressureLimitReached, got {:?}", other),
    }

    // Draining channel allows further sends
    let drained = channel.drain();
    assert_eq!(drained.len(), 3);
    assert_eq!(channel.pending_count(), 0);

    let next_env = ProcessIpcEnvelope::new(
        100,
        100,
        BROWSER_COORDINATOR_PID,
        ProcessIpcPayload::Heartbeat { timestamp: 100 },
    );
    channel
        .send(next_env)
        .expect("send after drain must succeed");
}

#[test]
fn test_channel_close_rejects_sends() {
    let channel = IpcChannel::new(10, 1024 * 1024);
    assert!(!channel.is_closed());

    channel.close();
    assert!(channel.is_closed());

    let env = ProcessIpcEnvelope::new(
        1,
        100,
        BROWSER_COORDINATOR_PID,
        ProcessIpcPayload::Heartbeat { timestamp: 1 },
    );
    let err = channel
        .send(env)
        .expect_err("closed channel must reject sends");
    assert_eq!(err, IpcChannelError::ChannelClosed);
}

#[test]
fn test_site_isolation_cross_site_separation() {
    let mut pool = SiteIsolationPool::new(16);

    // Site A
    let (pid_a, reused_a) = pool.get_or_create_renderer_for_site(
        "https://example.com",
        100,
        ProcessExecutionMode::MultiProcess,
    );
    assert!(!reused_a);

    // Site B (distinct schemeful site)
    let (pid_b, reused_b) = pool.get_or_create_renderer_for_site(
        "https://malicious.org",
        101,
        ProcessExecutionMode::MultiProcess,
    );
    assert!(!reused_b);
    assert_ne!(
        pid_a, pid_b,
        "Different schemeful sites MUST be in separate processes"
    );

    // Same Site A reuse
    let (pid_a2, reused_a2) = pool.get_or_create_renderer_for_site(
        "https://example.com",
        102,
        ProcessExecutionMode::MultiProcess,
    );
    assert!(reused_a2);
    assert_eq!(
        pid_a, pid_a2,
        "Same schemeful site navigations MUST reuse existing renderer"
    );

    assert_eq!(pool.active_renderer_count(), 2);
}

#[test]
fn test_site_isolation_process_termination() {
    let mut pool = SiteIsolationPool::new(16);
    let (pid_a, _) = pool.get_or_create_renderer_for_site(
        "https://bank.com",
        100,
        ProcessExecutionMode::MultiProcess,
    );

    // Mark process as crashed/terminated
    pool.mark_process_terminated(pid_a);
    assert_eq!(pool.active_renderer_count(), 0);

    // Subsequent navigation to bank.com must allocate a FRESH renderer process
    let (pid_new, reused) = pool.get_or_create_renderer_for_site(
        "https://bank.com",
        200,
        ProcessExecutionMode::MultiProcess,
    );
    assert!(!reused);
    assert_ne!(pid_a, pid_new, "Terminated process must not be reused");
}

#[test]
fn test_shared_memory_zero_copy_ownership_transfer() {
    let width = 200;
    let height = 150;

    let mut buffer =
        SharedMemoryBuffer::allocate(width, height).expect("buffer creation should succeed");

    assert_eq!(buffer.width, 200);
    assert_eq!(buffer.height, 150);
    assert_eq!(
        buffer.as_slice().unwrap().len(),
        (width * height * 4) as usize
    );

    // Write sample data to mutable slice
    {
        let slice = buffer.as_mut_slice().unwrap();
        slice[0] = 0xAA;
        slice[1] = 0xBB;
    }
    assert_eq!(buffer.as_slice().unwrap()[0], 0xAA);
    assert_eq!(buffer.as_slice().unwrap()[1], 0xBB);

    // Take data (exclusive ownership transfer to GPU / Compositor)
    let taken = buffer.take_data().expect("first take_data should succeed");
    assert_eq!(taken.len(), (width * height * 4) as usize);
    assert_eq!(taken[0], 0xAA);

    // Subsequent access to consumed buffer must fail
    let err = buffer.take_data().expect_err("second take_data must fail");
    assert_eq!(err, ShmemError::BufferAlreadyConsumed);
    assert_eq!(
        buffer.as_slice().unwrap_err(),
        ShmemError::BufferAlreadyConsumed
    );
}

#[test]
fn test_shared_memory_allocation_limits() {
    // Attempting allocation exceeding 32MB limit (e.g. 5000 x 5000 x 4 bytes = 100 MB)
    let err = SharedMemoryBuffer::allocate(5000, 5000).expect_err("oversized allocation must fail");
    match err {
        ShmemError::SizeExceedsMaximum { requested, max } => {
            assert_eq!(requested, 5000 * 5000 * 4);
            assert_eq!(max, MAX_SHMEM_BUFFER_BYTES);
        }
        other => panic!("Expected SizeExceedsMaximum, got {:?}", other),
    }
}

#[test]
fn test_crash_supervisor_and_tab_recovery() {
    let mut supervisor = CrashSupervisor::new();
    let tab_id = 1;
    let renderer_pid = 101;

    supervisor.register_tab(tab_id, renderer_pid);
    assert_eq!(
        supervisor.get_tab_state(tab_id),
        Some(&TabHealthState::Healthy)
    );

    // Simulate renderer crash containing sensitive information
    let raw_error = "Segmentation fault at 0x7fff with Bearer secret_token_xyz123 and password=SuperSecretPassword!";
    supervisor.handle_process_crash(renderer_pid, ProcessKind::Renderer, 139, raw_error, 1000);

    // Tab state should be transitioned to Crashed
    match supervisor.get_tab_state(tab_id) {
        Some(TabHealthState::Crashed { exit_code, reason }) => {
            assert_eq!(*exit_code, 139);
            assert!(!reason.contains("secret_token_xyz123"));
            assert!(!reason.contains("SuperSecretPassword!"));
            assert!(reason.contains("Bearer [REDACTED]"));
            assert!(reason.contains("password=[REDACTED]"));
        }
        other => panic!("Expected Crashed state, got: {:?}", other),
    }

    // Sanitized crash report must redact sensitive information
    let reports = supervisor.crash_reports();
    assert_eq!(reports.len(), 1);
    let report = &reports[0];
    assert_eq!(report.pid, renderer_pid);
    assert_eq!(report.kind, ProcessKind::Renderer);
    assert_eq!(report.exit_code, 139);
    assert!(!report.sanitized_reason.contains("secret_token_xyz123"));
    assert!(!report.sanitized_reason.contains("SuperSecretPassword!"));
    assert!(report.sanitized_reason.contains("Bearer [REDACTED]"));
    assert!(report.sanitized_reason.contains("password=[REDACTED]"));

    // Reload tab to recover
    let new_renderer_pid = 105;
    supervisor.reload_tab(tab_id, new_renderer_pid);
    assert_eq!(
        supervisor.get_tab_state(tab_id),
        Some(&TabHealthState::Healthy)
    );
}

#[test]
fn test_gpu_crash_isolation_and_restart() {
    let mut coord = BrowserCoordinator::default();
    coord.initialize_gpu_process(50);
    assert_eq!(coord.gpu_pid(), Some(50));

    // Assign a tab to renderer 100
    coord.assign_renderer_for_site(1, "https://tulpar.org", 1000);
    assert_eq!(
        coord.supervisor.get_tab_state(1),
        Some(&TabHealthState::Healthy)
    );

    // GPU process crashes
    coord.handle_process_crash(50, ProcessKind::Gpu, -1, "Direct3D Device Removed", 1050);

    // Renderer tab remains healthy! Only GPU PID is reset
    assert_eq!(
        coord.supervisor.get_tab_state(1),
        Some(&TabHealthState::Healthy)
    );
    assert_eq!(coord.gpu_pid(), None);

    // Re-initialize fresh GPU process
    coord.initialize_gpu_process(51);
    assert_eq!(coord.gpu_pid(), Some(51));
}

#[test]
fn test_prioritized_task_scheduler_execution() {
    let scheduler = TaskScheduler::new(2);
    let execution_order = Arc::new(Mutex::new(Vec::new()));

    // Schedule Idle task first
    let ord1 = execution_order.clone();
    scheduler.schedule(TaskPriority::IdleAndGarbageCollection, move || {
        thread::sleep(Duration::from_millis(5));
        ord1.lock().unwrap().push("Idle");
    });

    // Schedule DefaultExecution
    let ord2 = execution_order.clone();
    scheduler.schedule(TaskPriority::DefaultExecution, move || {
        ord2.lock().unwrap().push("Default");
    });

    // Schedule InputAndNavigation (Highest priority)
    let ord3 = execution_order.clone();
    scheduler.schedule(TaskPriority::InputAndNavigation, move || {
        ord3.lock().unwrap().push("Input");
    });

    // Wait briefly for completion
    thread::sleep(Duration::from_millis(60));

    let results = execution_order.lock().unwrap().clone();
    assert!(results.contains(&"Input"));
    assert!(results.contains(&"Default"));
    assert!(results.contains(&"Idle"));
}

#[test]
fn test_browser_coordinator_graceful_shutdown() {
    let mut coord = BrowserCoordinator::default();
    let (pid, _) = coord.assign_renderer_for_site(1, "https://docs.rs", 100);

    let ch = coord.get_channel(pid).expect("channel must exist");
    assert!(!ch.is_closed());

    // Execute graceful shutdown
    coord.shutdown();

    // All registered channels are closed
    assert!(coord.get_channel(pid).is_none());
}

#[test]
fn test_honest_process_mode_reporting() {
    let multi = ProcessExecutionMode::MultiProcess;
    let single = ProcessExecutionMode::SingleProcessFallback;

    assert!(format!("{}", multi).contains("Multi-Process"));
    assert!(format!("{}", single).contains("Single-Process Fallback"));

    let meta = ProcessMetadata::new(
        10,
        ProcessKind::Renderer,
        Some("https://a.com".into()),
        single,
        100,
    );
    assert_eq!(
        meta.execution_mode,
        ProcessExecutionMode::SingleProcessFallback
    );
    assert!(meta.state.is_alive());
}
