//! SQLite-backed IndexedDB Engine with Transactions, Versioning, and Quota (ADR-0027).
//!
//! Provides ACID storage for W3C Indexed Database API 3.0.
//! Supports object stores, secondary indexes, key-value records, versionchange transactions,
//! and partition isolation.

use crate::engine::StorageError;
use rusqlite::{params, Connection};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdbTransactionMode {
    ReadOnly,
    ReadWrite,
    VersionChange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdbDatabaseInfo {
    pub name: String,
    pub version: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdbStoreInfo {
    pub name: String,
    pub key_path: Option<String>,
    pub auto_increment: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdbIndexInfo {
    pub name: String,
    pub key_path: String,
    pub unique: bool,
    pub multi_entry: bool,
}

/// Core IndexedDB manager managing persistent SQLite records per partition.
#[derive(Clone)]
pub struct IdbManager {
    conn: Arc<Mutex<Connection>>,
}

impl IdbManager {
    pub fn new(conn: Arc<Mutex<Connection>>) -> Self {
        Self { conn }
    }

    /// Opens or creates an IndexedDB database for the given partition and requests a target version.
    /// If target version > current version, signals that a versionchange transaction is required.
    pub fn open_db(
        &self,
        partition_key: &str,
        db_name: &str,
        requested_version: Option<u64>,
    ) -> Result<(IdbDatabaseInfo, bool), StorageError> {
        let conn = self.conn.lock().unwrap();

        let existing_version: Option<u64> = conn
            .query_row(
                "SELECT version FROM idb_databases WHERE partition_key = ?1 AND name = ?2",
                params![partition_key, db_name],
                |row| row.get(0),
            )
            .ok();

        match (existing_version, requested_version) {
            (None, None) => {
                // New database with default version 1
                conn.execute(
                    "INSERT INTO idb_databases (partition_key, name, version) VALUES (?1, ?2, 1)",
                    params![partition_key, db_name],
                )?;
                Ok((
                    IdbDatabaseInfo {
                        name: db_name.to_string(),
                        version: 1,
                    },
                    true, // is upgradeneeded
                ))
            }
            (None, Some(req_ver)) => {
                if req_ver == 0 {
                    return Err(StorageError::SqliteError(
                        "VersionError: Version 0 is invalid".into(),
                    ));
                }
                conn.execute(
                    "INSERT INTO idb_databases (partition_key, name, version) VALUES (?1, ?2, ?3)",
                    params![partition_key, db_name, req_ver],
                )?;
                Ok((
                    IdbDatabaseInfo {
                        name: db_name.to_string(),
                        version: req_ver,
                    },
                    true,
                ))
            }
            (Some(cur_ver), None) => Ok((
                IdbDatabaseInfo {
                    name: db_name.to_string(),
                    version: cur_ver,
                },
                false,
            )),
            (Some(cur_ver), Some(req_ver)) => {
                if req_ver < cur_ver {
                    return Err(StorageError::SqliteError(format!(
                        "VersionError: Requested version {} is lower than existing version {}",
                        req_ver, cur_ver
                    )));
                }
                let upgradeneeded = req_ver > cur_ver;
                if upgradeneeded {
                    conn.execute(
                        "UPDATE idb_databases SET version = ?1 WHERE partition_key = ?2 AND name = ?3",
                        params![req_ver, partition_key, db_name],
                    )?;
                }
                Ok((
                    IdbDatabaseInfo {
                        name: db_name.to_string(),
                        version: req_ver,
                    },
                    upgradeneeded,
                ))
            }
        }
    }

    /// Deletes an entire database and all associated stores, indexes, and records.
    pub fn delete_db(&self, partition_key: &str, db_name: &str) -> Result<(), StorageError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM idb_records WHERE partition_key = ?1 AND db_name = ?2",
            params![partition_key, db_name],
        )?;
        conn.execute(
            "DELETE FROM idb_indexes WHERE partition_key = ?1 AND db_name = ?2",
            params![partition_key, db_name],
        )?;
        conn.execute(
            "DELETE FROM idb_object_stores WHERE partition_key = ?1 AND db_name = ?2",
            params![partition_key, db_name],
        )?;
        conn.execute(
            "DELETE FROM idb_databases WHERE partition_key = ?1 AND name = ?2",
            params![partition_key, db_name],
        )?;
        Ok(())
    }

    /// Creates a new object store within the database (must be within versionchange).
    pub fn create_object_store(
        &self,
        partition_key: &str,
        db_name: &str,
        store_name: &str,
        key_path: Option<&str>,
        auto_increment: bool,
    ) -> Result<IdbStoreInfo, StorageError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO idb_object_stores (partition_key, db_name, store_name, key_path, auto_increment)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![partition_key, db_name, store_name, key_path, auto_increment as i32],
        )?;

        Ok(IdbStoreInfo {
            name: store_name.to_string(),
            key_path: key_path.map(String::from),
            auto_increment,
        })
    }

    /// Deletes an object store and its records.
    pub fn delete_object_store(
        &self,
        partition_key: &str,
        db_name: &str,
        store_name: &str,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM idb_records WHERE partition_key = ?1 AND db_name = ?2 AND store_name = ?3",
            params![partition_key, db_name, store_name],
        )?;
        conn.execute(
            "DELETE FROM idb_indexes WHERE partition_key = ?1 AND db_name = ?2 AND store_name = ?3",
            params![partition_key, db_name, store_name],
        )?;
        conn.execute(
            "DELETE FROM idb_object_stores WHERE partition_key = ?1 AND db_name = ?2 AND store_name = ?3",
            params![partition_key, db_name, store_name],
        )?;
        Ok(())
    }

    /// Creates an index on an object store.
    #[allow(clippy::too_many_arguments)]
    pub fn create_index(
        &self,
        partition_key: &str,
        db_name: &str,
        store_name: &str,
        index_name: &str,
        key_path: &str,
        unique: bool,
        multi_entry: bool,
    ) -> Result<IdbIndexInfo, StorageError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO idb_indexes (partition_key, db_name, store_name, index_name, key_path, unique_index, multi_entry)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                partition_key,
                db_name,
                store_name,
                index_name,
                key_path,
                unique as i32,
                multi_entry as i32
            ],
        )?;

        Ok(IdbIndexInfo {
            name: index_name.to_string(),
            key_path: key_path.to_string(),
            unique,
            multi_entry,
        })
    }

    /// Puts a record into an object store.
    pub fn put(
        &self,
        partition_key: &str,
        db_name: &str,
        store_name: &str,
        record_key: &str,
        record_value: &str,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO idb_records (partition_key, db_name, store_name, record_key, record_value)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(partition_key, db_name, store_name, record_key)
             DO UPDATE SET record_value = excluded.record_value",
            params![partition_key, db_name, store_name, record_key, record_value],
        )?;
        Ok(())
    }

    /// Gets a record by key from an object store.
    pub fn get(
        &self,
        partition_key: &str,
        db_name: &str,
        store_name: &str,
        record_key: &str,
    ) -> Result<Option<String>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let val: Option<String> = conn
            .query_row(
                "SELECT record_value FROM idb_records
                 WHERE partition_key = ?1 AND db_name = ?2 AND store_name = ?3 AND record_key = ?4",
                params![partition_key, db_name, store_name, record_key],
                |row| row.get(0),
            )
            .ok();
        Ok(val)
    }

    /// Deletes a record by key. Returns true if record existed and was deleted.
    pub fn delete(
        &self,
        partition_key: &str,
        db_name: &str,
        store_name: &str,
        record_key: &str,
    ) -> Result<bool, StorageError> {
        let conn = self.conn.lock().unwrap();
        let rows = conn.execute(
            "DELETE FROM idb_records
             WHERE partition_key = ?1 AND db_name = ?2 AND store_name = ?3 AND record_key = ?4",
            params![partition_key, db_name, store_name, record_key],
        )?;
        Ok(rows > 0)
    }

    /// Clears all records from an object store.
    pub fn clear(
        &self,
        partition_key: &str,
        db_name: &str,
        store_name: &str,
    ) -> Result<usize, StorageError> {
        let conn = self.conn.lock().unwrap();
        let rows = conn.execute(
            "DELETE FROM idb_records
             WHERE partition_key = ?1 AND db_name = ?2 AND store_name = ?3",
            params![partition_key, db_name, store_name],
        )?;
        Ok(rows)
    }

    /// Counts records in an object store.
    pub fn count(
        &self,
        partition_key: &str,
        db_name: &str,
        store_name: &str,
    ) -> Result<usize, StorageError> {
        let conn = self.conn.lock().unwrap();
        let c: usize = conn.query_row(
            "SELECT COUNT(*) FROM idb_records
             WHERE partition_key = ?1 AND db_name = ?2 AND store_name = ?3",
            params![partition_key, db_name, store_name],
            |row| row.get(0),
        )?;
        Ok(c)
    }

    /// Returns all (key, value) pairs in an object store in key order.
    pub fn get_all(
        &self,
        partition_key: &str,
        db_name: &str,
        store_name: &str,
    ) -> Result<Vec<(String, String)>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT record_key, record_value FROM idb_records
             WHERE partition_key = ?1 AND db_name = ?2 AND store_name = ?3
             ORDER BY record_key ASC",
        )?;
        let rows = stmt.query_map(params![partition_key, db_name, store_name], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;

        let mut results = Vec::new();
        for r in rows {
            results.push(r?);
        }
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::migrate;

    fn setup_test_idb() -> IdbManager {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        IdbManager::new(Arc::new(Mutex::new(conn)))
    }

    #[test]
    fn test_indexed_db_lifecycle_and_crud() {
        let idb = setup_test_idb();
        let part = "https://example.com";

        // 1. Open database (triggers versionchange)
        let (db_info, upgradeneeded) = idb.open_db(part, "test_db", Some(1)).unwrap();
        assert_eq!(db_info.name, "test_db");
        assert_eq!(db_info.version, 1);
        assert!(upgradeneeded);

        // 2. Create object store & index
        idb.create_object_store(part, "test_db", "users", Some("id"), false)
            .unwrap();
        idb.create_index(part, "test_db", "users", "by_email", "email", true, false)
            .unwrap();

        // 3. Put records
        idb.put(
            part,
            "test_db",
            "users",
            "user:1",
            r#"{"id":1,"name":"Alice"}"#,
        )
        .unwrap();
        idb.put(
            part,
            "test_db",
            "users",
            "user:2",
            r#"{"id":2,"name":"Bob"}"#,
        )
        .unwrap();

        assert_eq!(idb.count(part, "test_db", "users").unwrap(), 2);

        // 4. Get record
        let val1 = idb.get(part, "test_db", "users", "user:1").unwrap();
        assert!(val1.unwrap().contains("Alice"));

        // 5. Update record
        idb.put(
            part,
            "test_db",
            "users",
            "user:1",
            r#"{"id":1,"name":"Alice Cooper"}"#,
        )
        .unwrap();
        let val1_up = idb.get(part, "test_db", "users", "user:1").unwrap();
        assert!(val1_up.unwrap().contains("Alice Cooper"));

        // 6. Delete record
        assert!(idb.delete(part, "test_db", "users", "user:2").unwrap());
        assert_eq!(idb.count(part, "test_db", "users").unwrap(), 1);

        // 7. Clear store
        assert_eq!(idb.clear(part, "test_db", "users").unwrap(), 1);
        assert_eq!(idb.count(part, "test_db", "users").unwrap(), 0);

        // 8. Delete database
        idb.delete_db(part, "test_db").unwrap();
        let (_, upgraded_again) = idb.open_db(part, "test_db", Some(1)).unwrap();
        assert!(upgraded_again);
    }
}
