//! GPU Driver Blocklist, Versioned Hardware Database, and Safe Software Fallback (ADR-0030).
//!
//! Provides hardware/driver blacklist querying, fine-grained feature disabling
//! (WebGPU, Hardware Decode, D3D11 Zero-Copy), Ed25519-signed remote blocklist updates,
//! anti-rollback protection, and graceful fallback to CPU SoftwareSurface rasterization.

use crate::gpu::{DeviceLostReason, GpuDeviceManager};
use std::collections::HashSet;
use std::fmt;
use tulpar_security::crypto::ed25519_verify;

/// Distinct GPU hardware/pipeline features that can be selectively blocked or allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum GpuFeature {
    /// All GPU acceleration (when disabled, entire pipeline falls back to CPU rasterizer).
    AllGpu,
    /// WebGPU API execution pipeline.
    WebGpu,
    /// Hardware video decode (D3D11VA, VA-API, VideoToolbox).
    HardwareDecode,
    /// Direct3D 11 to wgpu zero-copy texture surface sharing.
    D3d11ZeroCopy,
    /// Vulkan hardware compositing surface.
    VulkanCompositor,
    /// Accelerated HTML5 Canvas 2D rendering context.
    AcceleratedCanvas2d,
}

impl fmt::Display for GpuFeature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AllGpu => write!(f, "All Hardware GPU Acceleration"),
            Self::WebGpu => write!(f, "WebGPU Pipeline"),
            Self::HardwareDecode => write!(f, "Hardware Video Decode"),
            Self::D3d11ZeroCopy => write!(f, "D3D11 Zero-Copy Video Surface"),
            Self::VulkanCompositor => write!(f, "Vulkan Compositor Surface"),
            Self::AcceleratedCanvas2d => write!(f, "Accelerated Canvas 2D"),
        }
    }
}

/// Action to take when a blocklist rule matches a GPU adapter and driver combination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlocklistAction {
    /// Allow all features without restriction.
    Allow,
    /// Completely block GPU hardware and force CPU software rasterizer fallback.
    BlockAllGpu,
    /// Disable specific GPU features while keeping remaining hardware features enabled.
    DisableFeatures(Vec<GpuFeature>),
}

/// Information describing a target GPU device and host platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpuDeviceIdentifier {
    /// PCI Vendor ID (e.g. 0x10DE for NVIDIA, 0x8086 for Intel, 0x1002 for AMD, 0x5143 for Qualcomm).
    pub vendor_id: u32,
    /// Optional PCI Device ID.
    pub device_id: Option<u32>,
    /// Target Operating System ("windows", "linux", "macos", "android").
    pub os: String,
    /// Driver version string (e.g. "511.09", "30.0.100.9999", "21.4.1").
    pub driver_version: String,
    /// Human-readable vendor name (e.g. "NVIDIA", "Intel", "AMD").
    pub vendor_name: String,
    /// Human-readable device/adapter name (e.g. "NVIDIA GeForce RTX 4060 Laptop GPU").
    pub device_name: String,
}

impl GpuDeviceIdentifier {
    pub fn new(
        vendor_id: u32,
        device_id: Option<u32>,
        os: &str,
        driver_version: &str,
        vendor_name: &str,
        device_name: &str,
    ) -> Self {
        Self {
            vendor_id,
            device_id,
            os: os.to_lowercase(),
            driver_version: driver_version.to_string(),
            vendor_name: vendor_name.to_string(),
            device_name: device_name.to_string(),
        }
    }
}

/// An entry in the GPU driver blocklist database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlocklistRule {
    pub rule_id: u32,
    pub vendor_id: u32,
    pub device_id: Option<u32>,
    pub os: Option<String>,
    /// Optional maximum driver version (exclusive); rule matches if driver < max_driver_version.
    pub max_driver_version: Option<String>,
    pub action: BlocklistAction,
    pub rationale: String,
    pub bug_url: Option<String>,
}

/// Result of evaluating a GPU adapter against the active blocklist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpuEvaluationResult {
    /// True if hardware GPU acceleration is permitted (at least partially).
    pub allowed: bool,
    /// Set of features that are disabled for this device.
    pub disabled_features: Vec<GpuFeature>,
    /// Whether the device must fall back completely to CPU software rasterization.
    pub fallback_to_software: bool,
    /// IDs of all blocklist rules that matched this device.
    pub matched_rules: Vec<u32>,
    /// Explanations and security/crash rationales for the matched rules.
    pub rationales: Vec<String>,
}

impl GpuEvaluationResult {
    pub fn is_feature_enabled(&self, feature: GpuFeature) -> bool {
        if self.fallback_to_software {
            return false;
        }
        !self.disabled_features.contains(&feature) && !self.disabled_features.contains(&GpuFeature::AllGpu)
    }
}

/// Error encountered during remote blocklist signature validation or update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlocklistError {
    InvalidSignature,
    RollbackAttemptRejected { current: u64, attempted: u64 },
    MalformedPayload(String),
}

