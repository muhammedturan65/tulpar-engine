//! Comprehensive Milestone M018 Real OS Sandbox, Site Isolation & OOPIF Integration Tests.

use tulpar_process::{
    parse_and_validate_envelope, ChildFrameParams, FrameState, FrameTree, PostMessageError,
    ProcessExecutionMode, ProcessIpcEnvelope, ProcessIpcPayload, ProtocolError, SiteIsolationPool,
};
use tulpar_security::{
    CoepPolicy, CoopPolicy, CorbEngine, CrossOriginSecurityContext, LinuxMitigationPolicy,
    MacOsMitigationPolicy, PlatformKind, PlatformSandboxReport, ProcessSandboxPolicy,
    ProcessSandboxedRole, SandboxTier, ThreeOsSandboxMatrix, WindowsMitigationPolicy,
};

#[test]
fn test_m018_three_os_sandbox_matrix_and_honest_reporting() {
    let matrix = ThreeOsSandboxMatrix::current();
    let current_platform = PlatformKind::current();

    // Verify truthfulness: only the current OS should be verified natively
    match current_platform {
        PlatformKind::Windows => {
            assert!(matrix.windows.1); // Native verified
            assert!(!matrix.linux.1); // CI Ready / Non-host
            assert!(!matrix.macos.1); // CI Ready / Non-host
            assert!(matrix.windows.0.contains("Native Verified"));
        }
        PlatformKind::Linux => {
            assert!(matrix.linux.1);
            assert!(!matrix.windows.1);
            assert!(!matrix.macos.1);
        }
        PlatformKind::MacOS => {
            assert!(matrix.macos.1);
            assert!(!matrix.windows.1);
            assert!(!matrix.linux.1);
        }
        _ => {}
    }

    // Verify unconfined sandbox probe honesty
    let unconfined_report = PlatformSandboxReport::probe(SandboxTier::Unconfined);
    assert!(unconfined_report.is_honest());
    assert!(!unconfined_report.is_sandboxed);

    let sandboxed_report = PlatformSandboxReport::probe(SandboxTier::OsKernelRestricted);
    assert!(sandboxed_report.is_honest());
    assert!(sandboxed_report.is_sandboxed);
}

#[test]
fn test_m018_os_mitigation_policies_specifications() {
    let win = WindowsMitigationPolicy::default();
    assert!(win.job_object_active);
    assert!(win.kill_on_job_close);
    assert_eq!(win.low_integrity_sid, "S-1-16-4096");
    assert!(win
        .dropped_privileges
        .contains(&"SeDebugPrivilege".to_string()));

    let linux = LinuxMitigationPolicy::default();
    assert!(linux.landlock_filesystem_restriction);
    assert!(linux.namespaces.contains(&"user".to_string()));
    assert!(linux
        .seccomp_blocked_syscalls
        .contains(&"ptrace".to_string()));
    assert!(linux
        .seccomp_blocked_syscalls
        .contains(&"socket".to_string()));

    let macos = MacOsMitigationPolicy::default();
    assert!(macos.hardened_runtime);
    assert!(macos.seatbelt_profile.contains("deny default"));
}

#[test]
fn test_m018_browser_process_policy_authority_and_renderer_restrictions() {
    let renderer_policy = ProcessSandboxPolicy::for_role(ProcessSandboxedRole::Renderer);
    assert!(!renderer_policy.allow_raw_sockets);
    assert!(!renderer_policy.allow_unmediated_file_read);
    assert!(!renderer_policy.allow_unmediated_file_write);
    assert!(!renderer_policy.allow_device_access);
    assert!(!renderer_policy.allow_child_process_spawn);
    assert_eq!(renderer_policy.memory_limit_bytes, Some(1024 * 1024 * 1024));

    let browser_policy = ProcessSandboxPolicy::for_role(ProcessSandboxedRole::Browser);
    assert!(browser_policy.allow_raw_sockets);
    assert!(browser_policy.allow_unmediated_file_read);
    assert!(browser_policy.allow_unmediated_file_write);
}

