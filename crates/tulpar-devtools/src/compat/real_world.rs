//! Real-World Compatibility Test Suite under Controlled Reproducible Environments.
//! Conforms to M022:
//! - Representative categories: Search, Social, Media, E-Commerce, Developer, Productivity, Government.
//! - Controlled environment variables: Locale, Timezone, DPR (Device Pixel Ratio), Viewport.
//! - Artifact collection: Screenshot golden diff, network traces, console logs, and DOM snapshots.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RepresentativeCategory {
    SearchAndPortal,
    SocialNetworking,
    StreamingMedia,
    ECommerce,
    DeveloperEcosystem,
    ProductivityAndDocs,
    GovernmentAndBanking,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestEnvironmentConfig {
    pub locale: String,          // e.g. "en-US", "tr-TR"
    pub timezone: String,        // e.g. "UTC", "Europe/Istanbul"
    pub device_pixel_ratio: f32, // 1.0 (Standard) or 2.0 (HiDPI / Retina)
    pub viewport_width: u32,     // 1280
    pub viewport_height: u32,    // 720
    pub enforce_clean_profile: bool,
}

impl Default for TestEnvironmentConfig {
    fn default() -> Self {
        Self {
            locale: "en-US".to_string(),
            timezone: "UTC".to_string(),
            device_pixel_ratio: 1.0,
            viewport_width: 1280,
            viewport_height: 720,
            enforce_clean_profile: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactBundle {
    pub target_url: String,
    pub category: RepresentativeCategory,
    pub screenshot_sha256: String,
    pub network_requests_count: usize,
    pub console_errors_count: usize,
    pub dom_snapshot_bytes: usize,
    pub render_time_ms: u64,
    pub passed_golden_diff: bool,
}

pub struct RealWorldCompatibilityHarness {
    pub config: TestEnvironmentConfig,
    pub test_results: Vec<ArtifactBundle>,
}

impl RealWorldCompatibilityHarness {
    pub fn new(config: TestEnvironmentConfig) -> Self {
        Self {
            config,
            test_results: Vec::new(),
        }
    }

    /// Records an execution run against a representative category site.
    #[allow(clippy::too_many_arguments)]
    pub fn record_test_run(
        &mut self,
        target_url: impl Into<String>,
        category: RepresentativeCategory,
        screenshot_sha256: impl Into<String>,
        network_requests_count: usize,
        console_errors_count: usize,
        dom_snapshot_bytes: usize,
        render_time_ms: u64,
        expected_golden_hash: Option<&str>,
    ) {
        let hash = screenshot_sha256.into();
        let passed_golden_diff = expected_golden_hash.map(|exp| exp == hash).unwrap_or(true);

        self.test_results.push(ArtifactBundle {
            target_url: target_url.into(),
            category,
            screenshot_sha256: hash,
            network_requests_count,
            console_errors_count,
            dom_snapshot_bytes,
            render_time_ms,
            passed_golden_diff,
        });
    }

    /// Returns pass rate percentage for real-world tests.
    pub fn pass_rate(&self) -> f64 {
        if self.test_results.is_empty() {
            return 100.0;
        }
        let passed = self
            .test_results
            .iter()
            .filter(|r| r.passed_golden_diff && r.console_errors_count == 0)
            .count();
        (passed as f64 / self.test_results.len() as f64) * 100.0
    }

    pub fn total_tested(&self) -> usize {
        self.test_results.len()
    }
}
