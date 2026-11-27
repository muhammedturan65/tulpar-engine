//! Integration tests for Milestone M024:
//! Tier-1 Performance, Reliability, Ecosystem, and Release Governance.

use std::collections::HashMap;
use std::time::Duration;
use tulpar_devtools::governance::{
    ApiCatalogEntry, ApiLifecyclePolicy, ApiStabilityTier, BuildProvenanceAttestation,
    EmergencyHotfixDescriptor, ProvenanceVerifier, ReleaseRing, ReleaseRingManager, SbomGenerator,
    SignedReleaseManifest,
};
use tulpar_devtools::performance::{
    BudgetEvaluationResult, CacheComparisonMetrics, DiscardCandidate, HardwareMatrixNormalizer,
    HardwareProfile, HardwareTier, MemoryPressureLevel, PercentileMetrics, PerformanceBudget,
    PerformanceBudgetEvaluator, ProcessPriority, ProcessPriorityScheduler, TabDiscardState,
    TabDiscarder,
};
use tulpar_devtools::reliability::{
    HungRendererWatchdog, MemoryFootprintSnapshot, OomMitigationAction, OomPreventionManager,
    PrivacySafeCrashMetrics, ProcessHealthState, SoakIterationSnapshot, StabilitySoakHarness,
};

#[test]
fn test_statistical_percentiles_and_performance_budgets() {
    let samples = vec![
        Duration::from_micros(100),
        Duration::from_micros(120),
        Duration::from_micros(110),
        Duration::from_micros(150),
        Duration::from_micros(200),
        Duration::from_micros(500), // Outlier
    ];

    let metrics = PercentileMetrics::compute(&samples).expect("Should compute percentiles");
    assert_eq!(metrics.sample_count, 6);
    assert_eq!(metrics.min_us, 100.0);
    assert_eq!(metrics.max_us, 500.0);
    assert!(metrics.p50_us >= 110.0 && metrics.p50_us <= 150.0);
    assert!(metrics.p95_us > metrics.p50_us);

    // Budget evaluation
    let passing_budget = PerformanceBudget {
        benchmark_name: "test_bench".to_string(),
        budget_mean_us: 250.0,
        budget_p95_us: 600.0,
        noise_tolerance_pct: 5.0,
    };
    assert_eq!(
        PerformanceBudgetEvaluator::evaluate(&metrics, &passing_budget),
        BudgetEvaluationResult::Pass
    );

    let failing_budget = PerformanceBudget {
        benchmark_name: "test_bench".to_string(),
        budget_mean_us: 100.0,
        budget_p95_us: 150.0,
        noise_tolerance_pct: 5.0,
    };
    match PerformanceBudgetEvaluator::evaluate(&metrics, &failing_budget) {
        BudgetEvaluationResult::RegressionDetected { excess_pct } => {
            assert!(excess_pct > 0, "Regression must be flagged");
        }
        _ => panic!("Expected regression detection"),
    }

    // Cold vs Warm cache speedup
    let cache_metrics = CacheComparisonMetrics::compute(120.0, 30.0);
    assert!((cache_metrics.speedup_factor - 4.0).abs() < 1e-4);
    assert!(cache_metrics.cache_effective);
}

