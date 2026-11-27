//! Tulpar Engine Origin-Partitioned Persistent Storage Subsystem (ADR-0006).

pub mod cache_api;
pub mod engine;
pub mod indexed_db;
pub mod partition;
pub mod quota;
pub mod schema;
pub mod web_storage;

pub use cache_api::{CacheEntry, CacheStorageManager};
pub use engine::{ClearDataMask, StorageEngine, StorageError};
pub use indexed_db::{IdbDatabaseInfo, IdbIndexInfo, IdbManager, IdbStoreInfo, IdbTransactionMode};
pub use partition::StoragePartitionKey;
pub use quota::{QuotaError, QuotaManager};
pub use web_storage::{LocalStorageArea, SessionStorageArea, StorageArea};
