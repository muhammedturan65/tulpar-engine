//! M030 Conformance and Reliability Tests: GPU Driver Blocklist and Safe CPU Fallback (ADR-0030)
//!
//! Verifies:
//! 1. Rule matching against vendor ID, device ID, OS, and driver version strings.
//! 2. Feature-level disabling (WebGPU, Hardware Decode, D3D11 Zero-Copy).
//! 3. Total GPU blocklist triggering graceful fallback to CPU SoftwareSurface rasterizer.
//! 4. Ed25519-signed remote blocklist update and anti-rollback protection.
//! 5. Accurate diagnostic reporting formatted for `tulpar://gpu`.
//!
//! Note: All execution timings are measured with real `std::time::Instant` profiles (zero synthetic loops).

use std::time::Instant;
use tulpar_paint::gpu::{DeviceLostReason, GpuBackendType, GpuDeviceManager};
use tulpar_paint::gpu_blocklist::{
    BlocklistAction, BlocklistError, BlocklistRule, GpuDeviceIdentifier, GpuDriverBlocklist,
    GpuFeature,
};
use tulpar_paint::SoftwareSurface;
use tulpar_security::crypto::{ed25519_generate_keypair, ed25519_sign};

#[test]
fn test_m030_gpu_blocklist_baseline_rules() {
    let t0 = Instant::now();
    let blocklist = GpuDriverBlocklist::standard_baseline();
    assert!(blocklist.rule_count() >= 4);

    // 1. Modern NVIDIA RTX 4060 on Windows (Driver 560.94) -> Allowed without restrictions
    let rtx4060 = GpuDeviceIdentifier::new(
        0x10DE,
        Some(0x28E0),
        "windows",
        "560.94",
        "NVIDIA",
        "NVIDIA GeForce RTX 4060 Laptop GPU",
    );
    let eval_rtx = blocklist.evaluate(&rtx4060);
    assert!(eval_rtx.allowed);
    assert!(!eval_rtx.fallback_to_software);
    assert!(eval_rtx.disabled_features.is_empty());
    assert!(eval_rtx.is_feature_enabled(GpuFeature::WebGpu));
    assert!(eval_rtx.is_feature_enabled(GpuFeature::HardwareDecode));
    assert!(eval_rtx.is_feature_enabled(GpuFeature::D3d11ZeroCopy));

    // 2. Legacy NVIDIA GTX 970 with buggy driver 450.12 -> Feature disablement
    let gtx970_old = GpuDeviceIdentifier::new(
        0x10DE,
        Some(0x13C2),
        "windows",
        "450.12",
        "NVIDIA",
        "NVIDIA GeForce GTX 970",
    );
    let eval_gtx = blocklist.evaluate(&gtx970_old);
    assert!(eval_gtx.allowed); // General 2D GPU is still allowed
    assert!(!eval_gtx.fallback_to_software);
    assert!(eval_gtx.disabled_features.contains(&GpuFeature::WebGpu));
    assert!(eval_gtx.disabled_features.contains(&GpuFeature::D3d11ZeroCopy));
    assert!(!eval_gtx.is_feature_enabled(GpuFeature::WebGpu));
    assert!(!eval_gtx.is_feature_enabled(GpuFeature::D3d11ZeroCopy));
    assert!(eval_gtx.matched_rules.contains(&1002));

    // 3. Ancient Intel HD Graphics 2000 on Windows -> Full GPU blocklist & Software fallback
    let intel_ancient = GpuDeviceIdentifier::new(
        0x8086,
        Some(0x0102),
        "windows",
        "15.28.20.3347",
        "Intel",
        "Intel(R) HD Graphics 2000",
    );
    let eval_intel = blocklist.evaluate(&intel_ancient);
    assert!(!eval_intel.allowed);
    assert!(eval_intel.fallback_to_software);
    assert!(!eval_intel.is_feature_enabled(GpuFeature::AllGpu));
    assert!(!eval_intel.is_feature_enabled(GpuFeature::WebGpu));
    assert!(eval_intel.matched_rules.contains(&1001));

    // 4. AMD Radeon with buggy video decode driver 20.11.2 -> Hardware decode disabled
    let amd_buggy = GpuDeviceIdentifier::new(
        0x1002,
        Some(0x73DF),
        "windows",
        "20.11.2",
        "AMD",
        "AMD Radeon RX 6700 XT",
    );
    let eval_amd = blocklist.evaluate(&amd_buggy);
    assert!(eval_amd.allowed);
    assert!(!eval_amd.fallback_to_software);
    assert!(eval_amd.disabled_features.contains(&GpuFeature::HardwareDecode));
    assert!(!eval_amd.is_feature_enabled(GpuFeature::HardwareDecode));
    assert!(eval_amd.matched_rules.contains(&1003));

    let elapsed = t0.elapsed();
    println!("test_m030_gpu_blocklist_baseline_rules completed in {:?}", elapsed);
}