#[test]
fn test_m018_cross_origin_iframe_process_separation_oopif() {
    let mut pool = SiteIsolationPool::new(16);
    let mut frame_tree = FrameTree::new(
        "https://bank.com",
        "https://bank.com/dashboard",
        (0.0, 0.0, 1024.0, 768.0),
        &mut pool,
        1000,
        ProcessExecutionMode::MultiProcess,
    );

    let root_node = frame_tree.nodes.get(&frame_tree.root_frame_id).unwrap();
    let root_pid = root_node.current_host.process_id;

    // Add cross-origin iframe (e.g. ad or payment widget from https://ad-network.net)
    let (_iframe_id, iframe_pid) = frame_tree
        .add_child_frame(
            ChildFrameParams::new(
                frame_tree.root_frame_id,
                "https://ad-network.net",
                "https://ad-network.net/widget.html",
                (50.0, 100.0, 300.0, 250.0),
            ),
            &mut pool,
            1001,
            ProcessExecutionMode::MultiProcess,
        )
        .expect("Child frame should be added");

    // Assert that the OOPIF receives a strictly DIFFERENT process ID from the root page
    assert_ne!(root_pid, iframe_pid);
    assert_eq!(frame_tree.len(), 2);

    // Add a second same-site iframe (https://bank.com/offers.html)
    let (_same_site_id, same_site_pid) = frame_tree
        .add_child_frame(
            ChildFrameParams::new(
                frame_tree.root_frame_id,
                "https://bank.com",
                "https://bank.com/offers.html",
                (400.0, 100.0, 200.0, 200.0),
            ),
            &mut pool,
            1002,
            ProcessExecutionMode::MultiProcess,
        )
        .expect("Second child frame should be added");

    // Same-site iframe should REUSE the root renderer process
    assert_eq!(root_pid, same_site_pid);
    assert_ne!(iframe_pid, same_site_pid);
    assert_eq!(frame_tree.len(), 3);
}

#[test]
fn test_m018_navigation_process_swap() {
    let mut pool = SiteIsolationPool::new(16);
    let mut frame_tree = FrameTree::new(
        "https://parent.com",
        "https://parent.com/index.html",
        (0.0, 0.0, 800.0, 600.0),
        &mut pool,
        1000,
        ProcessExecutionMode::MultiProcess,
    );

    // Add iframe originally hosting https://initial-site.org
    let (child_id, initial_pid) = frame_tree
        .add_child_frame(
            ChildFrameParams::new(
                frame_tree.root_frame_id,
                "https://initial-site.org",
                "https://initial-site.org/page1",
                (10.0, 10.0, 200.0, 200.0),
            ),
            &mut pool,
            1001,
            ProcessExecutionMode::MultiProcess,
        )
        .unwrap();

    // 1. Same-site navigation: page1 -> page2 on https://initial-site.org
    let same_site_res = frame_tree
        .navigate_frame(
            child_id,
            "https://initial-site.org",
            "https://initial-site.org/page2",
            &mut pool,
            1002,
            ProcessExecutionMode::MultiProcess,
        )
        .unwrap();
    assert!(!same_site_res.swapped);
    assert_eq!(same_site_res.old_process_id, initial_pid);
    assert_eq!(same_site_res.new_process_id, initial_pid);

    // 2. Cross-site navigation: https://initial-site.org -> https://different-destination.com
    let cross_site_res = frame_tree
        .navigate_frame(
            child_id,
            "https://different-destination.com",
            "https://different-destination.com/landing",
            &mut pool,
            1003,
            ProcessExecutionMode::MultiProcess,
        )
        .unwrap();
    assert!(cross_site_res.swapped);
    assert_ne!(cross_site_res.old_process_id, cross_site_res.new_process_id);
    assert_eq!(cross_site_res.old_process_id, initial_pid);

    let current_node = frame_tree.nodes.get(&child_id).unwrap();
    assert_eq!(
        current_node.current_host.process_id,
        cross_site_res.new_process_id
    );
    assert_eq!(
        current_node.current_host.schemeful_site,
        "https://different-destination.com"
    );
}

