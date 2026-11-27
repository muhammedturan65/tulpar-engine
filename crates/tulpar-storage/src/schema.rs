//! SQLite Schema Versioning, Migrations, and Table Definitions (ADR-0006).

use rusqlite::{Connection, Result, Transaction};

pub const CURRENT_SCHEMA_VERSION: u32 = 3;

/// Applies all required migrations incrementally up to `CURRENT_SCHEMA_VERSION`.
/// Guarantees idempotency and safe transaction rollback on failure.
pub fn migrate(conn: &mut Connection) -> Result<()> {
    let current_version: u32 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;

    if current_version == CURRENT_SCHEMA_VERSION {
        return Ok(());
    }

    if current_version > CURRENT_SCHEMA_VERSION {
        return Err(rusqlite::Error::InvalidQuery);
    }

    // Step-by-step migrations
    if current_version < 1 {
        let tx = conn.transaction()?;
        apply_v1(&tx)?;
        tx.pragma_update(None, "user_version", 1)?;
        tx.commit()?;
    }

    if current_version < 2 {
        let tx = conn.transaction()?;
        apply_v2(&tx)?;
        tx.pragma_update(None, "user_version", 2)?;
        tx.commit()?;
    }

    if current_version < 3 {
        let tx = conn.transaction()?;
        apply_v3(&tx)?;
        tx.pragma_update(None, "user_version", 3)?;
        tx.commit()?;
    }

    Ok(())
}

fn apply_v1(tx: &Transaction) -> Result<()> {
    tx.execute_batch(
        r#"
        -- LocalStorage per partition (origin / site)
        CREATE TABLE IF NOT EXISTS local_storage (
            partition_key TEXT NOT NULL,
            origin TEXT NOT NULL,
            key TEXT NOT NULL,
            value TEXT NOT NULL,
            byte_size INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            PRIMARY KEY (partition_key, key)
        );
        CREATE INDEX IF NOT EXISTS idx_ls_origin ON local_storage(origin);

        -- SessionStorage per tab session and partition
        CREATE TABLE IF NOT EXISTS session_storage (
            session_id TEXT NOT NULL,
            partition_key TEXT NOT NULL,
            origin TEXT NOT NULL,
            key TEXT NOT NULL,
            value TEXT NOT NULL,
            byte_size INTEGER NOT NULL,
            PRIMARY KEY (session_id, partition_key, key)
        );

        -- Cookies with origin/site partitioning
        CREATE TABLE IF NOT EXISTS cookies (
            partition_key TEXT NOT NULL,
            origin TEXT NOT NULL,
            name TEXT NOT NULL,
            value TEXT NOT NULL,
            domain TEXT NOT NULL,
            path TEXT NOT NULL,
            expires_at INTEGER,
            secure INTEGER NOT NULL,
            http_only INTEGER NOT NULL,
            same_site TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            last_accessed INTEGER NOT NULL,
            PRIMARY KEY (partition_key, domain, path, name)
        );
        CREATE INDEX IF NOT EXISTS idx_cookies_origin ON cookies(origin);
        CREATE INDEX IF NOT EXISTS idx_cookies_domain ON cookies(domain);

        -- HTTP response cache
        CREATE TABLE IF NOT EXISTS http_cache (
            partition_key TEXT NOT NULL,
            origin TEXT NOT NULL,
            url TEXT NOT NULL,
            method TEXT NOT NULL,
            status INTEGER NOT NULL,
            headers TEXT NOT NULL,
            body BLOB NOT NULL,
            body_size INTEGER NOT NULL,
            response_time INTEGER NOT NULL,
            etag TEXT,
            last_modified TEXT,
            cache_control TEXT,
            last_accessed INTEGER NOT NULL,
            PRIMARY KEY (partition_key, url, method)
        );
        CREATE INDEX IF NOT EXISTS idx_cache_lru ON http_cache(last_accessed);

        -- Quota tracking table
        CREATE TABLE IF NOT EXISTS quota_usage (
            partition_key TEXT NOT NULL,
            origin TEXT NOT NULL,
            storage_type TEXT NOT NULL,
            byte_size INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            PRIMARY KEY (partition_key, storage_type)
        );
        "#,
    )?;
    Ok(())
}