impl fmt::Display for BlocklistError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSignature => write!(f, "Cryptographic signature verification failed (Ed25519)"),
            Self::RollbackAttemptRejected { current, attempted } => write!(
                f,
                "Blocklist rollback rejected: attempted version {} <= current version {}",
                attempted, current
            ),
            Self::MalformedPayload(e) => write!(f, "Malformed blocklist payload: {}", e),
        }
    }
}

impl std::error::Error for BlocklistError {}

/// Versioned GPU driver blocklist database.
#[derive(Debug, Clone)]
pub struct GpuDriverBlocklist {
    pub version: u64,
    pub updated_at: String,
    rules: Vec<BlocklistRule>,
}

impl Default for GpuDriverBlocklist {
    fn default() -> Self {
        Self::standard_baseline()
    }
}

impl GpuDriverBlocklist {
    /// Constructs the standard baseline blocklist containing known unstable/crashed vendor drivers.
    pub fn standard_baseline() -> Self {
        let rules = vec![
            // Rule 1: Legacy Intel HD Graphics on Windows with ancient driver (< 15.28) causes GPU driver reset.
            BlocklistRule {
                rule_id: 1001,
                vendor_id: 0x8086, // Intel
                device_id: Some(0x0102), // Intel HD Graphics 2000
                os: Some("windows".to_string()),
                max_driver_version: Some("15.28.24.4229".to_string()),
                action: BlocklistAction::BlockAllGpu,
                rationale: "Legacy Intel SandyBridge driver causes driver reset / D3D11 crash".to_string(),
                bug_url: Some("https://tulpar.dev/bugs/gpu-1001".to_string()),
            },
            // Rule 2: NVIDIA driver < 456.71 on Windows has known Vulkan/WebGPU shader compilation crashes.
            BlocklistRule {
                rule_id: 1002,
                vendor_id: 0x10DE, // NVIDIA
                device_id: None,
                os: Some("windows".to_string()),
                max_driver_version: Some("456.71".to_string()),
                action: BlocklistAction::DisableFeatures(vec![GpuFeature::WebGpu, GpuFeature::D3d11ZeroCopy]),
                rationale: "NVIDIA driver older than 456.71 has known memory leaks in Vulkan pipeline and D3D11 interop".to_string(),
                bug_url: Some("https://tulpar.dev/bugs/gpu-1002".to_string()),
            },
            // Rule 3: AMD Radeon driver < 21.4.1 has VA-API/D3D11VA hardware video decode green artifact bug.
            BlocklistRule {
                rule_id: 1003,
                vendor_id: 0x1002, // AMD
                device_id: None,
                os: Some("windows".to_string()),
                max_driver_version: Some("21.4.1".to_string()),
                action: BlocklistAction::DisableFeatures(vec![GpuFeature::HardwareDecode]),
                rationale: "AMD Adrenalin drivers prior to 21.4.1 suffer hardware decoding surface corruption".to_string(),
                bug_url: Some("https://tulpar.dev/bugs/gpu-1003".to_string()),
            },
            // Rule 4: Qualcomm Adreno 5xx series Vulkan driver instability.
            BlocklistRule {
                rule_id: 1004,
                vendor_id: 0x5143, // Qualcomm
                device_id: Some(0x0530),
                os: Some("android".to_string()),
                max_driver_version: Some("512.0".to_string()),
                action: BlocklistAction::DisableFeatures(vec![GpuFeature::VulkanCompositor, GpuFeature::WebGpu]),
                rationale: "Qualcomm Adreno 5xx Vulkan driver bug crashes on depth/stencil attachment creation".to_string(),
                bug_url: Some("https://tulpar.dev/bugs/gpu-1004".to_string()),
            },
        ];

        Self {
            version: 2026112801,
            updated_at: "2026-11-28T00:00:00Z".to_string(),
            rules,
        }
    }

    pub fn rule_count(&self) -> usize {
        self.rules.len()
    }

    pub fn add_rule(&mut self, rule: BlocklistRule) {
        self.rules.push(rule);
    }

    /// Evaluates a GPU device against all active blocklist rules.
    pub fn evaluate(&self, gpu: &GpuDeviceIdentifier) -> GpuEvaluationResult {
        let mut fallback_to_software = false;
        let mut disabled_features = HashSet::new();
        let mut matched_rules = Vec::new();
        let mut rationales = Vec::new();

        for rule in &self.rules {
            if rule.vendor_id != gpu.vendor_id {
                continue;
            }

            if let Some(dev_id) = rule.device_id {
                if let Some(gpu_dev_id) = gpu.device_id {
                    if dev_id != gpu_dev_id {
                        continue;
                    }
                } else {
                    continue;
                }
            }

            if let Some(ref rule_os) = rule.os {
                if rule_os.to_lowercase() != gpu.os.to_lowercase() {
                    continue;
                }
            }

            if let Some(ref max_ver) = rule.max_driver_version {
                if !Self::is_version_less_than(&gpu.driver_version, max_ver) {
                    continue;
                }
            }

            // Rule matches!
            matched_rules.push(rule.rule_id);
            rationales.push(rule.rationale.clone());

            match &rule.action {
                BlocklistAction::Allow => {}
                BlocklistAction::BlockAllGpu => {
                    fallback_to_software = true;
                    disabled_features.insert(GpuFeature::AllGpu);
                    disabled_features.insert(GpuFeature::WebGpu);
                    disabled_features.insert(GpuFeature::HardwareDecode);
                    disabled_features.insert(GpuFeature::D3d11ZeroCopy);
                    disabled_features.insert(GpuFeature::VulkanCompositor);
                    disabled_features.insert(GpuFeature::AcceleratedCanvas2d);
                }
                BlocklistAction::DisableFeatures(features) => {
                    for f in features {
                        disabled_features.insert(*f);
                    }
                }
            }
        }

        let mut feature_list: Vec<GpuFeature> = disabled_features.into_iter().collect();
        feature_list.sort();

        GpuEvaluationResult {
            allowed: !fallback_to_software,
            disabled_features: feature_list,
            fallback_to_software,
            matched_rules,
            rationales,
        }
    }

