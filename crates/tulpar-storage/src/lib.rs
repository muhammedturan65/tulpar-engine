//! Tulpar Engine Origin-Partitioned Persistent Storage Subsystem (ADR-0006).

pub mod engine;
pub mod partition;
pub mod quota;
pub mod schema;
pub mod web_storage;

pub use engine::{ClearDataMask, StorageEngine, StorageError};
pub use partition::StoragePartitionKey;
pub use quota::{QuotaError, QuotaManager};
pub use web_storage::{LocalStorageArea, SessionStorageArea, StorageArea};