fn apply_v2(tx: &Transaction) -> Result<()> {
    tx.execute_batch(
        r#"
        -- V2: Add top_level_site column for double-keyed partitioning (CHIPS / Partitioned Storage)
        ALTER TABLE local_storage ADD COLUMN top_level_site TEXT;
        ALTER TABLE session_storage ADD COLUMN top_level_site TEXT;
        ALTER TABLE cookies ADD COLUMN top_level_site TEXT;
        ALTER TABLE http_cache ADD COLUMN top_level_site TEXT;

        -- Metadata table
        CREATE TABLE IF NOT EXISTS storage_metadata (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        INSERT OR IGNORE INTO storage_metadata (key, value) VALUES ('schema_initialized_at', datetime('now'));
        "#,
    )?;
    Ok(())
}

fn apply_v3(tx: &Transaction) -> Result<()> {
    tx.execute_batch(
        r#"
        -- V3: IndexedDB and CacheStorage tables (M027)
        CREATE TABLE IF NOT EXISTS idb_databases (
            partition_key TEXT NOT NULL,
            name TEXT NOT NULL,
            version INTEGER NOT NULL,
            PRIMARY KEY (partition_key, name)
        );

        CREATE TABLE IF NOT EXISTS idb_object_stores (
            partition_key TEXT NOT NULL,
            db_name TEXT NOT NULL,
            store_name TEXT NOT NULL,
            key_path TEXT,
            auto_increment INTEGER NOT NULL,
            PRIMARY KEY (partition_key, db_name, store_name)
        );

        CREATE TABLE IF NOT EXISTS idb_indexes (
            partition_key TEXT NOT NULL,
            db_name TEXT NOT NULL,
            store_name TEXT NOT NULL,
            index_name TEXT NOT NULL,
            key_path TEXT NOT NULL,
            unique_index INTEGER NOT NULL,
            multi_entry INTEGER NOT NULL,
            PRIMARY KEY (partition_key, db_name, store_name, index_name)
        );

        CREATE TABLE IF NOT EXISTS idb_records (
            partition_key TEXT NOT NULL,
            db_name TEXT NOT NULL,
            store_name TEXT NOT NULL,
            record_key TEXT NOT NULL,
            record_value TEXT NOT NULL,
            PRIMARY KEY (partition_key, db_name, store_name, record_key)
        );
        CREATE INDEX IF NOT EXISTS idx_idb_lookup ON idb_records(partition_key, db_name, store_name);

        -- Cache API (CacheStorage)
        CREATE TABLE IF NOT EXISTS cache_namespaces (
            partition_key TEXT NOT NULL,
            cache_name TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            PRIMARY KEY (partition_key, cache_name)
        );

        CREATE TABLE IF NOT EXISTS cache_storage (
            partition_key TEXT NOT NULL,
            cache_name TEXT NOT NULL,
            request_url TEXT NOT NULL,
            status INTEGER NOT NULL,
            headers TEXT NOT NULL,
            body BLOB NOT NULL,
            updated_at INTEGER NOT NULL,
            PRIMARY KEY (partition_key, cache_name, request_url)
        );
        CREATE INDEX IF NOT EXISTS idx_cache_storage_name ON cache_storage(partition_key, cache_name);
        "#,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_schema_migration_idempotent() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();

        let v: u32 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(v, CURRENT_SCHEMA_VERSION);

        // Re-running migrate must be a no-op
        migrate(&mut conn).unwrap();
        let v2: u32 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(v2, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn test_stepwise_migration_from_v1_to_v2() {
        let mut conn = Connection::open_in_memory().unwrap();
        {
            let tx = conn.transaction().unwrap();
            apply_v1(&tx).unwrap();
            tx.pragma_update(None, "user_version", 1).unwrap();
            tx.commit().unwrap();
        }

        let v1: u32 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(v1, 1);

        // Run full migration to upgrade v1 to v2
        migrate(&mut conn).unwrap();
        let v2: u32 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(v2, CURRENT_SCHEMA_VERSION);

        // Check that top_level_site column was added
        let has_col: bool = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('local_storage') WHERE name = 'top_level_site'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
            > 0;
        assert!(has_col);
    }
}
