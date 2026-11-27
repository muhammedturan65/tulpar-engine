//! SQLite-backed Cache API (CacheStorage & Cache) Implementation (ADR-0027).
//!
//! Conforms to Service Workers 1 §7 (Cache Objects) with double-keyed origin partitioning.
//! Persists Request/Response pairs across browser restarts.

use crate::engine::StorageError;
use rusqlite::{params, Connection};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheEntry {
    pub request_url: String,
    pub status: u16,
    pub headers: String, // JSON serialized key-value pairs
    pub body: Vec<u8>,
    pub updated_at: u64,
}

#[derive(Clone)]
pub struct CacheStorageManager {
    conn: Arc<Mutex<Connection>>,
}

impl CacheStorageManager {
    pub fn new(conn: Arc<Mutex<Connection>>) -> Self {
        Self { conn }
    }

    fn now_ts() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }

    /// Opens a cache namespace, creating it if it does not exist.
    pub fn open(&self, partition_key: &str, cache_name: &str) -> Result<(), StorageError> {
        let conn = self.conn.lock().unwrap();
        let ts = Self::now_ts();
        conn.execute(
            "INSERT OR IGNORE INTO cache_namespaces (partition_key, cache_name, created_at) VALUES (?1, ?2, ?3)",
            params![partition_key, cache_name, ts as i64],
        )?;
        Ok(())
    }

    /// Checks if a cache with the given name exists in the partition.
    pub fn has(&self, partition_key: &str, cache_name: &str) -> Result<bool, StorageError> {
        let conn = self.conn.lock().unwrap();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM cache_namespaces WHERE partition_key = ?1 AND cache_name = ?2",
            params![partition_key, cache_name],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    /// Deletes a cache and all stored responses within it.
    pub fn delete(&self, partition_key: &str, cache_name: &str) -> Result<bool, StorageError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM cache_storage WHERE partition_key = ?1 AND cache_name = ?2",
            params![partition_key, cache_name],
        )?;
        let ns_rows = conn.execute(
            "DELETE FROM cache_namespaces WHERE partition_key = ?1 AND cache_name = ?2",
            params![partition_key, cache_name],
        )?;
        Ok(ns_rows > 0)
    }

    /// Returns all distinct cache names in the partition.
    pub fn keys(&self, partition_key: &str) -> Result<Vec<String>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT cache_name FROM cache_namespaces WHERE partition_key = ?1 ORDER BY cache_name ASC",
        )?;
        let rows = stmt.query_map(params![partition_key], |row| row.get(0))?;

        let mut names = Vec::new();
        for r in rows {
            names.push(r?);
        }
        Ok(names)
    }

    /// Stores a response in the named cache.
    pub fn put(
        &self,
        partition_key: &str,
        cache_name: &str,
        request_url: &str,
        status: u16,
        headers: &str,
        body: &[u8],
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().unwrap();
        let ts = Self::now_ts();
        conn.execute(
            "INSERT OR IGNORE INTO cache_namespaces (partition_key, cache_name, created_at) VALUES (?1, ?2, ?3)",
            params![partition_key, cache_name, ts as i64],
        )?;
        conn.execute(
            "INSERT INTO cache_storage (partition_key, cache_name, request_url, status, headers, body, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(partition_key, cache_name, request_url)
             DO UPDATE SET status = excluded.status, headers = excluded.headers, body = excluded.body, updated_at = excluded.updated_at",
            params![partition_key, cache_name, request_url, status as i32, headers, body, ts as i64],
        )?;
        Ok(())
    }

    /// Matches a request URL in the named cache.
    pub fn match_req(
        &self,
        partition_key: &str,
        cache_name: &str,
        request_url: &str,
    ) -> Result<Option<CacheEntry>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let entry = conn
            .query_row(
                "SELECT request_url, status, headers, body, updated_at
                 FROM cache_storage
                 WHERE partition_key = ?1 AND cache_name = ?2 AND request_url = ?3",
                params![partition_key, cache_name, request_url],
                |row| {
                    Ok(CacheEntry {
                        request_url: row.get(0)?,
                        status: row.get::<_, i32>(1)? as u16,
                        headers: row.get(2)?,
                        body: row.get(3)?,
                        updated_at: row.get::<_, i64>(4)? as u64,
                    })
                },
            )
            .ok();
        Ok(entry)
    }

    /// Deletes a request URL from the named cache.
    pub fn delete_req(
        &self,
        partition_key: &str,
        cache_name: &str,
        request_url: &str,
    ) -> Result<bool, StorageError> {
        let conn = self.conn.lock().unwrap();
        let rows = conn.execute(
            "DELETE FROM cache_storage WHERE partition_key = ?1 AND cache_name = ?2 AND request_url = ?3",
            params![partition_key, cache_name, request_url],
        )?;
        Ok(rows > 0)
    }

    /// Matches a request URL across any cache within the partition.
    pub fn match_any(
        &self,
        partition_key: &str,
        request_url: &str,
    ) -> Result<Option<CacheEntry>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let entry = conn
            .query_row(
                "SELECT request_url, status, headers, body, updated_at
                 FROM cache_storage
                 WHERE partition_key = ?1 AND request_url = ?2
                 ORDER BY updated_at DESC LIMIT 1",
                params![partition_key, request_url],
                |row| {
                    Ok(CacheEntry {
                        request_url: row.get(0)?,
                        status: row.get::<_, i32>(1)? as u16,
                        headers: row.get(2)?,
                        body: row.get(3)?,
                        updated_at: row.get::<_, i64>(4)? as u64,
                    })
                },
            )
            .ok();
        Ok(entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::migrate;

    fn setup_test_cache() -> CacheStorageManager {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        CacheStorageManager::new(Arc::new(Mutex::new(conn)))
    }

    #[test]
    fn test_cache_storage_crud_and_partitioning() {
        let manager = setup_test_cache();
        let part = "https://app.example.com";
        let cache_v1 = "v1-assets";

        // 1. Put cached asset
        manager
            .put(
                part,
                cache_v1,
                "https://app.example.com/bundle.js",
                200,
                r#"{"content-type":"application/javascript"}"#,
                b"console.log('cached app');",
            )
            .unwrap();

        // 2. Has & Keys
        assert!(manager.has(part, cache_v1).unwrap());
        let keys = manager.keys(part).unwrap();
        assert_eq!(keys, vec!["v1-assets"]);

        // 3. Match
        let entry = manager
            .match_req(part, cache_v1, "https://app.example.com/bundle.js")
            .unwrap()
            .expect("Asset not found in cache");
        assert_eq!(entry.status, 200);
        assert_eq!(entry.body, b"console.log('cached app');");

        // 4. Match any
        let matched_any = manager
            .match_any(part, "https://app.example.com/bundle.js")
            .unwrap();
        assert!(matched_any.is_some());

        // 5. Delete asset
        assert!(manager
            .delete_req(part, cache_v1, "https://app.example.com/bundle.js")
            .unwrap());
        assert!(manager
            .match_req(part, cache_v1, "https://app.example.com/bundle.js")
            .unwrap()
            .is_none());

        // 6. Delete cache
        assert!(manager.delete(part, cache_v1).unwrap());
        assert!(!manager.has(part, cache_v1).unwrap());
    }
}
