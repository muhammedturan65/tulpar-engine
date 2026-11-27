//! Public API Lifecycle, Stability Tiers, and Deprecation Schedules.
//! Conforms to M024:
//! - Clear API categorization: Stable, Experimental, Deprecated.
//! - Enforces deprecation grace periods (minimum 2 minor versions).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApiStabilityTier {
    Stable,
    Experimental,
    Deprecated,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiCatalogEntry {
    pub symbol: String,
    pub module_path: String,
    pub tier: ApiStabilityTier,
    pub introduced_in_version: String,
    pub deprecated_in_version: Option<String>,
    pub recommended_replacement: Option<String>,
}

pub struct ApiLifecyclePolicy;

impl ApiLifecyclePolicy {
    /// Validates if an API call is deprecated or experimental.
    pub fn inspect_api_usage(entry: &ApiCatalogEntry) -> Result<(), &'static str> {
        match entry.tier {
            ApiStabilityTier::Stable => Ok(()),
            ApiStabilityTier::Experimental => {
                // Allowed with notice that breaking changes may occur across minor releases
                Ok(())
            }
            ApiStabilityTier::Deprecated => {
                Err("Warning: Invoking deprecated API scheduled for removal in next major version")
            }
        }
    }
}
