//! Core SQLite Storage Engine with Origin Partitioning, Transactions, and Quota (ADR-0006).

use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};
use tulpar_security::{get_schemeful_site, PublicSuffixList};

use crate::cache_api::CacheStorageManager;
use crate::indexed_db::IdbManager;
use crate::partition::{split_origin, StoragePartitionKey};
use crate::quota::{QuotaError, QuotaManager};
use crate::schema::migrate;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageError {
    SqliteError(String),
    QuotaExceeded(QuotaError),
    CorruptedDatabase(String),
    InvalidPartition(String),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SqliteError(msg) => write!(f, "Storage SQLite error: {}", msg),
            Self::QuotaExceeded(err) => write!(f, "{}", err),
            Self::CorruptedDatabase(msg) => write!(f, "Corrupted SQLite database: {}", msg),
            Self::InvalidPartition(msg) => write!(f, "Invalid storage partition: {}", msg),
        }
    }
}

impl std::error::Error for StorageError {}

impl From<rusqlite::Error> for StorageError {
    fn from(err: rusqlite::Error) -> Self {
        Self::SqliteError(err.to_string())
    }
}

impl From<QuotaError> for StorageError {
    fn from(err: QuotaError) -> Self {
        Self::QuotaExceeded(err)
    }
}

/// Mask for selective data clearing per Clear-Site-Data specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClearDataMask(pub u8);

impl ClearDataMask {
    pub const COOKIES: Self = Self(0b0001);
    pub const STORAGE: Self = Self(0b0010);
    pub const CACHE: Self = Self(0b0100);
    pub const ALL: Self = Self(0b0111);