    /// Compares two version strings (e.g. "456.70" vs "456.71" or "15.28.24.4229" vs "15.28.24.4230").
    /// Returns true if `actual < max`.
    pub fn is_version_less_than(actual: &str, max: &str) -> bool {
        let actual_parts: Vec<u64> = actual
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|s| s.parse::<u64>().ok())
            .collect();
        let max_parts: Vec<u64> = max
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|s| s.parse::<u64>().ok())
            .collect();

        for i in 0..std::cmp::max(actual_parts.len(), max_parts.len()) {
            let a = actual_parts.get(i).copied().unwrap_or(0);
            let m = max_parts.get(i).copied().unwrap_or(0);
            if a < m {
                return true;
            } else if a > m {
                return false;
            }
        }
        false
    }

    /// Verifies an Ed25519 signature over a remote blocklist update and applies it
    /// if and only if the signature is valid and the version is strictly greater (anti-rollback).
    pub fn update_signed(
        &mut self,
        payload_bytes: &[u8],
        signature_bytes: &[u8],
        public_key_bytes: &[u8],
        new_version: u64,
        updated_at: &str,
        new_rules: Vec<BlocklistRule>,
    ) -> Result<u64, BlocklistError> {
        // 1. Anti-rollback check
        if new_version <= self.version {
            return Err(BlocklistError::RollbackAttemptRejected {
                current: self.version,
                attempted: new_version,
            });
        }

        // 2. Cryptographic signature check (Ed25519)
        ed25519_verify(public_key_bytes, payload_bytes, signature_bytes)
            .map_err(|_| BlocklistError::InvalidSignature)?;

        // 3. Apply state update
        self.version = new_version;
        self.updated_at = updated_at.to_string();
        self.rules = new_rules;

        Ok(self.version)
    }

    /// Generates structured diagnostics formatted for `tulpar://gpu`.
    pub fn generate_diagnostics(&self, gpu: &GpuDeviceIdentifier) -> GpuDiagnosticsReport {
        let eval = self.evaluate(gpu);
        let status = if eval.fallback_to_software {
            "SOFTWARE_FALLBACK_ACTIVE".to_string()
        } else if !eval.disabled_features.is_empty() {
            "PARTIALLY_ACCELERATED".to_string()
        } else {
            "HARDWARE_ACCELERATED".to_string()
        };

        GpuDiagnosticsReport {
            database_version: self.version,
            status,
            vendor: gpu.vendor_name.clone(),
            device: gpu.device_name.clone(),
            driver_version: gpu.driver_version.clone(),
            os: gpu.os.clone(),
            webgpu_supported: eval.is_feature_enabled(GpuFeature::WebGpu),
            hardware_decode_supported: eval.is_feature_enabled(GpuFeature::HardwareDecode),
            d3d11_zerocopy_supported: eval.is_feature_enabled(GpuFeature::D3d11ZeroCopy),
            vulkan_compositor_supported: eval.is_feature_enabled(GpuFeature::VulkanCompositor),
            matched_rules: eval.matched_rules,
            reasons: eval.rationales,
        }
    }
}

/// Structured diagnostic payload rendered on `tulpar://gpu`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpuDiagnosticsReport {
    pub database_version: u64,
    pub status: String,
    pub vendor: String,
    pub device: String,
    pub driver_version: String,
    pub os: String,
    pub webgpu_supported: bool,
    pub hardware_decode_supported: bool,
    pub d3d11_zerocopy_supported: bool,
    pub vulkan_compositor_supported: bool,
    pub matched_rules: Vec<u32>,
    pub reasons: Vec<String>,
}

impl GpuDeviceManager {
    /// Applies blocklist evaluation to the device manager.
    /// If fallback to software is demanded, seamlessly shifts to CPU SoftwareSurface fallback.
    pub fn apply_blocklist(&mut self, eval: &GpuEvaluationResult) {
        if eval.fallback_to_software {
            self.trigger_device_loss(DeviceLostReason::DriverCrash);
        }
    }
}