#[test]
fn test_tab_discarding_and_process_priorities() {
    let mut tabs = vec![
        DiscardCandidate {
            tab_id: 1,
            title: "Active Working Document".to_string(),
            is_active_tab: true,
            is_audio_playing: false,
            last_accessed_timestamp_secs: 100,
            estimated_memory_bytes: 80 * 1024 * 1024,
            discard_state: TabDiscardState::Active,
        },
        DiscardCandidate {
            tab_id: 2,
            title: "Music Stream in Background".to_string(),
            is_active_tab: false,
            is_audio_playing: true,
            last_accessed_timestamp_secs: 50,
            estimated_memory_bytes: 50 * 1024 * 1024,
            discard_state: TabDiscardState::Background,
        },
        DiscardCandidate {
            tab_id: 3,
            title: "Old Inactive Tab 1".to_string(),
            is_active_tab: false,
            is_audio_playing: false,
            last_accessed_timestamp_secs: 10, // Oldest
            estimated_memory_bytes: 120 * 1024 * 1024,
            discard_state: TabDiscardState::Background,
        },
        DiscardCandidate {
            tab_id: 4,
            title: "Old Inactive Tab 2".to_string(),
            is_active_tab: false,
            is_audio_playing: false,
            last_accessed_timestamp_secs: 30,
            estimated_memory_bytes: 90 * 1024 * 1024,
            discard_state: TabDiscardState::Background,
        },
    ];

    // Candidate selection must pick Tab 3 (oldest, not active, not playing audio)
    let candidate = TabDiscarder::select_discard_candidate(&mut tabs, 150)
        .expect("Should find discard candidate");
    assert_eq!(candidate.tab_id, 3);
    assert_eq!(candidate.title, "Old Inactive Tab 1");

    // Execute discard
    let freed_bytes = TabDiscarder::discard_tab(candidate);
    assert_eq!(freed_bytes, 120 * 1024 * 1024);
    assert_eq!(candidate.discard_state, TabDiscardState::Discarded);

    // Process priority scheduling
    assert_eq!(
        ProcessPriorityScheduler::determine_priority(true, false, false),
        ProcessPriority::Foreground
    );
    assert_eq!(
        ProcessPriorityScheduler::determine_priority(false, true, false),
        ProcessPriority::Foreground
    );
    assert_eq!(
        ProcessPriorityScheduler::determine_priority(false, false, false),
        ProcessPriority::Background
    );
    assert_eq!(
        ProcessPriorityScheduler::determine_priority(false, false, true),
        ProcessPriority::Throttled
    );

    assert_eq!(
        ProcessPriorityScheduler::timer_interval_clamp_ms(ProcessPriority::Foreground),
        4
    );
    assert_eq!(
        ProcessPriorityScheduler::timer_interval_clamp_ms(ProcessPriority::Background),
        1000
    );
}

#[test]
fn test_hardware_matrix_normalization() {
    let low_end = HardwareProfile::low_end_reference();
    let mid_range = HardwareProfile::mid_range_reference();
    let high_end = HardwareProfile::high_end_reference();

    assert_eq!(low_end.tier, HardwareTier::LowEnd);
    assert_eq!(mid_range.tier, HardwareTier::MidRange);
    assert_eq!(high_end.tier, HardwareTier::HighEnd);

    // Throughput normalization
    let raw_ops = 1000.0;
    let score_low = HardwareMatrixNormalizer::normalize_throughput(raw_ops, &low_end);
    let score_mid = HardwareMatrixNormalizer::normalize_throughput(raw_ops, &mid_range);
    let score_high = HardwareMatrixNormalizer::normalize_throughput(raw_ops, &high_end);

    assert!(
        score_low > score_mid,
        "Lower hardware normalizes to higher efficiency score"
    );
    assert!(score_mid > score_high);
}

#[test]
fn test_reliability_crash_metrics_and_hung_watchdog() {
    let mut metrics = PrivacySafeCrashMetrics::new();

    // Record 999 clean sessions and 1 crash
    for _ in 0..999 {
        metrics.record_clean_session(600); // 10 min session
    }
    metrics.record_crashed_session(120);

    assert_eq!(metrics.total_sessions_recorded, 1000);
    assert_eq!(metrics.crash_free_sessions, 999);
    assert!((metrics.crash_free_percentage() - 99.9).abs() < 1e-4);
    assert!(metrics.is_meeting_reliability_sla());

    // Hung renderer watchdog
    let mut watchdog = HungRendererWatchdog::new(10); // 10s timeout
    watchdog.record_heartbeat(101, 100);
    watchdog.record_heartbeat(102, 100);

    // At t=103, both are healthy
    assert!(watchdog.check_health(103).is_empty());
    assert_eq!(watchdog.get_health(101), Some(ProcessHealthState::Healthy));

    // At t=107, PID 101 has elapsed 7s (> 5s) -> Degraded
    assert!(watchdog.check_health(107).is_empty());
    assert_eq!(watchdog.get_health(101), Some(ProcessHealthState::Degraded));

    // At t=111, PID 101 still hasn't pinged (11s >= 10s -> Hung), but PID 102 pings at t=110
    watchdog.record_heartbeat(102, 110);
    let hung = watchdog.check_health(111);
    assert_eq!(hung, vec![101]);
    assert_eq!(watchdog.get_health(101), Some(ProcessHealthState::Hung));
    assert_eq!(watchdog.get_health(102), Some(ProcessHealthState::Healthy));

    // Recovery
    watchdog.recover_process(101, 112);
    assert_eq!(watchdog.get_health(101), Some(ProcessHealthState::Healthy));
}