    pub fn contains(&self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl std::ops::BitOr for ClearDataMask {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

/// Represents a persistent cookie in SQLite storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredCookie {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    pub expires_at: Option<i64>,
    pub secure: bool,
    pub http_only: bool,
    pub same_site: String,
    pub created_at: i64,
    pub last_accessed: i64,
}

/// Represents a cached HTTP response in SQLite storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredCacheEntry {
    pub url: String,
    pub method: String,
    pub status: u16,
    pub headers: String,
    pub body: Vec<u8>,
    pub response_time: i64,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub cache_control: Option<String>,
}

/// Primary thread-safe storage engine wrapping an origin-partitioned SQLite database.
#[derive(Clone)]
pub struct StorageEngine {
    conn: Arc<Mutex<Connection>>,
    quota: QuotaManager,
    is_in_memory: bool,
}

impl StorageEngine {
    /// Opens or creates an SQLite storage database at the specified filesystem path.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let mut conn = Connection::open(path)?;
        Self::configure_connection(&mut conn)?;
        migrate(&mut conn)?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            quota: QuotaManager::new(),
            is_in_memory: false,
        })
    }

    /// Opens an ephemeral in-memory SQLite database for private browsing / incognito mode.
    pub fn in_memory() -> Result<Self, StorageError> {
        let mut conn = Connection::open_in_memory()?;
        Self::configure_connection(&mut conn)?;
        migrate(&mut conn)?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            quota: QuotaManager::new(),
            is_in_memory: true,
        })
    }

    pub fn with_quota_manager(mut self, quota: QuotaManager) -> Self {
        self.quota = quota;
        self
    }

    pub fn is_in_memory(&self) -> bool {
        self.is_in_memory
    }

    fn configure_connection(conn: &mut Connection) -> Result<(), StorageError> {
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA busy_timeout = 5000;
            PRAGMA foreign_keys = ON;
            "#,
        )?;
        Ok(())
    }

    /// Performs an SQLite integrity check (`PRAGMA integrity_check`).
    pub fn check_integrity(&self) -> Result<bool, StorageError> {
        let conn = self.conn.lock().unwrap();
        let result: String = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        Ok(result == "ok")
    }

    /// Returns the IndexedDB manager for this storage engine.
    pub fn indexed_db(&self) -> IdbManager {
        IdbManager::new(Arc::clone(&self.conn))
    }

    /// Returns the CacheStorage manager for this storage engine.
    pub fn cache_storage(&self) -> CacheStorageManager {
        CacheStorageManager::new(Arc::clone(&self.conn))
    }

    // ==========================================
    // LocalStorage Area
    // ==========================================

    pub fn get_local_storage(
        &self,
        partition: &StoragePartitionKey,
        key: &str,
    ) -> Result<Option<String>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        let res: Option<String> = conn
            .query_row(
                "SELECT value FROM local_storage WHERE partition_key = ?1 AND key = ?2",
                params![part_key, key],
                |row| row.get(0),
            )
            .optional()?;
        Ok(res)
    }

    pub fn set_local_storage(
        &self,
        partition: &StoragePartitionKey,
        key: &str,
        value: &str,
    ) -> Result<(), StorageError> {
        self.quota.validate_item_sizes(key, value)?;

        let mut conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        let origin = &partition.origin;
        let top_site = partition.top_level_site.as_deref();

        let tx = conn.transaction()?;

        // Get current item size if key exists
        let old_item_bytes: usize = tx
            .query_row(
                "SELECT byte_size FROM local_storage WHERE partition_key = ?1 AND key = ?2",
                params![part_key, key],
                |row| row.get::<_, i64>(0).map(|s| s as usize),
            )
            .optional()?
            .unwrap_or(0);

        // Get current total usage for this partition
        let current_usage: usize = tx
            .query_row(
                "SELECT COALESCE(SUM(byte_size), 0) FROM local_storage WHERE partition_key = ?1",
                params![part_key],
                |row| row.get::<_, i64>(0).map(|s| s as usize),
            )
            .unwrap_or(0);

        let new_item_bytes = key.len() + value.len();
        self.quota
            .validate_origin_quota(current_usage, old_item_bytes, new_item_bytes)?;

        let now = now_epoch_secs();
        tx.execute(
            r#"
            INSERT INTO local_storage (partition_key, origin, top_level_site, key, value, byte_size, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            ON CONFLICT(partition_key, key) DO UPDATE SET
                value = excluded.value,
                byte_size = excluded.byte_size,
                updated_at = excluded.updated_at
            "#,
            params![part_key, origin, top_site, key, value, new_item_bytes as i64, now],
        )?;

        tx.commit()?;
        Ok(())
    }

    pub fn remove_local_storage(
        &self,
        partition: &StoragePartitionKey,
        key: &str,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        conn.execute(
            "DELETE FROM local_storage WHERE partition_key = ?1 AND key = ?2",
            params![part_key, key],
        )?;
        Ok(())
    }

    pub fn clear_local_storage(&self, partition: &StoragePartitionKey) -> Result<(), StorageError> {
        let conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        conn.execute(
            "DELETE FROM local_storage WHERE partition_key = ?1",
            params![part_key],
        )?;
        Ok(())
    }

    pub fn get_local_storage_len(
        &self,
        partition: &StoragePartitionKey,
    ) -> Result<usize, StorageError> {
        let conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM local_storage WHERE partition_key = ?1",
            params![part_key],
            |row| row.get(0),
        )?;
        Ok(count as usize)
    }

    pub fn get_local_storage_key_at(
        &self,
        partition: &StoragePartitionKey,
        index: usize,
    ) -> Result<Option<String>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        let res: Option<String> = conn
            .query_row(
                "SELECT key FROM local_storage WHERE partition_key = ?1 ORDER BY key ASC LIMIT 1 OFFSET ?2",
                params![part_key, index as i64],
                |row| row.get(0),
            )
            .optional()?;
        Ok(res)
    }

    pub fn get_all_local_storage_keys(
        &self,
        partition: &StoragePartitionKey,
    ) -> Result<Vec<String>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        let mut stmt = conn
            .prepare("SELECT key FROM local_storage WHERE partition_key = ?1 ORDER BY key ASC")?;
        let rows = stmt.query_map(params![part_key], |row| row.get(0))?;
        let mut keys = Vec::new();
        for k in rows {
            keys.push(k?);
        }
        Ok(keys)
    }

    // ==========================================
    // SessionStorage Area
    // ==========================================

    pub fn get_session_storage(
        &self,
        session_id: &str,
        partition: &StoragePartitionKey,
        key: &str,
    ) -> Result<Option<String>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        let res: Option<String> = conn
            .query_row(
                "SELECT value FROM session_storage WHERE session_id = ?1 AND partition_key = ?2 AND key = ?3",
                params![session_id, part_key, key],
                |row| row.get(0),
            )
            .optional()?;
        Ok(res)
    }

    pub fn set_session_storage(
        &self,
        session_id: &str,
        partition: &StoragePartitionKey,
        key: &str,
        value: &str,
    ) -> Result<(), StorageError> {
        self.quota.validate_item_sizes(key, value)?;

        let mut conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();

        let tx = conn.transaction()?;

        let old_item_bytes: usize = tx
            .query_row(
                "SELECT byte_size FROM session_storage WHERE session_id = ?1 AND partition_key = ?2 AND key = ?3",
                params![session_id, part_key, key],
                |row| row.get::<_, i64>(0).map(|s| s as usize),
            )
            .optional()?
            .unwrap_or(0);

        let current_usage: usize = tx
            .query_row(
                "SELECT COALESCE(SUM(byte_size), 0) FROM session_storage WHERE session_id = ?1 AND partition_key = ?2",
                params![session_id, part_key],
                |row| row.get::<_, i64>(0).map(|s| s as usize),
            )
            .unwrap_or(0);

        let new_item_bytes = key.len() + value.len();
        self.quota
            .validate_origin_quota(current_usage, old_item_bytes, new_item_bytes)?;

        let top_site = partition.top_level_site.as_deref();
        tx.execute(
            r#"
            INSERT INTO session_storage (session_id, partition_key, origin, top_level_site, key, value, byte_size)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            ON CONFLICT(session_id, partition_key, key) DO UPDATE SET
                value = excluded.value,
                byte_size = excluded.byte_size
            "#,
            params![
                session_id,
                part_key,
                partition.origin,
                top_site,
                key,
                value,
                new_item_bytes as i64
            ],
        )?;

        tx.commit()?;
        Ok(())
    }

    pub fn remove_session_storage(
        &self,
        session_id: &str,
        partition: &StoragePartitionKey,
        key: &str,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        conn.execute(
            "DELETE FROM session_storage WHERE session_id = ?1 AND partition_key = ?2 AND key = ?3",
            params![session_id, part_key, key],
        )?;
        Ok(())
    }

    pub fn clear_session_storage(
        &self,
        session_id: &str,
        partition: &StoragePartitionKey,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        conn.execute(
            "DELETE FROM session_storage WHERE session_id = ?1 AND partition_key = ?2",
            params![session_id, part_key],
        )?;
        Ok(())
    }

    pub fn get_session_storage_len(
        &self,
        session_id: &str,
        partition: &StoragePartitionKey,
    ) -> Result<usize, StorageError> {
        let conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM session_storage WHERE session_id = ?1 AND partition_key = ?2",
            params![session_id, part_key],
            |row| row.get(0),
        )?;
        Ok(count as usize)
    }

    pub fn get_session_storage_key_at(
        &self,
        session_id: &str,
        partition: &StoragePartitionKey,
        index: usize,
    ) -> Result<Option<String>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        let res: Option<String> = conn
            .query_row(
                "SELECT key FROM session_storage WHERE session_id = ?1 AND partition_key = ?2 ORDER BY key ASC LIMIT 1 OFFSET ?3",
                params![session_id, part_key, index as i64],
                |row| row.get(0),
            )
            .optional()?;
        Ok(res)
    }

    pub fn get_all_session_storage_keys(
        &self,
        session_id: &str,
        partition: &StoragePartitionKey,
    ) -> Result<Vec<String>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        let mut stmt = conn.prepare(
            "SELECT key FROM session_storage WHERE session_id = ?1 AND partition_key = ?2 ORDER BY key ASC",
        )?;
        let rows = stmt.query_map(params![session_id, part_key], |row| row.get(0))?;
        let mut keys = Vec::new();
        for k in rows {
            keys.push(k?);
        }
        Ok(keys)
    }

    // ==========================================
    // Cookies Area
    // ==========================================

    pub fn save_cookie(
        &self,
        partition: &StoragePartitionKey,
        cookie: &StoredCookie,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        let top_site = partition.top_level_site.as_deref();

        conn.execute(
            r#"
            INSERT INTO cookies (
                partition_key, origin, top_level_site, name, value, domain, path,
                expires_at, secure, http_only, same_site, created_at, last_accessed
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
            ON CONFLICT(partition_key, domain, path, name) DO UPDATE SET
                value = excluded.value,
                expires_at = excluded.expires_at,
                secure = excluded.secure,
                http_only = excluded.http_only,
                same_site = excluded.same_site,
                last_accessed = excluded.last_accessed
            "#,
            params![
                part_key,
                partition.origin,
                top_site,
                cookie.name,
                cookie.value,
                cookie.domain,
                cookie.path,
                cookie.expires_at,
                cookie.secure as i64,
                cookie.http_only as i64,
                cookie.same_site,
                cookie.created_at,
                cookie.last_accessed
            ],
        )?;
        Ok(())
    }

    pub fn get_cookies(
        &self,
        partition: &StoragePartitionKey,
    ) -> Result<Vec<StoredCookie>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        let mut stmt = conn.prepare(
            r#"
            SELECT name, value, domain, path, expires_at, secure, http_only, same_site, created_at, last_accessed
            FROM cookies WHERE partition_key = ?1
            "#,
        )?;

        let rows = stmt.query_map(params![part_key], |row| {
            Ok(StoredCookie {
                name: row.get(0)?,
                value: row.get(1)?,
                domain: row.get(2)?,
                path: row.get(3)?,
                expires_at: row.get(4)?,
                secure: row.get::<_, i64>(5)? != 0,
                http_only: row.get::<_, i64>(6)? != 0,
                same_site: row.get(7)?,
                created_at: row.get(8)?,
                last_accessed: row.get(9)?,
            })
        })?;

        let mut list = Vec::new();
        for c in rows {
            list.push(c?);
        }
        Ok(list)
    }

    pub fn delete_cookie(
        &self,
        partition: &StoragePartitionKey,
        domain: &str,
        path: &str,
        name: &str,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        conn.execute(
            "DELETE FROM cookies WHERE partition_key = ?1 AND domain = ?2 AND path = ?3 AND name = ?4",
            params![part_key, domain, path, name],
        )?;
        Ok(())
    }

    pub fn clear_expired_cookies(&self, now: i64) -> Result<usize, StorageError> {
        let conn = self.conn.lock().unwrap();
        let deleted = conn.execute(
            "DELETE FROM cookies WHERE expires_at IS NOT NULL AND expires_at < ?1",
            params![now],
        )?;
        Ok(deleted)
    }

    // ==========================================
    // HTTP Cache Area
    // ==========================================

    pub fn put_cache_entry(
        &self,
        partition: &StoragePartitionKey,
        entry: &StoredCacheEntry,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        let top_site = partition.top_level_site.as_deref();
        let now = now_epoch_secs();
        let body_size = entry.body.len() as i64;

        conn.execute(
            r#"
            INSERT INTO http_cache (
                partition_key, origin, top_level_site, url, method, status, headers, body,
                body_size, response_time, etag, last_modified, cache_control, last_accessed
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
            ON CONFLICT(partition_key, url, method) DO UPDATE SET
                status = excluded.status,
                headers = excluded.headers,
                body = excluded.body,
                body_size = excluded.body_size,
                response_time = excluded.response_time,
                etag = excluded.etag,
                last_modified = excluded.last_modified,
                cache_control = excluded.cache_control,
                last_accessed = excluded.last_accessed
            "#,
            params![
                part_key,
                partition.origin,
                top_site,
                entry.url,
                entry.method,
                entry.status as i64,
                entry.headers,
                entry.body,
                body_size,
                entry.response_time,
                entry.etag,
                entry.last_modified,
                entry.cache_control,
                now
            ],
        )?;
        Ok(())
    }

    pub fn get_cache_entry(
        &self,
        partition: &StoragePartitionKey,
        url: &str,
        method: &str,
    ) -> Result<Option<StoredCacheEntry>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let part_key = partition.as_storage_key();
        let res: Option<StoredCacheEntry> = conn
            .query_row(
                r#"
                SELECT url, method, status, headers, body, response_time, etag, last_modified, cache_control
                FROM http_cache WHERE partition_key = ?1 AND url = ?2 AND method = ?3
                "#,
                params![part_key, url, method],
                |row| {
                    Ok(StoredCacheEntry {
                        url: row.get(0)?,
                        method: row.get(1)?,
                        status: row.get::<_, i64>(2)? as u16,
                        headers: row.get(3)?,
                        body: row.get(4)?,
                        response_time: row.get(5)?,
                        etag: row.get(6)?,
                        last_modified: row.get(7)?,
                        cache_control: row.get(8)?,
                    })
                },
            )
            .optional()?;

        if res.is_some() {
            // Update last_accessed for LRU eviction
            let now = now_epoch_secs();
            let _ = conn.execute(
                "UPDATE http_cache SET last_accessed = ?1 WHERE partition_key = ?2 AND url = ?3 AND method = ?4",
                params![now, part_key, url, method],
            );
        }

        Ok(res)
    }

    /// Evicts the least recently accessed cache entries until the specified bytes have been freed.
    pub fn evict_lru_cache(&self, bytes_to_free: usize) -> Result<usize, StorageError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;

        let mut stmt =
            tx.prepare("SELECT rowid, body_size FROM http_cache ORDER BY last_accessed ASC")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)? as usize))
        })?;

        let mut freed = 0;
        let mut rowids_to_delete = Vec::new();
        for item in rows {
            let (rowid, size) = item?;
            rowids_to_delete.push(rowid);
            freed += size;
            if freed >= bytes_to_free {
                break;
            }
        }
        drop(stmt);

        for rowid in rowids_to_delete {
            tx.execute("DELETE FROM http_cache WHERE rowid = ?1", params![rowid])?;
        }

        tx.commit()?;
        Ok(freed)
    }

    // ==========================================
    // Clear Site Data & Deletion (W3C Clear-Site-Data)
    // ==========================================

    pub fn clear_origin_data(&self, origin: &str, mask: ClearDataMask) -> Result<(), StorageError> {
        let conn = self.conn.lock().unwrap();
        let orig_clean = origin.to_lowercase();

        if mask.contains(ClearDataMask::STORAGE) {
            conn.execute(
                "DELETE FROM local_storage WHERE origin = ?1",
                params![orig_clean],
            )?;
            conn.execute(
                "DELETE FROM session_storage WHERE origin = ?1",
                params![orig_clean],
            )?;
        }
        if mask.contains(ClearDataMask::COOKIES) {
            conn.execute("DELETE FROM cookies WHERE origin = ?1", params![orig_clean])?;
        }
        if mask.contains(ClearDataMask::CACHE) {
            conn.execute(
                "DELETE FROM http_cache WHERE origin = ?1",
                params![orig_clean],
            )?;
        }
        Ok(())
    }

    pub fn clear_site_data(
        &self,
        target_site: &str,
        psl: &PublicSuffixList,
        mask: ClearDataMask,
    ) -> Result<(), StorageError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;

        // Helper to purge records where either origin matches target_site OR top_level_site matches target_site
        let purge_matching_site = |table: &str| -> Result<(), StorageError> {
            let mut stmt = tx.prepare(&format!(
                "SELECT rowid, origin, top_level_site FROM {}",
                table
            ))?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            })?;
            let mut rowids_to_del = Vec::new();
            for item in rows {
                let (rowid, o, top_site) = item?;
                let (scheme, host) = split_origin(&o);
                let origin_site = get_schemeful_site(psl, scheme, host);
                let top_matches = top_site
                    .as_deref()
                    .map(|s| {
                        let (s_scheme, s_host) = split_origin(s);
                        get_schemeful_site(psl, s_scheme, s_host) == target_site
                    })
                    .unwrap_or(false);

                if origin_site == target_site || top_matches {
                    rowids_to_del.push(rowid);
                }
            }
            drop(stmt);
            for rid in rowids_to_del {
                tx.execute(
                    &format!("DELETE FROM {} WHERE rowid = ?1", table),
                    params![rid],
                )?;
            }
            Ok(())
        };

        if mask.contains(ClearDataMask::STORAGE) {
            purge_matching_site("local_storage")?;
            purge_matching_site("session_storage")?;
        }
        if mask.contains(ClearDataMask::COOKIES) {
            purge_matching_site("cookies")?;
        }
        if mask.contains(ClearDataMask::CACHE) {
            purge_matching_site("http_cache")?;
        }

        tx.commit()?;
        Ok(())
    }

    pub fn clear_all_data(&self, mask: ClearDataMask) -> Result<(), StorageError> {
        let conn = self.conn.lock().unwrap();
        if mask.contains(ClearDataMask::STORAGE) {
            conn.execute("DELETE FROM local_storage", [])?;
            conn.execute("DELETE FROM session_storage", [])?;
        }
        if mask.contains(ClearDataMask::COOKIES) {
            conn.execute("DELETE FROM cookies", [])?;
        }
        if mask.contains(ClearDataMask::CACHE) {
            conn.execute("DELETE FROM http_cache", [])?;
        }
        Ok(())
    }
}

