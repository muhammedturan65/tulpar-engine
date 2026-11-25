//! Tulpar Engine Origin-Partitioned Persistent Storage Subsystem (ADR-0006).

pub mod schema;
pub mod partition;
pub mod quota;
pub mod engine;
pub mod web_storage;

pub use partition::StoragePartitionKey;
pub use quota::{QuotaManager, QuotaError};
pub use engine::{StorageEngine, StorageError, ClearDataMask};
pub use web_storage::{LocalStorageArea, SessionStorageArea, StorageArea};