#[test]
fn test_oom_prevention_manager() {
    let oom = OomPreventionManager::new(1000 * 1024 * 1024); // 1000 MiB quota

    assert_eq!(
        oom.evaluate_pressure(500 * 1024 * 1024),
        MemoryPressureLevel::Normal
    );
    assert_eq!(
        oom.evaluate_pressure(750 * 1024 * 1024),
        MemoryPressureLevel::ModeratePressure
    );
    assert_eq!(
        oom.evaluate_pressure(880 * 1024 * 1024),
        MemoryPressureLevel::CriticalPressure
    );
    assert_eq!(
        oom.evaluate_pressure(960 * 1024 * 1024),
        MemoryPressureLevel::OomImminent
    );

    // Mitigations
    let snapshot_moderate = MemoryFootprintSnapshot {
        current_allocated_bytes: 750 * 1024 * 1024,
        max_quota_bytes: 1000 * 1024 * 1024,
        cached_assets_bytes: 100 * 1024 * 1024,
    };
    match oom.determine_mitigation(&snapshot_moderate, Some(201)) {
        OomMitigationAction::PurgePartialCaches { bytes_to_release } => {
            assert_eq!(bytes_to_release, 50 * 1024 * 1024);
        }
        _ => panic!("Expected partial purge"),
    }

    let snapshot_imminent = MemoryFootprintSnapshot {
        current_allocated_bytes: 970 * 1024 * 1024,
        max_quota_bytes: 1000 * 1024 * 1024,
        cached_assets_bytes: 20 * 1024 * 1024,
    };
    match oom.determine_mitigation(&snapshot_imminent, Some(201)) {
        OomMitigationAction::EmergencyProcessTermination { target_pid } => {
            assert_eq!(target_pid, Some(201));
        }
        _ => panic!("Expected process termination"),
    }
}

#[test]
fn test_stability_soak_harness() {
    let mut harness = StabilitySoakHarness::new(10 * 1024 * 1024); // 10 MiB threshold

    for i in 0..10 {
        harness.record_iteration(SoakIterationSnapshot {
            iteration: i,
            allocated_memory_bytes: 50 * 1024 * 1024 + i * 100 * 1024, // minor 100KB growth
            open_file_handles: 12,
            live_dom_nodes: 500,
        });
    }

    let report = harness.evaluate_stability().expect("Report generated");
    assert_eq!(report.total_iterations, 10);
    assert!(!report.memory_leak_detected);
    assert!(!report.handle_leak_detected);
}

