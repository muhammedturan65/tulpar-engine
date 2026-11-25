//! Web Storage (LocalStorage and SessionStorage) Areas conforming to HTML Living Standard §11.2.

use crate::engine::{StorageEngine, StorageError};
use crate::partition::StoragePartitionKey;

/// Represents a Web Storage Area (either LocalStorage or SessionStorage).
pub trait StorageArea {
    fn length(&self) -> usize;
    fn key(&self, index: usize) -> Option<String>;
    fn get_item(&self, key: &str) -> Option<String>;
    fn set_item(&self, key: &str, value: &str) -> Result<(), StorageError>;
    fn remove_item(&self, key: &str) -> Result<(), StorageError>;
    fn clear(&self) -> Result<(), StorageError>;
    fn all_keys(&self) -> Vec<String>;
}

/// An origin/site-partitioned LocalStorage area.
#[derive(Clone)]
pub struct LocalStorageArea {
    engine: StorageEngine,
    partition: StoragePartitionKey,
}

impl LocalStorageArea {
    pub fn new(engine: StorageEngine, partition: StoragePartitionKey) -> Self {
        Self { engine, partition }
    }

    pub fn partition(&self) -> &StoragePartitionKey {
        &self.partition
    }
}

impl StorageArea for LocalStorageArea {
    fn length(&self) -> usize {
        self.engine
            .get_local_storage_len(&self.partition)
            .unwrap_or(0)
    }

    fn key(&self, index: usize) -> Option<String> {
        self.engine
            .get_local_storage_key_at(&self.partition, index)
            .unwrap_or(None)
    }

    fn get_item(&self, key: &str) -> Option<String> {
        self.engine
            .get_local_storage(&self.partition, key)
            .unwrap_or(None)
    }

    fn set_item(&self, key: &str, value: &str) -> Result<(), StorageError> {
        self.engine.set_local_storage(&self.partition, key, value)
    }

    fn remove_item(&self, key: &str) -> Result<(), StorageError> {
        self.engine.remove_local_storage(&self.partition, key)
    }

    fn clear(&self) -> Result<(), StorageError> {
        self.engine.clear_local_storage(&self.partition)
    }

    fn all_keys(&self) -> Vec<String> {
        self.engine
            .get_all_local_storage_keys(&self.partition)
            .unwrap_or_default()
    }
}

/// A tab-session and origin/site-partitioned SessionStorage area.
#[derive(Clone)]
pub struct SessionStorageArea {
    engine: StorageEngine,
    session_id: String,
    partition: StoragePartitionKey,
}

impl SessionStorageArea {
    pub fn new(
        engine: StorageEngine,
        session_id: impl Into<String>,
        partition: StoragePartitionKey,
    ) -> Self {
        Self {
            engine,
            session_id: session_id.into(),
            partition,
        }
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    pub fn partition(&self) -> &StoragePartitionKey {
        &self.partition
    }
}

impl StorageArea for SessionStorageArea {
    fn length(&self) -> usize {
        self.engine
            .get_session_storage_len(&self.session_id, &self.partition)
            .unwrap_or(0)
    }

    fn key(&self, index: usize) -> Option<String> {
        self.engine
            .get_session_storage_key_at(&self.session_id, &self.partition, index)
            .unwrap_or(None)
    }

    fn get_item(&self, key: &str) -> Option<String> {
        self.engine
            .get_session_storage(&self.session_id, &self.partition, key)
            .unwrap_or(None)
    }

    fn set_item(&self, key: &str, value: &str) -> Result<(), StorageError> {
        self.engine
            .set_session_storage(&self.session_id, &self.partition, key, value)
    }

    fn remove_item(&self, key: &str) -> Result<(), StorageError> {
        self.engine
            .remove_session_storage(&self.session_id, &self.partition, key)
    }

    fn clear(&self) -> Result<(), StorageError> {
        self.engine
            .clear_session_storage(&self.session_id, &self.partition)
    }

    fn all_keys(&self) -> Vec<String> {
        self.engine
            .get_all_session_storage_keys(&self.session_id, &self.partition)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_web_storage_area_operations() {
        let engine = StorageEngine::in_memory().unwrap();
        let part = StoragePartitionKey::for_origin("https://example.org");
        let ls = LocalStorageArea::new(engine.clone(), part.clone());

        assert_eq!(ls.length(), 0);
        assert_eq!(ls.get_item("theme"), None);

        ls.set_item("theme", "dark").unwrap();
        ls.set_item("lang", "tr").unwrap();

        assert_eq!(ls.length(), 2);
        assert_eq!(ls.get_item("theme"), Some("dark".to_string()));
        assert_eq!(ls.get_item("lang"), Some("tr".to_string()));

        let keys = ls.all_keys();
        assert_eq!(keys, vec!["lang".to_string(), "theme".to_string()]);

        ls.remove_item("theme").unwrap();
        assert_eq!(ls.length(), 1);
        assert_eq!(ls.get_item("theme"), None);

        ls.clear().unwrap();
        assert_eq!(ls.length(), 0);
    }
}
