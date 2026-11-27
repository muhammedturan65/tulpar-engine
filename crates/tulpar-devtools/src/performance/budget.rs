//! Performance Percentile Evaluation, Regression Budgets, and Cache Comparison Metrics.
//! Conforms to M024:
//! - Percentile distribution: p50, p95, p99, median, mean, std_dev.
//! - Regression budgets by benchmark and noise threshold policy.
//! - Cold vs Warm cache performance delta analysis.

use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PercentileMetrics {
    pub sample_count: usize,
    pub mean_us: f64,
    pub median_us: f64,
    pub p50_us: f64,
    pub p95_us: f64,
    pub p99_us: f64,
    pub std_dev_us: f64,
    pub min_us: f64,
    pub max_us: f64,
}

impl PercentileMetrics {
    /// Computes accurate percentiles and distribution statistics from raw duration samples.
    pub fn compute(times: &[Duration]) -> Option<Self> {
        if times.is_empty() {
            return None;
        }

        let mut samples_us: Vec<f64> = times.iter().map(|d| d.as_micros() as f64).collect();
        samples_us.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

        let count = samples_us.len();
        let total: f64 = samples_us.iter().sum();
        let mean = total / count as f64;

        let variance: f64 = samples_us
            .iter()
            .map(|val| {
                let diff = val - mean;
                diff * diff
            })
            .sum::<f64>()
            / count as f64;
        let std_dev = variance.sqrt();

        let percentile = |p: f64| -> f64 {
            let rank = (p / 100.0) * (count - 1) as f64;
            let low = rank.floor() as usize;
            let high = rank.ceil() as usize;
            let weight = rank - low as f64;
            samples_us[low] + weight * (samples_us[high] - samples_us[low])
        };

        Some(Self {
            sample_count: count,
            mean_us: mean,
            median_us: percentile(50.0),
            p50_us: percentile(50.0),
            p95_us: percentile(95.0),
            p99_us: percentile(99.0),
            std_dev_us: std_dev,
            min_us: *samples_us.first().unwrap_or(&0.0),
            max_us: *samples_us.last().unwrap_or(&0.0),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceBudget {
    pub benchmark_name: String,
    pub budget_mean_us: f64,
    pub budget_p95_us: f64,
    pub noise_tolerance_pct: f64, // e.g. 5.0 for 5% noise tolerance
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BudgetEvaluationResult {
    Pass,
    WarningWithinNoise,
    RegressionDetected { excess_pct: u32 },
}

pub struct PerformanceBudgetEvaluator;

impl PerformanceBudgetEvaluator {
    /// Evaluates measured metrics against established budget threshold.
    pub fn evaluate(
        metrics: &PercentileMetrics,
        budget: &PerformanceBudget,
    ) -> BudgetEvaluationResult {
        let max_allowed_mean = budget.budget_mean_us * (1.0 + budget.noise_tolerance_pct / 100.0);
        let max_allowed_p95 = budget.budget_p95_us * (1.0 + budget.noise_tolerance_pct / 100.0);

        if metrics.mean_us <= budget.budget_mean_us && metrics.p95_us <= budget.budget_p95_us {
            BudgetEvaluationResult::Pass
        } else if metrics.mean_us <= max_allowed_mean && metrics.p95_us <= max_allowed_p95 {
            BudgetEvaluationResult::WarningWithinNoise
        } else {
            let mean_excess =
                ((metrics.mean_us - budget.budget_mean_us) / budget.budget_mean_us) * 100.0;
            BudgetEvaluationResult::RegressionDetected {
                excess_pct: mean_excess.max(0.0).round() as u32,
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheComparisonMetrics {
    pub cold_cache_duration_ms: f64,
    pub warm_cache_duration_ms: f64,
    pub speedup_factor: f64,
    pub cache_effective: bool,
}

impl CacheComparisonMetrics {
    pub fn compute(cold_ms: f64, warm_ms: f64) -> Self {
        let speedup = if warm_ms > 0.0 {
            cold_ms / warm_ms
        } else {
            1.0
        };
        Self {
            cold_cache_duration_ms: cold_ms,
            warm_cache_duration_ms: warm_ms,
            speedup_factor: speedup,
            cache_effective: speedup > 1.2, // At least 20% speedup indicates effective warm caching
        }
    }
}
