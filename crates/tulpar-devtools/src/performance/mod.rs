//! Performance Subsystem (M024).
//! Encompasses statistical percentiles, regression budgets, tab discarding, memory pressure, and hardware tiers.

pub mod budget;
pub mod hardware_matrix;
pub mod resource_manager;

pub use budget::{
    BudgetEvaluationResult, CacheComparisonMetrics, PercentileMetrics, PerformanceBudget,
    PerformanceBudgetEvaluator,
};
pub use hardware_matrix::{HardwareMatrixNormalizer, HardwareProfile, HardwareTier};
pub use resource_manager::{
    DiscardCandidate, MemoryPressureLevel, ProcessPriority, ProcessPriorityScheduler,
    TabDiscardState, TabDiscarder,
};