#[test]
fn test_sbom_generation_and_provenance_verification() {
    let sbom = SbomGenerator::generate_workspace_sbom();
    assert_eq!(sbom.bom_format, "CycloneDX");
    assert_eq!(sbom.spec_version, "1.5");
    assert!(sbom.components.iter().any(|c| c.name == "tulpar-core"));
    assert!(sbom.components.iter().any(|c| c.name == "tulpar-devtools"));
    assert!(sbom.components.iter().all(|c| c.license == "Apache-2.0"));

    let json_doc = SbomGenerator::to_json_string(&sbom).expect("Serialize SBOM to JSON");
    assert!(json_doc.contains("pkg:cargo/tulpar-core"));

    // Build Provenance
    let mut digests = HashMap::new();
    digests.insert(
        "tulpar-browser.exe".to_string(),
        "abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890".to_string(),
    );

    let attestation = BuildProvenanceAttestation {
        engine_version: "2.0.0".to_string(),
        git_commit_sha: "5a4df78d8d858efcebf8fcead87b76723c60f5bd".to_string(),
        target_triple: "x86_64-pc-windows-gnu".to_string(),
        rustc_version: "rustc 1.100.0".to_string(),
        build_profile: "release".to_string(),
        build_timestamp_utc: "2026-11-27T18:00:00Z".to_string(),
        artifact_sha256_digests: digests,
    };

    assert!(ProvenanceVerifier::verify_artifact_digest(
        &attestation,
        "tulpar-browser.exe",
        "abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890"
    ));
    assert!(!ProvenanceVerifier::verify_artifact_digest(
        &attestation,
        "tulpar-browser.exe",
        "wrong_hash"
    ));
}

#[test]
fn test_release_ring_governance_and_api_lifecycle() {
    let manifest_valid = SignedReleaseManifest {
        ring: ReleaseRing::Stable,
        version: "2.1.0".to_string(),
        min_version_allowed: "2.0.0".to_string(),
        package_url: "https://releases.tulpar.org/v2.1.0.tar.gz".to_string(),
        package_sha256: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            .to_string(),
        ed25519_signature: "sig_valid_12345".to_string(),
        release_notes_summary: "Tulpar 2.1 GA".to_string(),
    };

    // Forward upgrade from 2.0.0 to 2.1.0 succeeds
    assert!(ReleaseRingManager::validate_update("2.0.0", &manifest_valid).is_ok());

    // Downgrade from 2.2.0 to 2.1.0 fails
    assert!(ReleaseRingManager::validate_update("2.2.0", &manifest_valid).is_err());

    // Below rollback threshold fails
    let manifest_rollback = SignedReleaseManifest {
        ring: ReleaseRing::Stable,
        version: "2.1.0".to_string(),
        min_version_allowed: "2.2.0".to_string(), // higher threshold
        package_url: "https://releases.tulpar.org/v2.1.0.tar.gz".to_string(),
        package_sha256: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            .to_string(),
        ed25519_signature: "sig_valid_12345".to_string(),
        release_notes_summary: "Tulpar 2.1 GA".to_string(),
    };
    assert!(ReleaseRingManager::validate_update("2.0.0", &manifest_rollback).is_err());

    // Emergency hotfix authorization
    let hotfix = EmergencyHotfixDescriptor {
        cve_id: "CVE-2026-99999".to_string(),
        affected_subsystem: "tulpar-process".to_string(),
        severity: "Critical".to_string(),
        bypass_standard_freeze: true,
        authorized_lead_signature: "sec_lead_sig_abc".to_string(),
    };
    assert!(ReleaseRingManager::authorize_emergency_hotfix(&hotfix).is_ok());

    // API Lifecycle Policy
    let entry_stable = ApiCatalogEntry {
        symbol: "TulparEngine::init".to_string(),
        module_path: "tulpar_embed".to_string(),
        tier: ApiStabilityTier::Stable,
        introduced_in_version: "1.0.0".to_string(),
        deprecated_in_version: None,
        recommended_replacement: None,
    };
    assert!(ApiLifecyclePolicy::inspect_api_usage(&entry_stable).is_ok());

    let entry_deprecated = ApiCatalogEntry {
        symbol: "TulparEngine::legacy_start".to_string(),
        module_path: "tulpar_embed".to_string(),
        tier: ApiStabilityTier::Deprecated,
        introduced_in_version: "1.0.0".to_string(),
        deprecated_in_version: Some("2.0.0".to_string()),
        recommended_replacement: Some("TulparEngine::init".to_string()),
    };
    assert!(ApiLifecyclePolicy::inspect_api_usage(&entry_deprecated).is_err());
}