#[test]
fn test_m018_spatial_input_event_routing() {
    let mut pool = SiteIsolationPool::new(16);
    let mut frame_tree = FrameTree::new(
        "https://main.org",
        "https://main.org/",
        (0.0, 0.0, 1000.0, 1000.0),
        &mut pool,
        1000,
        ProcessExecutionMode::MultiProcess,
    );

    let (iframe_id, iframe_pid) = frame_tree
        .add_child_frame(
            ChildFrameParams::new(
                frame_tree.root_frame_id,
                "https://widget.com",
                "https://widget.com/embed",
                (100.0, 100.0, 300.0, 200.0), // X: 100..400, Y: 100..300
            ),
            &mut pool,
            1001,
            ProcessExecutionMode::MultiProcess,
        )
        .unwrap();

    // Click outside iframe (at 50, 50) -> routes to root frame
    let (target_id, target_pid) = frame_tree.route_input_event(50.0, 50.0).unwrap();
    assert_eq!(target_id, frame_tree.root_frame_id);
    assert_ne!(target_pid, iframe_pid);

    // Click inside iframe (at 150, 150) -> routes directly to the OOPIF renderer
    let (target_id, target_pid) = frame_tree.route_input_event(150.0, 150.0).unwrap();
    assert_eq!(target_id, iframe_id);
    assert_eq!(target_pid, iframe_pid);
}

#[test]
fn test_m018_oopif_crash_containment() {
    let mut pool = SiteIsolationPool::new(16);
    let mut frame_tree = FrameTree::new(
        "https://parent-app.com",
        "https://parent-app.com/home",
        (0.0, 0.0, 800.0, 600.0),
        &mut pool,
        1000,
        ProcessExecutionMode::MultiProcess,
    );

    let root_node = frame_tree.nodes.get(&frame_tree.root_frame_id).unwrap();
    let _root_pid = root_node.current_host.process_id;

    // Add 2 distinct OOPIF frames from different sites
    let (frame_a_id, pid_a) = frame_tree
        .add_child_frame(
            ChildFrameParams::new(
                frame_tree.root_frame_id,
                "https://unstable-plugin.com",
                "https://unstable-plugin.com/view",
                (10.0, 10.0, 200.0, 150.0),
            ),
            &mut pool,
            1001,
            ProcessExecutionMode::MultiProcess,
        )
        .unwrap();

    let (frame_b_id, _pid_b) = frame_tree
        .add_child_frame(
            ChildFrameParams::new(
                frame_tree.root_frame_id,
                "https://safe-chat.org",
                "https://safe-chat.org/chat",
                (250.0, 10.0, 200.0, 150.0),
            ),
            &mut pool,
            1002,
            ProcessExecutionMode::MultiProcess,
        )
        .unwrap();

    // Simulate unexpected crash of process A (e.g. out of memory or segfault)
    let crash_report = frame_tree.handle_process_crash(pid_a, &mut pool);

    // Verify Crash Containment:
    // Tab itself did NOT crash!
    assert!(!crash_report.tab_crashed);
    assert_eq!(crash_report.contained_iframe_count, 1);
    assert_eq!(crash_report.surviving_frame_count, 2); // Root frame + Frame B survive

    // Frame A is marked as Crashed (Sad Frame)
    assert_eq!(
        frame_tree
            .nodes
            .get(&frame_a_id)
            .unwrap()
            .current_host
            .state,
        FrameState::Crashed
    );

    // Root frame and Frame B remain Active
    assert_eq!(
        frame_tree
            .nodes
            .get(&frame_tree.root_frame_id)
            .unwrap()
            .current_host
            .state,
        FrameState::Active
    );
    assert_eq!(
        frame_tree
            .nodes
            .get(&frame_b_id)
            .unwrap()
            .current_host
            .state,
        FrameState::Active
    );
}