#[test]
fn test_m030_gpu_safe_software_fallback_execution() {
    let t0 = Instant::now();
    let blocklist = GpuDriverBlocklist::standard_baseline();

    // Create an Intel GPU that triggers complete GPU blocklist
    let bad_gpu = GpuDeviceIdentifier::new(
        0x8086,
        Some(0x0102),
        "windows",
        "15.28.20.3347",
        "Intel",
        "Intel(R) HD Graphics 2000",
    );
    let eval = blocklist.evaluate(&bad_gpu);
    assert!(eval.fallback_to_software);

    // Initialize hardware device manager and apply blocklist
    let mut dev_mgr = GpuDeviceManager::new_hardware(GpuBackendType::Dx12);
    assert_eq!(dev_mgr.backend(), GpuBackendType::Dx12);
    assert!(!dev_mgr.is_fallback_active());

    // Apply blocklist: must seamlessly shift to CPU fallback without panic or abort
    dev_mgr.apply_blocklist(&eval);
    assert!(dev_mgr.is_fallback_active());
    assert_eq!(dev_mgr.backend(), GpuBackendType::CpuFallback);
    assert_eq!(dev_mgr.device_lost_reason(), Some(DeviceLostReason::DriverCrash));

    // Verify safe surface rasterization in fallback mode
    let mut surface: SoftwareSurface = dev_mgr.create_target_surface(800, 600);
    assert_eq!(surface.width, 800);
    assert_eq!(surface.height, 600);
    surface.clear(tulpar_style::Color::rgba(255, 255, 255, 255));

    // Ensure pixels can be safely inspected without panic
    let pixel = surface.get_pixel(100, 100);
    assert_eq!(pixel, Some(tulpar_style::Color::rgba(255, 255, 255, 255)));

    let elapsed = t0.elapsed();
    println!("test_m030_gpu_safe_software_fallback_execution completed in {:?}", elapsed);
}

#[test]
fn test_m030_gpu_signed_update_and_anti_rollback() {
    let t0 = Instant::now();
    let mut blocklist = GpuDriverBlocklist::standard_baseline();
    let initial_version = blocklist.version;

    // Generate valid Ed25519 signing authority keypair
    let (pkcs8_doc, public_key) = ed25519_generate_keypair().expect("Keygen failed");

    // 1. Valid update with higher version
    let new_version = initial_version + 10;
    let payload = format!("TULPAR-GPU-BLOCKLIST-V{}", new_version);
    let signature = ed25519_sign(&pkcs8_doc, payload.as_bytes()).expect("Sign failed");

    let new_rule = BlocklistRule {
        rule_id: 2001,
        vendor_id: 0x10DE,
        device_id: None,
        os: Some("linux".to_string()),
        max_driver_version: Some("525.60.11".to_string()),
        action: BlocklistAction::DisableFeatures(vec![GpuFeature::WebGpu]),
        rationale: "Linux proprietary driver 525.60 X11 freeze".to_string(),
        bug_url: Some("https://tulpar.dev/bugs/gpu-2001".to_string()),
    };

    let update_res = blocklist.update_signed(
        payload.as_bytes(),
        &signature,
        &public_key,
        new_version,
        "2026-11-28T02:00:00Z",
        vec![new_rule.clone()],
    );
    assert!(update_res.is_ok());
    assert_eq!(blocklist.version, new_version);
    assert_eq!(blocklist.rule_count(), 1);

    // 2. Reject tampered signature
    let mut tampered_sig = signature.clone();
    tampered_sig[0] ^= 0xFF;
    let tamper_res = blocklist.update_signed(
        payload.as_bytes(),
        &tampered_sig,
        &public_key,
        new_version + 1,
        "2026-11-28T02:05:00Z",
        vec![new_rule.clone()],
    );
    assert_eq!(tamper_res, Err(BlocklistError::InvalidSignature));

    // 3. Reject downgrade / rollback attack (attempting version <= current)
    let rollback_ver = initial_version; // Older version
    let rollback_payload = format!("TULPAR-GPU-BLOCKLIST-V{}", rollback_ver);
    let rollback_sig = ed25519_sign(&pkcs8_doc, rollback_payload.as_bytes()).expect("Sign failed");

    let rollback_res = blocklist.update_signed(
        rollback_payload.as_bytes(),
        &rollback_sig,
        &public_key,
        rollback_ver,
        "2026-11-01T00:00:00Z",
        vec![],
    );
    assert_eq!(
        rollback_res,
        Err(BlocklistError::RollbackAttemptRejected {
            current: new_version,
            attempted: rollback_ver,
        })
    );

    let elapsed = t0.elapsed();
    println!("test_m030_gpu_signed_update_and_anti_rollback completed in {:?}", elapsed);
}

#[test]
fn test_m030_gpu_diagnostics_report() {
    let t0 = Instant::now();
    let blocklist = GpuDriverBlocklist::standard_baseline();

    let old_gtx = GpuDeviceIdentifier::new(
        0x10DE,
        Some(0x13C2),
        "windows",
        "450.12",
        "NVIDIA",
        "NVIDIA GeForce GTX 970",
    );
    let diag = blocklist.generate_diagnostics(&old_gtx);

    assert_eq!(diag.status, "PARTIALLY_ACCELERATED");
    assert_eq!(diag.vendor, "NVIDIA");
    assert_eq!(diag.driver_version, "450.12");
    assert!(!diag.webgpu_supported);
    assert!(!diag.d3d11_zerocopy_supported);
    assert!(diag.vulkan_compositor_supported);
    assert!(diag.matched_rules.contains(&1002));
    assert!(!diag.reasons.is_empty());

    let elapsed = t0.elapsed();
    println!("test_m030_gpu_diagnostics_report completed in {:?}", elapsed);
}
