//! Web Platform Tests (WPT) automated runner, regression gate, and quarantine tracker.
//! Strictly conforms to M021:
//! - Pinned commit SHA per run.
//! - Per-PR smoke vs Nightly/Weekly broader suites.
//! - Supported suite regressions block merge.
//! - Flaky tests quarantined with owner and expiry; never silently removed.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WptRunMode {
    PrSmoke,
    Nightly,
    WeeklyFull,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WptOutcome {
    Pass,
    Fail,
    Timeout,
    Skip,
    NotRun,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WptTestRecord {
    pub test_path: String,
    pub subtest: Option<String>,
    pub outcome: WptOutcome,
    pub duration_ms: u64,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlakyQuarantineEntry {
    pub test_path: String,
    pub owner: String,
    pub expiry_date: String,
    pub bug_id: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WptRegressionReport {
    pub total_tests: usize,
    pub passed: usize,
    pub failed: usize,
    pub timed_out: usize,
    pub skipped: usize,
    pub quarantined: usize,
    pub regressions: Vec<String>,
    pub is_merge_blocked: bool,
}

pub struct WptHarness {
    pub pinned_sha: String,
    pub mode: WptRunMode,
    pub quarantine_list: HashMap<String, FlakyQuarantineEntry>,
    pub baseline_results: HashMap<String, WptOutcome>,
    pub current_results: Vec<WptTestRecord>,
}

impl WptHarness {
    pub fn new(pinned_sha: impl Into<String>, mode: WptRunMode) -> Self {
        Self {
            pinned_sha: pinned_sha.into(),
            mode,
            quarantine_list: HashMap::new(),
            baseline_results: HashMap::new(),
            current_results: Vec::new(),
        }
    }

    /// Quarantines a flaky test with mandatory owner, expiry date, and bug tracking ID.
    pub fn quarantine_test(&mut self, entry: FlakyQuarantineEntry) {
        self.quarantine_list.insert(entry.test_path.clone(), entry);
    }

    /// Loads baseline results for regression comparison.
    pub fn set_baseline(&mut self, test_path: impl Into<String>, outcome: WptOutcome) {
        self.baseline_results.insert(test_path.into(), outcome);
    }

    /// Records the execution result of a test.
    pub fn record_result(&mut self, record: WptTestRecord) {
        self.current_results.push(record);
    }

    /// Evaluates the test suite against baselines and quarantine list to produce a regression report.
    pub fn evaluate_regressions(&self) -> WptRegressionReport {
        let mut passed = 0;
        let mut failed = 0;
        let mut timed_out = 0;
        let mut skipped = 0;
        let mut quarantined = 0;
        let mut regressions = Vec::new();

        for record in &self.current_results {
            let is_quarantined = self.quarantine_list.contains_key(&record.test_path);
            if is_quarantined {
                quarantined += 1;
            }

            match record.outcome {
                WptOutcome::Pass => passed += 1,
                WptOutcome::Fail => {
                    failed += 1;
                    if !is_quarantined {
                        // Check if previously passing in baseline
                        if let Some(&WptOutcome::Pass) =
                            self.baseline_results.get(&record.test_path)
                        {
                            regressions.push(record.test_path.clone());
                        }
                    }
                }
                WptOutcome::Timeout => {
                    timed_out += 1;
                    if !is_quarantined {
                        if let Some(&WptOutcome::Pass) =
                            self.baseline_results.get(&record.test_path)
                        {
                            regressions.push(format!("{} (timeout)", record.test_path));
                        }
                    }
                }
                WptOutcome::Skip => skipped += 1,
                WptOutcome::NotRun => {}
            }
        }

        let is_merge_blocked = !regressions.is_empty();

        WptRegressionReport {
            total_tests: self.current_results.len(),
            passed,
            failed,
            timed_out,
            skipped,
            quarantined,
            regressions,
            is_merge_blocked,
        }
    }

    /// Exports test results into a standard JSON report format.
    pub fn export_json_report(&self) -> String {
        let report = self.evaluate_regressions();
        serde_json::to_string_pretty(&serde_json::json!({
            "upstream_pinned_sha": self.pinned_sha,
            "run_mode": format!("{:?}", self.mode),
            "summary": report,
            "records": self.current_results,
            "quarantined_tests": self.quarantine_list.values().collect::<Vec<_>>()
        }))
        .unwrap_or_default()
    }
}