#[test]
fn test_m018_cross_frame_post_message_and_target_origin() {
    let mut pool = SiteIsolationPool::new(16);
    let mut frame_tree = FrameTree::new(
        "https://sender.com",
        "https://sender.com/",
        (0.0, 0.0, 500.0, 500.0),
        &mut pool,
        1000,
        ProcessExecutionMode::MultiProcess,
    );

    let (target_id, _) = frame_tree
        .add_child_frame(
            ChildFrameParams::new(
                frame_tree.root_frame_id,
                "https://receiver.com",
                "https://receiver.com/",
                (0.0, 0.0, 100.0, 100.0),
            ),
            &mut pool,
            1001,
            ProcessExecutionMode::MultiProcess,
        )
        .unwrap();

    let payload = b"Hello from sender".to_vec();

    // 1. Success with exact targetOrigin match
    let res = frame_tree.post_message(
        frame_tree.root_frame_id,
        target_id,
        "https://receiver.com",
        &payload,
    );
    assert!(res.is_ok());
    assert_eq!(res.unwrap(), payload);

    // 2. Success with wildcard targetOrigin "*"
    let res_wildcard = frame_tree.post_message(frame_tree.root_frame_id, target_id, "*", &payload);
    assert!(res_wildcard.is_ok());

    // 3. Rejection when targetOrigin does not match
    let res_mismatch = frame_tree.post_message(
        frame_tree.root_frame_id,
        target_id,
        "https://mismatch.com",
        &payload,
    );
    assert!(res_mismatch.is_err());
    assert!(matches!(
        res_mismatch.unwrap_err(),
        PostMessageError::TargetOriginMismatch { .. }
    ));
}

#[test]
fn test_m018_cross_origin_policies_coop_coep_corp_corb() {
    // 1. COOP & COEP
    let default_ctx = CrossOriginSecurityContext::default();
    assert!(!default_ctx.is_cross_origin_isolated());

    let isolated_ctx =
        CrossOriginSecurityContext::new(CoopPolicy::SameOrigin, CoepPolicy::RequireCorp);
    assert!(isolated_ctx.is_cross_origin_isolated());

    // Cross-origin navigation under COOP SameOrigin requires Browsing Context Group swap
    assert!(isolated_ctx.requires_browsing_context_group_swap(&default_ctx, false));
    // Same-origin navigation does NOT require swap
    assert!(!isolated_ctx.requires_browsing_context_group_swap(&isolated_ctx, true));

    // 2. CORB (Cross-Origin Read Blocking)
    // Sensitive JSON cross-origin without CORS -> BLOCKED
    assert!(CorbEngine::should_block_response(
        "https://site-a.com",
        "https://site-b.com",
        "application/json",
        false
    ));

    // Sensitive HTML cross-origin without CORS -> BLOCKED
    assert!(CorbEngine::should_block_response(
        "https://site-a.com",
        "https://site-b.com",
        "text/html",
        false
    ));

    // With CORS approval -> ALLOWED
    assert!(!CorbEngine::should_block_response(
        "https://site-a.com",
        "https://site-b.com",
        "application/json",
        true
    ));

    // Same-origin -> ALLOWED
    assert!(!CorbEngine::should_block_response(
        "https://site-a.com",
        "https://site-a.com",
        "text/html",
        false
    ));

    // Image/Media -> NOT sensitive document MIME type, NOT blocked by CORB
    assert!(!CorbEngine::should_block_response(
        "https://site-a.com",
        "https://site-b.com",
        "image/png",
        false
    ));
}

#[test]
fn test_m018_malformed_ipc_envelope_fuzzing() {
    // Hostile / corrupt bytes
    let garbage_data = vec![0xFF, 0x00, 0xAA, 0xBB, 0x12, 0x34];
    assert!(parse_and_validate_envelope(&garbage_data, 1024 * 1024).is_err());

    // Version mismatch simulation
    let invalid_version_json = serde_json::to_vec(&ProcessIpcEnvelope {
        message_id: 1,
        version: 9999, // unsupported version
        sender_pid: 2,
        target_pid: 1,
        payload: ProcessIpcPayload::Heartbeat { timestamp: 100 },
    })
    .unwrap();

    let err = parse_and_validate_envelope(&invalid_version_json, 1024 * 1024).unwrap_err();
    assert!(matches!(
        err,
        ProtocolError::ProtocolVersionMismatch {
            expected: _,
            actual: 9999
        }
    ));
}
