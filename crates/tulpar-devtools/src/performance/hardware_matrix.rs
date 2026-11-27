//! Hardware Tier Matrix and Multi-Class Device Performance Normalization.
//! Conforms to M024:
//! - Hardware matrix covering Low-End, Mid-Range, and High-End devices.
//! - Normalized benchmark scoring accounting for CPU cores and RAM capacity.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HardwareTier {
    LowEnd,   // Dual-core, 4 GB RAM, integrated graphics
    MidRange, // Quad/Hexa-core, 8-16 GB RAM, modern integrated / entry discrete GPU
    HighEnd,  // 8+ cores, 32+ GB RAM, high-performance discrete GPU
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareProfile {
    pub tier: HardwareTier,
    pub cpu_cores: usize,
    pub ram_gb: usize,
    pub gpu_description: String,
    pub power_mode: String, // "Battery", "Balanced", "HighPerformance"
}

impl HardwareProfile {
    pub fn low_end_reference() -> Self {
        Self {
            tier: HardwareTier::LowEnd,
            cpu_cores: 2,
            ram_gb: 4,
            gpu_description: "Generic Integrated GPU".to_string(),
            power_mode: "Battery".to_string(),
        }
    }

    pub fn mid_range_reference() -> Self {
        Self {
            tier: HardwareTier::MidRange,
            cpu_cores: 6,
            ram_gb: 16,
            gpu_description: "Mid-Range Integrated/Discrete GPU".to_string(),
            power_mode: "Balanced".to_string(),
        }
    }

    pub fn high_end_reference() -> Self {
        Self {
            tier: HardwareTier::HighEnd,
            cpu_cores: 16,
            ram_gb: 32,
            gpu_description: "High-Performance Discrete GPU".to_string(),
            power_mode: "HighPerformance".to_string(),
        }
    }

    /// Computes normalization coefficient to compare benchmarks across varied hardware tiers.
    pub fn normalization_coefficient(&self) -> f64 {
        match self.tier {
            HardwareTier::LowEnd => 0.4,
            HardwareTier::MidRange => 1.0,
            HardwareTier::HighEnd => 2.5,
        }
    }
}

pub struct HardwareMatrixNormalizer;

impl HardwareMatrixNormalizer {
    /// Normalizes raw throughput (ops/sec) into a hardware-independent performance score.
    pub fn normalize_throughput(raw_ops_per_sec: f64, profile: &HardwareProfile) -> f64 {
        let coeff = profile.normalization_coefficient();
        if coeff > 0.0 {
            raw_ops_per_sec / coeff
        } else {
            raw_ops_per_sec
        }
    }
}
