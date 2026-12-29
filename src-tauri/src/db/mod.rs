use crate::models::{
    CalendarRaidRecord, PunchSession, RaidCategory, RaidDuty, RaidEntryMode, RaidSession,
    RaidStatus, SessionSource, SessionStatus, TodoCycleType, TodoItem,
};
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

                CREATE TABLE IF NOT EXISTS raid_duties (
                    id              TEXT PRIMARY KEY,
                    name            TEXT NOT NULL,
                    category        TEXT NOT NULL DEFAULT 'SAVAGE',
                    status          TEXT NOT NULL DEFAULT 'PROG',
                    created_at      INTEGER NOT NULL,
                    updated_at      INTEGER NOT NULL,
                    deleted_at      INTEGER
                );

                CREATE TABLE IF NOT EXISTS raid_sessions (
                    id              TEXT PRIMARY KEY,
                    duty_id         TEXT NOT NULL,
                    entry_mode      TEXT NOT NULL DEFAULT 'RANGE',
                    workday         TEXT NOT NULL,
                    start_time      INTEGER,
                    end_time        INTEGER,
                    duration_ms     INTEGER NOT NULL,
                    note            TEXT NOT NULL DEFAULT '',
                    created_at      INTEGER NOT NULL,
                    updated_at      INTEGER NOT NULL,
                    deleted_at      INTEGER,
                    FOREIGN KEY (duty_id) REFERENCES raid_duties(id)
                );

                CREATE INDEX IF NOT EXISTS idx_raid_sessions_duty
                    ON raid_sessions (duty_id, workday)
                    WHERE deleted_at IS NULL;

                CREATE INDEX IF NOT EXISTS idx_raid_sessions_workday
                    ON raid_sessions (workday)
                    WHERE deleted_at IS NULL;

                CREATE TABLE IF NOT EXISTS todo_items (
                    id                  TEXT PRIMARY KEY,
                    title               TEXT NOT NULL,
                    cycle_type          TEXT NOT NULL DEFAULT 'DAILY',
                    note                TEXT NOT NULL DEFAULT '',
                    sort_order          INTEGER NOT NULL DEFAULT 0,
                    completed_cycle_key TEXT,
                    completed_at        INTEGER,
                    created_at          INTEGER NOT NULL,
                    updated_at          INTEGER NOT NULL,
                    deleted_at          INTEGER
                );

                CREATE INDEX IF NOT EXISTS idx_todo_items_cycle
                    ON todo_items (cycle_type, sort_order)
                    WHERE deleted_at IS NULL;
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

    /// 查找最近一条已结束的自动采集会话（用于短间隔掉线自动合并续接）
    pub fn find_latest_completed_auto_session(&self) -> Result<Option<PunchSession>, String> {
        self.conn
            .query_row(
                "SELECT id, start_time, end_time, last_seen_at, source, status,
                        process_name, note, created_at, updated_at
                 FROM punch_sessions
                 WHERE deleted_at IS NULL
                   AND source = 'AUTO'
                   AND status IN ('COMPLETED', 'RECOVERED')
                   AND end_time IS NOT NULL
                 ORDER BY end_time DESC
                 LIMIT 1",
                [],
                Self::row_to_session,
            )
            .optional()
            .map_err(|e| format!("查询最近自动打卡会话失败: {e}"))
    }

    /// 短间隔重连续接：将最近一条已结束的自动会话重新置为 RUNNING 状态
    pub fn reopen_session(&self, id: &str, now_ms: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE punch_sessions
                 SET end_time = NULL, last_seen_at = ?1, status = 'RUNNING', updated_at = ?1
                 WHERE id = ?2 AND deleted_at IS NULL",
                params![now_ms, id],
            )
            .map_err(|e| format!("续接打卡会话失败: {e}"))?;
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

    // ==================== 开荒记录（固定队）数据操作 ====================

    pub fn insert_raid_duty(&self, duty: &RaidDuty) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO raid_duties (id, name, category, status, created_at, updated_at, deleted_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL)",
                params![
                    duty.id,
                    duty.name,
                    duty.category.as_str(),
                    duty.status.as_str(),
                    duty.created_at,
                    duty.updated_at,
                ],
            )
            .map_err(|e| format!("创建副本失败: {e}"))?;
        Ok(())
    }

    pub fn update_raid_duty(
        &self,
        id: &str,
        name: &str,
        category: RaidCategory,
        status: RaidStatus,
        now_ms: i64,
    ) -> Result<RaidDuty, String> {
        let affected = self
            .conn
            .execute(
                "UPDATE raid_duties
                 SET name = ?1, category = ?2, status = ?3, updated_at = ?4
                 WHERE id = ?5 AND deleted_at IS NULL",
                params![name, category.as_str(), status.as_str(), now_ms, id],
            )
            .map_err(|e| format!("更新副本失败: {e}"))?;
        if affected == 0 {
            return Err("未找到要更新的副本".to_string());
        }
        self.get_raid_duty_by_id(id)?
            .ok_or_else(|| "更新后无法读取副本信息".to_string())
    }

    pub fn get_raid_duty_by_id(&self, id: &str) -> Result<Option<RaidDuty>, String> {
        self.conn
            .query_row(
                "SELECT id, name, category, status, created_at, updated_at
                 FROM raid_duties
                 WHERE id = ?1 AND deleted_at IS NULL",
                params![id],
                Self::row_to_raid_duty,
            )
            .optional()
            .map_err(|e| format!("查询副本失败: {e}"))
    }

    pub fn soft_delete_raid_duty(&self, id: &str, now_ms: i64) -> Result<(), String> {
        let affected = self
            .conn
            .execute(
                "UPDATE raid_duties SET deleted_at = ?1, updated_at = ?1
                 WHERE id = ?2 AND deleted_at IS NULL",
                params![now_ms, id],
            )
            .map_err(|e| format!("删除副本失败: {e}"))?;
        if affected == 0 {
            return Err("未找到要删除的副本".to_string());
        }
        self.conn
            .execute(
                "UPDATE raid_sessions SET deleted_at = ?1, updated_at = ?1
                 WHERE duty_id = ?2 AND deleted_at IS NULL",
                params![now_ms, id],
            )
            .map_err(|e| format!("清理副本关联打本记录失败: {e}"))?;
        Ok(())
    }

    pub fn list_raid_duties(&self) -> Result<Vec<RaidDuty>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, category, status, created_at, updated_at
                 FROM raid_duties
                 WHERE deleted_at IS NULL
                 ORDER BY CASE status WHEN 'PROG' THEN 0 ELSE 1 END, updated_at DESC",
            )
            .map_err(|e| format!("准备查询副本列表失败: {e}"))?;
        let rows = stmt
            .query_map([], Self::row_to_raid_duty)
            .map_err(|e| format!("查询副本列表失败: {e}"))?;
        let mut list = Vec::new();
        for row in rows {
            list.push(row.map_err(|e| format!("解析副本记录失败: {e}"))?);
        }
        Ok(list)
    }

    pub fn insert_raid_session(&self, session: &RaidSession) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO raid_sessions (
                    id, duty_id, entry_mode, workday, start_time, end_time,
                    duration_ms, note, created_at, updated_at, deleted_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL)",
                params![
                    session.id,
                    session.duty_id,
                    session.entry_mode.as_str(),
                    session.workday,
                    session.start_time,
                    session.end_time,
                    session.duration_ms,
                    session.note,
                    session.created_at,
                    session.updated_at,
                ],
            )
            .map_err(|e| format!("添加开荒记录失败: {e}"))?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_raid_session(
        &self,
        id: &str,
        duty_id: &str,
        entry_mode: RaidEntryMode,
        workday: &str,
        start_time: Option<i64>,
        end_time: Option<i64>,
        duration_ms: i64,
        note: &str,
        now_ms: i64,
    ) -> Result<RaidSession, String> {
        let affected = self
            .conn
            .execute(
                "UPDATE raid_sessions
                 SET duty_id = ?1, entry_mode = ?2, workday = ?3,
                     start_time = ?4, end_time = ?5, duration_ms = ?6,
                     note = ?7, updated_at = ?8
                 WHERE id = ?9 AND deleted_at IS NULL",
                params![
                    duty_id,
                    entry_mode.as_str(),
                    workday,
                    start_time,
                    end_time,
                    duration_ms,
                    note,
                    now_ms,
                    id,
                ],
            )
            .map_err(|e| format!("更新开荒记录失败: {e}"))?;
        if affected == 0 {
            return Err("未找到要更新的开荒记录".to_string());
        }
        self.conn
            .query_row(
                "SELECT id, duty_id, entry_mode, workday, start_time, end_time,
                        duration_ms, note, created_at, updated_at
                 FROM raid_sessions
                 WHERE id = ?1 AND deleted_at IS NULL",
                params![id],
                Self::row_to_raid_session,
            )
            .map_err(|e| format!("读取更新后的开荒记录失败: {e}"))
    }

    pub fn soft_delete_raid_session(&self, id: &str, now_ms: i64) -> Result<(), String> {
        let affected = self
            .conn
            .execute(
                "UPDATE raid_sessions SET deleted_at = ?1, updated_at = ?1
                 WHERE id = ?2 AND deleted_at IS NULL",
                params![now_ms, id],
            )
            .map_err(|e| format!("删除开荒记录失败: {e}"))?;
        if affected == 0 {
            return Err("未找到要删除的开荒记录".to_string());
        }
        Ok(())
    }

    pub fn list_all_raid_sessions(&self) -> Result<Vec<RaidSession>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT s.id, s.duty_id, s.entry_mode, s.workday, s.start_time, s.end_time,
                        s.duration_ms, s.note, s.created_at, s.updated_at
                 FROM raid_sessions s
                 INNER JOIN raid_duties d ON s.duty_id = d.id AND d.deleted_at IS NULL
                 WHERE s.deleted_at IS NULL
                 ORDER BY s.workday DESC, COALESCE(s.start_time, s.created_at) DESC",
            )
            .map_err(|e| format!("准备查询开荒记录失败: {e}"))?;
        let rows = stmt
            .query_map([], Self::row_to_raid_session)
            .map_err(|e| format!("查询开荒记录失败: {e}"))?;
        let mut list = Vec::new();
        for row in rows {
            list.push(row.map_err(|e| format!("解析开荒记录失败: {e}"))?);
        }
        Ok(list)
    }

    pub fn list_calendar_raid_records_by_month(
        &self,
        year: i32,
        month: u32,
    ) -> Result<Vec<CalendarRaidRecord>, String> {
        let prefix = format!("{year:04}-{month:02}-%");
        let mut stmt = self
            .conn
            .prepare(
                "SELECT s.id, s.duty_id, d.name, d.category, s.entry_mode, s.workday,
                        s.start_time, s.end_time, s.duration_ms, s.note
                 FROM raid_sessions s
                 INNER JOIN raid_duties d ON s.duty_id = d.id AND d.deleted_at IS NULL
                 WHERE s.deleted_at IS NULL AND s.workday LIKE ?1
                 ORDER BY s.workday ASC, COALESCE(s.start_time, s.created_at) ASC",
            )
            .map_err(|e| format!("准备查询月度开荒日历记录失败: {e}"))?;
        let rows = stmt
            .query_map(params![prefix], |row| {
                let cat_str: String = row.get(3)?;
                let mode_str: String = row.get(4)?;
                Ok(CalendarRaidRecord {
                    session_id: row.get(0)?,
                    duty_id: row.get(1)?,
                    duty_name: row.get(2)?,
                    duty_category: RaidCategory::from_db(&cat_str),
                    entry_mode: RaidEntryMode::from_db(&mode_str),
                    workday: row.get(5)?,
                    start_time: row.get(6)?,
                    end_time: row.get(7)?,
                    duration_ms: row.get(8)?,
                    note: row.get(9)?,
                })
            })
            .map_err(|e| format!("查询月度开荒日历记录失败: {e}"))?;
        let mut list = Vec::new();
        for row in rows {
            list.push(row.map_err(|e| format!("解析月度开荒日历记录失败: {e}"))?);
        }
        Ok(list)
    }

    pub fn clear_all_raid_data(&self, now_ms: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE raid_sessions SET deleted_at = ?1, updated_at = ?1 WHERE deleted_at IS NULL",
                params![now_ms],
            )
            .map_err(|e| format!("清空开荒记录失败: {e}"))?;
        self.conn
            .execute(
                "UPDATE raid_duties SET deleted_at = ?1, updated_at = ?1 WHERE deleted_at IS NULL",
                params![now_ms],
            )
            .map_err(|e| format!("清空副本列表失败: {e}"))?;
        Ok(())
    }

    fn row_to_raid_duty(row: &rusqlite::Row<'_>) -> rusqlite::Result<RaidDuty> {
        let cat_str: String = row.get(2)?;
        let status_str: String = row.get(3)?;
        Ok(RaidDuty {
            id: row.get(0)?,
            name: row.get(1)?,
            category: RaidCategory::from_db(&cat_str),
            status: RaidStatus::from_db(&status_str),
            created_at: row.get(4)?,
            updated_at: row.get(5)?,
        })
    }

    fn row_to_raid_session(row: &rusqlite::Row<'_>) -> rusqlite::Result<RaidSession> {
        let mode_str: String = row.get(2)?;
        Ok(RaidSession {
            id: row.get(0)?,
            duty_id: row.get(1)?,
            entry_mode: RaidEntryMode::from_db(&mode_str),
            workday: row.get(3)?,
            start_time: row.get(4)?,
            end_time: row.get(5)?,
            duration_ms: row.get(6)?,
            note: row.get(7)?,
            created_at: row.get(8)?,
            updated_at: row.get(9)?,
        })
    }

    // ==================== 日常/周常待办清单数据操作 ====================

    pub fn ensure_default_todos_seeded(&self, now_ms: i64) -> Result<(), String> {
        if self.get_state("todos_seeded")?.is_some() {
            return Ok(());
        }
        let existing_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM todo_items", [], |row| row.get(0))
            .unwrap_or(0);
        if existing_count == 0 {
            let defaults: &[(&str, TodoCycleType, &str)] = &[
                (
                    "每日随机任务",
                    TodoCycleType::Daily,
                    "练级 / 讨伐 / 团队 / 主随",
                ),
                ("友好部族日常", TodoCycleType::Daily, "每日 12 次受理权"),
                ("仙人微彩", TodoCycleType::Daily, "金碟游乐场每日 3 次"),
                (
                    "神典石周上限 (450)",
                    TodoCycleType::Weekly,
                    "每周二 16:00 重置",
                ),
                (
                    "零式 / 大型任务清 CD",
                    TodoCycleType::Weekly,
                    "本周副本掉落进度",
                ),
                ("天书奇谈", TodoCycleType::Weekly, "伊迪亚希尔 9 枚贴纸"),
                (
                    "老主顾交易",
                    TodoCycleType::Weekly,
                    "每周 12 次采集/制作交纳",
                ),
                (
                    "时尚品鉴",
                    TodoCycleType::Weekly,
                    "周五 16:00 开启，保底 6 万金碟币",
                ),
                ("仙人彩开奖", TodoCycleType::Weekly, "周六 20:00 开奖领奖"),
            ];
            for (idx, (title, cycle, note)) in defaults.iter().enumerate() {
                let item = TodoItem {
                    id: uuid::Uuid::now_v7().to_string(),
                    title: (*title).to_string(),
                    cycle_type: *cycle,
                    note: (*note).to_string(),
                    sort_order: idx as i32,
                    completed_cycle_key: None,
                    completed_at: None,
                    created_at: now_ms,
                    updated_at: now_ms,
                };
                self.insert_todo_item(&item)?;
            }
        }
        self.set_state("todos_seeded", "1", now_ms)?;
        Ok(())
    }

    pub fn insert_todo_item(&self, item: &TodoItem) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO todo_items (
                    id, title, cycle_type, note, sort_order,
                    completed_cycle_key, completed_at, created_at, updated_at, deleted_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL)",
                params![
                    item.id,
                    item.title,
                    item.cycle_type.as_str(),
                    item.note,
                    item.sort_order,
                    item.completed_cycle_key,
                    item.completed_at,
                    item.created_at,
                    item.updated_at,
                ],
            )
            .map_err(|e| format!("添加待办项失败: {e}"))?;
        Ok(())
    }

    pub fn next_todo_sort_order(&self, cycle_type: TodoCycleType) -> Result<i32, String> {
        let max_order: Option<i32> = self
            .conn
            .query_row(
                "SELECT MAX(sort_order) FROM todo_items WHERE cycle_type = ?1 AND deleted_at IS NULL",
                params![cycle_type.as_str()],
                |row| row.get(0),
            )
            .map_err(|e| format!("查询待办排序失败: {e}"))?;
        Ok(max_order.unwrap_or(-1) + 1)
    }

    pub fn update_todo_item(
        &self,
        id: &str,
        title: &str,
        cycle_type: TodoCycleType,
        note: &str,
        now_ms: i64,
    ) -> Result<TodoItem, String> {
        let affected = self
            .conn
            .execute(
                "UPDATE todo_items
                 SET title = ?1, cycle_type = ?2, note = ?3, updated_at = ?4
                 WHERE id = ?5 AND deleted_at IS NULL",
                params![title, cycle_type.as_str(), note, now_ms, id],
            )
            .map_err(|e| format!("更新待办项失败: {e}"))?;
        if affected == 0 {
            return Err("未找到要更新的待办项".to_string());
        }
        self.conn
            .query_row(
                "SELECT id, title, cycle_type, note, sort_order,
                        completed_cycle_key, completed_at, created_at, updated_at
                 FROM todo_items
                 WHERE id = ?1 AND deleted_at IS NULL",
                params![id],
                Self::row_to_todo_item,
            )
            .map_err(|e| format!("读取更新后的待办项失败: {e}"))
    }

    pub fn set_todo_completion(
        &self,
        id: &str,
        completed_cycle_key: Option<&str>,
        completed_at: Option<i64>,
        now_ms: i64,
    ) -> Result<(), String> {
        let affected = self
            .conn
            .execute(
                "UPDATE todo_items
                 SET completed_cycle_key = ?1, completed_at = ?2, updated_at = ?3
                 WHERE id = ?4 AND deleted_at IS NULL",
                params![completed_cycle_key, completed_at, now_ms, id],
            )
            .map_err(|e| format!("更新待办完成状态失败: {e}"))?;
        if affected == 0 {
            return Err("未找到对应的待办项".to_string());
        }
        Ok(())
    }

    pub fn reset_todo_cycle(&self, cycle_type: TodoCycleType, now_ms: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE todo_items
                 SET completed_cycle_key = NULL, completed_at = NULL, updated_at = ?1
                 WHERE cycle_type = ?2 AND deleted_at IS NULL",
                params![now_ms, cycle_type.as_str()],
            )
            .map_err(|e| format!("重置待办清单失败: {e}"))?;
        Ok(())
    }

    pub fn reorder_todo_items(&self, ordered_ids: &[String], now_ms: i64) -> Result<(), String> {
        for (idx, id) in ordered_ids.iter().enumerate() {
            self.conn
                .execute(
                    "UPDATE todo_items SET sort_order = ?1, updated_at = ?2
                     WHERE id = ?3 AND deleted_at IS NULL",
                    params![idx as i32, now_ms, id],
                )
                .map_err(|e| format!("更新待办排序失败: {e}"))?;
        }
        Ok(())
    }

    pub fn soft_delete_todo_item(&self, id: &str, now_ms: i64) -> Result<(), String> {
        let affected = self
            .conn
            .execute(
                "UPDATE todo_items SET deleted_at = ?1, updated_at = ?1
                 WHERE id = ?2 AND deleted_at IS NULL",
                params![now_ms, id],
            )
            .map_err(|e| format!("删除待办项失败: {e}"))?;
        if affected == 0 {
            return Err("未找到要删除的待办项".to_string());
        }
        Ok(())
    }

    pub fn list_all_todo_items(&self) -> Result<Vec<TodoItem>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, title, cycle_type, note, sort_order,
                        completed_cycle_key, completed_at, created_at, updated_at
                 FROM todo_items
                 WHERE deleted_at IS NULL
                 ORDER BY sort_order ASC, created_at ASC",
            )
            .map_err(|e| format!("准备查询待办清单失败: {e}"))?;
        let rows = stmt
            .query_map([], Self::row_to_todo_item)
            .map_err(|e| format!("查询待办清单失败: {e}"))?;
        let mut list = Vec::new();
        for row in rows {
            list.push(row.map_err(|e| format!("解析待办项失败: {e}"))?);
        }
        Ok(list)
    }

    pub fn clear_all_todo_items(&self, now_ms: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE todo_items SET deleted_at = ?1, updated_at = ?1 WHERE deleted_at IS NULL",
                params![now_ms],
            )
            .map_err(|e| format!("清空待办清单失败: {e}"))?;
        Ok(())
    }

    fn row_to_todo_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<TodoItem> {
        let cycle_str: String = row.get(2)?;
        Ok(TodoItem {
            id: row.get(0)?,
            title: row.get(1)?,
            cycle_type: TodoCycleType::from_db(&cycle_str),
            note: row.get(3)?,
            sort_order: row.get(4)?,
            completed_cycle_key: row.get(5)?,
            completed_at: row.get(6)?,
            created_at: row.get(7)?,
            updated_at: row.get(8)?,
        })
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
