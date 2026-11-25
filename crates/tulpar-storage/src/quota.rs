//! Quota Management and Eviction Policy (ADR-0006).

use std::fmt;

/// Default LocalStorage quota per origin: 5 MB (HTML spec recommendation).
pub const DEFAULT_ORIGIN_STORAGE_QUOTA: usize = 5 * 1024 * 1024;

/// Default global cache & persistent storage quota: 500 MB.
pub const DEFAULT_GLOBAL_STORAGE_QUOTA: usize = 500 * 1024 * 1024;

/// Maximum safe key size: 1 KB.
pub const MAX_KEY_SIZE: usize = 1024;

/// Maximum safe single value size: 2 MB.
pub const MAX_VALUE_SIZE: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuotaError {
    KeyTooLarge { size: usize, limit: usize },
    ValueTooLarge { size: usize, limit: usize },
    OriginQuotaExceeded { requested: usize, limit: usize },
    GlobalQuotaExceeded { current: usize, limit: usize },
}

impl fmt::Display for QuotaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::KeyTooLarge { size, limit } => {
                write!(
                    f,
                    "Storage key size {} bytes exceeds limit of {} bytes",
                    size, limit
                )
            }
            Self::ValueTooLarge { size, limit } => {
                write!(
                    f,
                    "Storage value size {} bytes exceeds limit of {} bytes",
                    size, limit
                )
            }
            Self::OriginQuotaExceeded { requested, limit } => {
                write!(
                    f,
                    "QuotaExceededError: Origin storage usage {} exceeds quota of {} bytes",
                    requested, limit
                )
            }
            Self::GlobalQuotaExceeded { current, limit } => {
                write!(
                    f,
                    "Global storage quota exceeded (usage: {}, limit: {})",
                    current, limit
                )
            }
        }
    }
}

impl std::error::Error for QuotaError {}

/// Manages quota calculations and limits across partitions.
#[derive(Debug, Clone)]
pub struct QuotaManager {
    origin_storage_quota: usize,
    global_storage_quota: usize,
}

impl QuotaManager {
    pub fn new() -> Self {
        Self {
            origin_storage_quota: DEFAULT_ORIGIN_STORAGE_QUOTA,
            global_storage_quota: DEFAULT_GLOBAL_STORAGE_QUOTA,
        }
    }

    pub fn with_quotas(origin_storage_quota: usize, global_storage_quota: usize) -> Self {
        Self {
            origin_storage_quota,
            global_storage_quota,
        }
    }

    pub fn origin_storage_quota(&self) -> usize {
        self.origin_storage_quota
    }

    pub fn global_storage_quota(&self) -> usize {
        self.global_storage_quota
    }

    /// Validates key and value sizes against hostile data limits.
    pub fn validate_item_sizes(&self, key: &str, value: &str) -> Result<(), QuotaError> {
        let key_bytes = key.len();
        if key_bytes > MAX_KEY_SIZE {
            return Err(QuotaError::KeyTooLarge {
                size: key_bytes,
                limit: MAX_KEY_SIZE,
            });
        }

        let val_bytes = value.len();
        if val_bytes > MAX_VALUE_SIZE {
            return Err(QuotaError::ValueTooLarge {
                size: val_bytes,
                limit: MAX_VALUE_SIZE,
            });
        }

        Ok(())
    }

    /// Verifies that updating a key does not exceed the origin's 5MB quota.
    pub fn validate_origin_quota(
        &self,
        current_origin_bytes: usize,
        old_item_bytes: usize,
        new_item_bytes: usize,
    ) -> Result<(), QuotaError> {
        let new_total = (current_origin_bytes + new_item_bytes).saturating_sub(old_item_bytes);
        if new_total > self.origin_storage_quota {
            return Err(QuotaError::OriginQuotaExceeded {
                requested: new_total,
                limit: self.origin_storage_quota,
            });
        }
        Ok(())
    }
}

impl Default for QuotaManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quota_limits_validation() {
        let qm = QuotaManager::new();

        // Safe sizes
        assert!(qm.validate_item_sizes("username", "alice").is_ok());

        // Key too large (> 1KB)
        let huge_key = "k".repeat(1025);
        assert!(matches!(
            qm.validate_item_sizes(&huge_key, "val"),
            Err(QuotaError::KeyTooLarge { .. })
        ));

        // Value too large (> 2MB)
        let huge_val = "v".repeat(2 * 1024 * 1024 + 1);
        assert!(matches!(
            qm.validate_item_sizes("key", &huge_val),
            Err(QuotaError::ValueTooLarge { .. })
        ));
    }

    #[test]
    fn test_origin_quota_exceeded() {
        let qm = QuotaManager::with_quotas(100, 1000);
        // Current 80 bytes, replace 20 bytes with 50 bytes => 80 - 20 + 50 = 110 > 100
        let res = qm.validate_origin_quota(80, 20, 50);
        assert!(matches!(
            res,
            Err(QuotaError::OriginQuotaExceeded {
                requested: 110,
                limit: 100
            })
        ));

        // Replacing with 30 bytes => 80 - 20 + 30 = 90 <= 100 (OK)
        assert!(qm.validate_origin_quota(80, 20, 30).is_ok());
    }
}