fn now_epoch_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_storage_engine_in_memory_and_integrity() {
        let engine = StorageEngine::in_memory().unwrap();
        assert!(engine.is_in_memory());
        assert!(engine.check_integrity().unwrap());
    }

    #[test]
    fn test_local_storage_origin_partition_isolation() {
        let engine = StorageEngine::in_memory().unwrap();

        let part_a = StoragePartitionKey::for_origin("https://site-a.com");
        let part_b = StoragePartitionKey::for_origin("https://site-b.com");

        engine.set_local_storage(&part_a, "user", "Alice").unwrap();
        engine.set_local_storage(&part_b, "user", "Bob").unwrap();

        assert_eq!(
            engine.get_local_storage(&part_a, "user").unwrap(),
            Some("Alice".to_string())
        );
        assert_eq!(
            engine.get_local_storage(&part_b, "user").unwrap(),
            Some("Bob".to_string())
        );

        // Clear site A must not affect site B
        engine.clear_local_storage(&part_a).unwrap();
        assert_eq!(engine.get_local_storage(&part_a, "user").unwrap(), None);
        assert_eq!(
            engine.get_local_storage(&part_b, "user").unwrap(),
            Some("Bob".to_string())
        );
    }

    #[test]
    fn test_clear_site_data_by_schemeful_site() {
        let engine = StorageEngine::in_memory().unwrap();
        let psl = PublicSuffixList::default();

        let pk1 = StoragePartitionKey::for_origin("https://shop.example.co.uk");
        let pk2 = StoragePartitionKey::for_origin("https://pay.example.co.uk");
        let pk_other = StoragePartitionKey::for_origin("https://other.com");

        engine.set_local_storage(&pk1, "k1", "v1").unwrap();
        engine.set_local_storage(&pk2, "k2", "v2").unwrap();
        engine.set_local_storage(&pk_other, "k3", "v3").unwrap();

        // Clear all data for site "https://example.co.uk"
        engine
            .clear_site_data("https://example.co.uk", &psl, ClearDataMask::ALL)
            .unwrap();

        assert_eq!(engine.get_local_storage(&pk1, "k1").unwrap(), None);
        assert_eq!(engine.get_local_storage(&pk2, "k2").unwrap(), None);
        assert_eq!(
            engine.get_local_storage(&pk_other, "k3").unwrap(),
            Some("v3".to_string())
        );
    }
}
