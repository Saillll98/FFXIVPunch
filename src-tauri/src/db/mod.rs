use crate::models::{PunchSession, SessionSource, SessionStatus};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建数据库目录失败: {e}"))?;
        }
        let conn = Connection::open(path).map_err(|e| format!("打开 SQLite 数据库失败: {e}"))?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| format!("打开内存数据库失败: {e}"))?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "
                PRAGMA journal_mode = WAL;
                PRAGMA synchronous = NORMAL;
                PRAGMA foreign_keys = ON;

                CREATE TABLE IF NOT EXISTS punch_sessions (
                    id              TEXT PRIMARY KEY,
                    start_time      INTEGER NOT NULL,
                    end_time        INTEGER,
                    last_seen_at    INTEGER NOT NULL,
                    source          TEXT NOT NULL DEFAULT 'AUTO',
                    status          TEXT NOT NULL DEFAULT 'COMPLETED',
                    process_name    TEXT,
                    note            TEXT NOT NULL DEFAULT '',
                    created_at      INTEGER NOT NULL,
                    updated_at      INTEGER NOT NULL,
                    deleted_at      INTEGER
                );

                CREATE INDEX IF NOT EXISTS idx_sessions_time
                    ON punch_sessions (start_time, end_time)
                    WHERE deleted_at IS NULL;

                CREATE INDEX IF NOT EXISTS idx_sessions_status
                    ON punch_sessions (status)
                    WHERE deleted_at IS NULL;

                CREATE TABLE IF NOT EXISTS app_state (
                    key             TEXT PRIMARY KEY,
                    value           TEXT NOT NULL,
                    updated_at      INTEGER NOT NULL
                );
                ",
            )
            .map_err(|e| format!("初始化数据库结构失败: {e}"))
    }

    pub fn insert_session(&self, session: &PunchSession) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO punch_sessions (
                    id, start_time, end_time, last_seen_at,
                    source, status, process_name, note,
                    created_at, updated_at, deleted_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL)",
                params![
                    session.id,
                    session.start_time,
                    session.end_time,
                    session.last_seen_at,
                    session.source.as_str(),
                    session.status.as_str(),
                    session.process_name,
                    session.note,
                    session.created_at,
                    session.updated_at,
                ],
            )
            .map_err(|e| format!("插入打卡记录失败: {e}"))?;
        Ok(())
    }

    pub fn update_heartbeat(&self, id: &str, last_seen_at: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE punch_sessions
                 SET last_seen_at = ?1, updated_at = ?1
                 WHERE id = ?2 AND status = 'RUNNING' AND deleted_at IS NULL",
                params![last_seen_at, id],
            )
            .map_err(|e| format!("更新会话心跳失败: {e}"))?;
        Ok(())
    }

    pub fn complete_session(
        &self,
        id: &str,
        end_time: i64,
        status: SessionStatus,
    ) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE punch_sessions
                 SET end_time = ?1, last_seen_at = ?1, status = ?2, updated_at = ?1
                 WHERE id = ?3 AND deleted_at IS NULL",
                params![end_time, status.as_str(), id],
            )
            .map_err(|e| format!("闭合打卡会话失败: {e}"))?;
        Ok(())
    }

    /// 启动自检：将上次异常退出遗留的 RUNNING 会话用 last_seen_at 自动恢复闭合
    pub fn recover_unfinished_sessions(&self, now_ms: i64) -> Result<usize, String> {
        let affected = self
            .conn
            .execute(
                "UPDATE punch_sessions
                 SET end_time = CASE WHEN last_seen_at >= start_time THEN last_seen_at ELSE start_time END,
                     status = 'RECOVERED',
                     updated_at = ?1
                 WHERE status = 'RUNNING' AND deleted_at IS NULL",
                params![now_ms],
            )
            .map_err(|e| format!("恢复异常未闭合会话失败: {e}"))?;
        Ok(affected)
    }

    pub fn get_session_by_id(&self, id: &str) -> Result<Option<PunchSession>, String> {
        self.conn
            .query_row(
                "SELECT id, start_time, end_time, last_seen_at, source, status,
                        process_name, note, created_at, updated_at
                 FROM punch_sessions
                 WHERE id = ?1 AND deleted_at IS NULL",
                params![id],
                Self::row_to_session,
            )
            .optional()
            .map_err(|e| format!("查询打卡记录失败: {e}"))
    }

    pub fn update_session_fields(
        &self,
        id: &str,
        start_time: i64,
        end_time: i64,
        note: &str,
        now_ms: i64,
    ) -> Result<PunchSession, String> {
        let affected = self
            .conn
            .execute(
                "UPDATE punch_sessions
                 SET start_time = ?1,
                     end_time = ?2,
                     last_seen_at = ?2,
                     note = ?3,
                     status = CASE WHEN status = 'RUNNING' THEN 'COMPLETED' ELSE status END,
                     updated_at = ?4
                 WHERE id = ?5 AND deleted_at IS NULL",
                params![start_time, end_time, note, now_ms, id],
            )
            .map_err(|e| format!("编辑打卡记录失败: {e}"))?;
        if affected == 0 {
            return Err("未找到要编辑的打卡记录".to_string());
        }
        self.get_session_by_id(id)?
            .ok_or_else(|| "更新后无法读取记录".to_string())
    }

    pub fn soft_delete_session(&self, id: &str, now_ms: i64) -> Result<(), String> {
        let affected = self
            .conn
            .execute(
                "UPDATE punch_sessions
                 SET deleted_at = ?1, updated_at = ?1
                 WHERE id = ?2 AND deleted_at IS NULL",
                params![now_ms, id],
            )
            .map_err(|e| format!("删除打卡记录失败: {e}"))?;
        if affected == 0 {
            return Err("未找到要删除的打卡记录".to_string());
        }
        Ok(())
    }

    pub fn hard_delete_session(&self, id: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM punch_sessions WHERE id = ?1", params![id])
            .map_err(|e| format!("清理极短会话失败: {e}"))?;
        Ok(())
    }

    pub fn list_sessions_overlapping(
        &self,
        range_start_ms: i64,
        range_end_ms: i64,
    ) -> Result<Vec<PunchSession>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, start_time, end_time, last_seen_at, source, status,
                        process_name, note, created_at, updated_at
                 FROM punch_sessions
                 WHERE deleted_at IS NULL
                   AND start_time < ?2
                   AND (end_time IS NULL OR end_time > ?1)
                 ORDER BY start_time ASC",
            )
            .map_err(|e| format!("准备查询语句失败: {e}"))?;

        let rows = stmt
            .query_map(params![range_start_ms, range_end_ms], Self::row_to_session)
            .map_err(|e| format!("查询打卡区间失败: {e}"))?;

        let mut list = Vec::new();
        for row in rows {
            list.push(row.map_err(|e| format!("解析打卡记录失败: {e}"))?);
        }
        Ok(list)
    }

    pub fn list_all_sessions(&self) -> Result<Vec<PunchSession>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, start_time, end_time, last_seen_at, source, status,
                        process_name, note, created_at, updated_at
                 FROM punch_sessions
                 WHERE deleted_at IS NULL
                 ORDER BY start_time ASC",
            )
            .map_err(|e| format!("准备全量查询语句失败: {e}"))?;

        let rows = stmt
            .query_map([], Self::row_to_session)
            .map_err(|e| format!("查询全部打卡记录失败: {e}"))?;

        let mut list = Vec::new();
        for row in rows {
            list.push(row.map_err(|e| format!("解析打卡记录失败: {e}"))?);
        }
        Ok(list)
    }

    pub fn count_overlapping_sessions(
        &self,
        start_time: i64,
        end_time: i64,
        exclude_id: Option<&str>,
    ) -> Result<u32, String> {
        let count: i64 = match exclude_id {
            Some(ex_id) => self
                .conn
                .query_row(
                    "SELECT COUNT(*)
                     FROM punch_sessions
                     WHERE deleted_at IS NULL
                       AND id != ?3
                       AND start_time < ?2
                       AND (end_time IS NULL OR end_time > ?1)",
                    params![start_time, end_time, ex_id],
                    |row| row.get(0),
                )
                .map_err(|e| format!("检查重叠记录失败: {e}"))?,
            None => self
                .conn
                .query_row(
                    "SELECT COUNT(*)
                     FROM punch_sessions
                     WHERE deleted_at IS NULL
                       AND start_time < ?2
                       AND (end_time IS NULL OR end_time > ?1)",
                    params![start_time, end_time],
                    |row| row.get(0),
                )
                .map_err(|e| format!("检查重叠记录失败: {e}"))?,
        };
        Ok(count.max(0) as u32)
    }

    pub fn clear_all_sessions(&self, now_ms: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE punch_sessions SET deleted_at = ?1, updated_at = ?1 WHERE deleted_at IS NULL",
                params![now_ms],
            )
            .map_err(|e| format!("清空原有记录失败: {e}"))?;
        Ok(())
    }

    pub fn get_state(&self, key: &str) -> Result<Option<String>, String> {
        self.conn
            .query_row(
                "SELECT value FROM app_state WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("读取应用状态失败: {e}"))
    }

    pub fn set_state(&self, key: &str, value: &str, now_ms: i64) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO app_state (key, value, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
                params![key, value, now_ms],
            )
            .map_err(|e| format!("写入应用状态失败: {e}"))?;
        Ok(())
    }

    pub fn delete_state(&self, key: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM app_state WHERE key = ?1", params![key])
            .map_err(|e| format!("删除应用状态失败: {e}"))?;
        Ok(())
    }

    pub fn vacuum_into(&self, target_path: &Path) -> Result<(), String> {
        let escaped = target_path.to_string_lossy().replace('\'', "''");
        let sql = format!("VACUUM INTO '{escaped}'");
        self.conn
            .execute(&sql, [])
            .map_err(|e| format!("安全备份 SQLite 数据库失败: {e}"))?;
        Ok(())
    }

    fn row_to_session(row: &rusqlite::Row<'_>) -> rusqlite::Result<PunchSession> {
        let source_str: String = row.get(4)?;
        let status_str: String = row.get(5)?;
        Ok(PunchSession {
            id: row.get(0)?,
            start_time: row.get(1)?,
            end_time: row.get(2)?,
            last_seen_at: row.get(3)?,
            source: SessionSource::from_db(&source_str),
            status: SessionStatus::from_db(&status_str),
            process_name: row.get(6)?,
            note: row.get(7)?,
            created_at: row.get(8)?,
            updated_at: row.get(9)?,
        })
    }
}
