//! 综合数据连接器，负责初始化和访问本地 SQLite 数据库。

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension};

use super::{AppError, AppResult};

pub struct Database {
    connection: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> AppResult<Self> {
        let mut connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "foreign_keys", true)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        connection.pragma_update(None, "temp_store", "MEMORY")?;
        connection.pragma_update(None, "cache_size", -16000)?;
        let _ = connection.pragma_update(None, "mmap_size", 67_108_864i64);
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS local_state (
                key TEXT PRIMARY KEY NOT NULL,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS users (
                aid TEXT PRIMARY KEY NOT NULL,
                mid TEXT NOT NULL DEFAULT '',
                nickname TEXT NOT NULL DEFAULT '',
                avatar TEXT,
                is_oversea INTEGER NOT NULL DEFAULT 0,
                stoken TEXT NOT NULL DEFAULT '',
                ltoken TEXT NOT NULL DEFAULT '',
                cookie_token TEXT NOT NULL DEFAULT '',
                device_fp TEXT,
                cookie_token_updated_at INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS game_accounts (
                uid TEXT PRIMARY KEY NOT NULL,
                aid TEXT NOT NULL,
                nickname TEXT NOT NULL DEFAULT '',
                region TEXT NOT NULL DEFAULT '',
                level INTEGER NOT NULL DEFAULT 0,
                is_active INTEGER NOT NULL DEFAULT 0,
                FOREIGN KEY(aid) REFERENCES users(aid) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS gacha_archives (
                uid TEXT PRIMARY KEY NOT NULL,
                is_oversea INTEGER NOT NULL DEFAULT 0,
                last_updated INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS gacha_items (
                id TEXT NOT NULL,
                uid TEXT NOT NULL,
                gacha_type INTEGER NOT NULL,
                query_type INTEGER NOT NULL DEFAULT 0,
                item_id INTEGER NOT NULL DEFAULT 0,
                name TEXT NOT NULL DEFAULT '',
                item_type TEXT NOT NULL DEFAULT '',
                rank_type INTEGER NOT NULL DEFAULT 3,
                time TEXT NOT NULL DEFAULT '',
                PRIMARY KEY (uid, id)
            );
            CREATE INDEX IF NOT EXISTS idx_gacha_items_uid_type_id ON gacha_items(uid, query_type, id);
            CREATE INDEX IF NOT EXISTS idx_gacha_items_uid_id_int ON gacha_items(uid, CAST(id AS INTEGER), id);
            CREATE TABLE IF NOT EXISTS avatar_details (
                uid TEXT NOT NULL REFERENCES game_accounts(uid) ON DELETE CASCADE,
                avatar_id INTEGER NOT NULL,
                ordinal INTEGER NOT NULL,
                summary_json TEXT NOT NULL,
                detail_json TEXT NOT NULL,
                PRIMARY KEY (uid, avatar_id)
            );
            CREATE TABLE IF NOT EXISTS daily_notes (
                uid TEXT PRIMARY KEY NOT NULL,
                data_json TEXT NOT NULL DEFAULT '{}',
                updated_at INTEGER NOT NULL DEFAULT 0,
                FOREIGN KEY(uid) REFERENCES game_accounts(uid) ON DELETE CASCADE
            );",
        )?;
        let migration = connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let has_cookie_token_v2: bool = migration.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('users') WHERE name = 'cookie_token_v2')",
            [],
            |row| row.get(0),
        )?;
        if !has_cookie_token_v2 {
            migration.execute(
                "ALTER TABLE users ADD COLUMN cookie_token_v2 TEXT NOT NULL DEFAULT ''",
                [],
            )?;
        }
        migration.commit()?;

        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    /// 读取本地状态。键不存在时返回 `None`。
    pub fn get(&self, key: &str) -> AppResult<Option<String>> {
        self.with_connection(|connection| {
            connection
                .query_row(
                    "SELECT value FROM local_state WHERE key = ?1",
                    [key],
                    |row| row.get(0),
                )
                .optional()
        })
    }

    /// 写入本地状态。键已存在时更新它的值。
    pub fn set(&self, key: &str, value: &str) -> AppResult<()> {
        self.with_connection(|connection| {
            connection.execute(
                "INSERT INTO local_state (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [key, value],
            )?;
            Ok(())
        })
    }

    /// 删除本地状态，返回该键是否存在。
    pub fn remove(&self, key: &str) -> AppResult<bool> {
        self.with_connection(|connection| {
            let affected = connection.execute("DELETE FROM local_state WHERE key = ?1", [key])?;
            Ok(affected != 0)
        })
    }

    /// 在同一连接上执行同步操作，包括业务表查询和事务。
    pub fn with_connection<T>(
        &self,
        operation: impl FnOnce(&mut Connection) -> rusqlite::Result<T>,
    ) -> AppResult<T> {
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| AppError::internal("SQLite 连接锁已中毒"))?;
        Ok(operation(&mut connection)?)
    }
}
