//! Test262 ECMA-262 conformance test runner and outcome taxonomy.
//! Conforms to M021:
//! - Pinned commit SHA per run.
//! - Selected test suite partitioning.
//! - Strict outcome taxonomy with negative test handling.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Test262Suite {
    Language,
    BuiltIns,
    Intl,
    AnnexB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Test262Outcome {
    Pass,
    Fail,
    Timeout,
    Skip,
    NotRun,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Test262Record {
    pub file_path: String,
    pub suite: Test262Suite,
    pub description: String,
    pub is_negative: bool,
    pub expected_error_type: Option<String>,
    pub outcome: Test262Outcome,
    pub duration_us: u64,
}

pub struct Test262Runner {
    pub pinned_sha: String,
    pub records: Vec<Test262Record>,
}

impl Test262Runner {
    pub fn new(pinned_sha: impl Into<String>) -> Self {
        Self {
            pinned_sha: pinned_sha.into(),
            records: Vec::new(),
        }
    }

    /// Evaluates a test case with negative test awareness.
    #[allow(clippy::too_many_arguments)]
    pub fn record_test(
        &mut self,
        file_path: impl Into<String>,
        suite: Test262Suite,
        description: impl Into<String>,
        is_negative: bool,
        expected_error_type: Option<String>,
        actual_error: Option<&str>,
        duration_us: u64,
    ) {
        let outcome = if is_negative {
            // Negative test passes if it threw the expected error type
            match (expected_error_type.as_deref(), actual_error) {
                (Some(expected), Some(actual)) if actual.contains(expected) => Test262Outcome::Pass,
                _ => Test262Outcome::Fail,
            }
        } else {
            // Positive test passes if no error was raised
            if actual_error.is_none() {
                Test262Outcome::Pass
            } else {
                Test262Outcome::Fail
            }
        };

        self.records.push(Test262Record {
            file_path: file_path.into(),
            suite,
            description: description.into(),
            is_negative,
            expected_error_type,
            outcome,
            duration_us,
        });
    }

    /// Calculates pass rate percentage.
    pub fn pass_rate(&self) -> f64 {
        if self.records.is_empty() {
            return 100.0;
        }
        let passed = self
            .records
            .iter()
            .filter(|r| r.outcome == Test262Outcome::Pass)
            .count();
        (passed as f64 / self.records.len() as f64) * 100.0
    }
}
