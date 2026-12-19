use crate::config::{self, append_log, db_file_path};
use crate::core::calculator::{
    compute_workday_duration_ms, parse_cutoff_minutes, workday_bounds_ms, workday_of_timestamp,
};
use crate::core::monitor::detect_running_game_process;
use crate::core::reminder::check_and_trigger_reminder;
use crate::db::Database;
use crate::models::{AppSettings, LiveStatus, PunchSession, SessionSource, SessionStatus};
use crate::tray;
use chrono::Utc;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ActiveSessionRuntime {
    pub session_id: String,
    pub process_name: String,
    pub start_time: i64,
    pub last_heartbeat_ms: i64,
}

pub struct AppState {
    pub data_dir: RwLock<PathBuf>,
    pub settings: RwLock<AppSettings>,
    pub db: Mutex<Database>,
    pub active_session: Mutex<Option<ActiveSessionRuntime>>,
    /// 休眠后若进程仍卡在掉线弹窗，等待进程重新启动后再开启新会话
    pub suspended_waiting_restart: Mutex<bool>,
}

impl AppState {
    pub fn initialize() -> Result<Arc<Self>, String> {
        let data_dir = config::resolve_data_dir();
        config::ensure_data_subdirs(&data_dir)?;
        let settings = config::load_settings(&data_dir);
        let db = Database::open(&db_file_path(&data_dir))?;

        let now_ms = Utc::now().timestamp_millis();
        match db.recover_unfinished_sessions(now_ms) {
            Ok(count) if count > 0 => {
                append_log(
                    &data_dir,
                    "INFO",
                    &format!("启动自检恢复了 {count} 条异常未闭合的打卡记录"),
                );
            }
            _ => {}
        }

        Ok(Arc::new(Self {
            data_dir: RwLock::new(data_dir),
            settings: RwLock::new(settings),
            db: Mutex::new(db),
            active_session: Mutex::new(None),
            suspended_waiting_restart: Mutex::new(false),
        }))
    }

    pub fn current_data_dir(&self) -> PathBuf {
        self.data_dir
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| config::default_appdata_root())
    }

    pub fn current_settings(&self) -> AppSettings {
        self.settings.read().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn get_live_status(&self) -> LiveStatus {
        let now_ms = Utc::now().timestamp_millis();
        let settings = self.current_settings();
        let cutoff_min = parse_cutoff_minutes(&settings.data.day_cutoff_time);
        let current_wd = workday_of_timestamp(now_ms, cutoff_min);
        let (day_start, day_end) = workday_bounds_ms(current_wd, cutoff_min);

        let today_total = if let Ok(db) = self.db.lock() {
            let sessions = db
                .list_sessions_overlapping(day_start, day_end)
                .unwrap_or_default();
            compute_workday_duration_ms(&sessions, current_wd, cutoff_min, now_ms)
        } else {
            0
        };

        let active = self.active_session.lock().ok().and_then(|g| g.clone());
        match active {
            Some(rt) => LiveStatus {
                is_online: true,
                active_session_id: Some(rt.session_id),
                active_process_name: Some(rt.process_name),
                session_start_time: Some(rt.start_time),
                current_workday: current_wd.format("%Y-%m-%d").to_string(),
                today_total_duration_ms: today_total,
            },
            None => LiveStatus {
                is_online: false,
                active_session_id: None,
                active_process_name: None,
                session_start_time: None,
                current_workday: current_wd.format("%Y-%m-%d").to_string(),
                today_total_duration_ms: today_total,
            },
        }
    }

    /// 执行单次轮询滴答：检测进程启停、写入 30 秒心跳、检查工时提醒
    pub fn tick_monitor(&self, app: &AppHandle) {
        let settings = self.current_settings();
        let now_ms = Utc::now().timestamp_millis();
        let detected = detect_running_game_process(&settings.general.monitored_processes);

        // 若此前因电脑休眠结算，等待旧进程彻底关闭后再允许新会话
        if let Ok(mut waiting) = self.suspended_waiting_restart.lock() {
            if *waiting {
                if detected.is_none() {
                    *waiting = false;
                } else {
                    return;
                }
            }
        }

        let mut status_changed = false;

        if let Ok(mut active_guard) = self.active_session.lock() {
            match (&mut *active_guard, detected) {
                // Idle -> Active
                (None, Some(proc_name)) => {
                    let id = Uuid::now_v7().to_string();
                    let session = PunchSession {
                        id: id.clone(),
                        start_time: now_ms,
                        end_time: None,
                        last_seen_at: now_ms,
                        source: SessionSource::Auto,
                        status: SessionStatus::Running,
                        process_name: Some(proc_name.clone()),
                        note: String::new(),
                        created_at: now_ms,
                        updated_at: now_ms,
                    };

                    if let Ok(db) = self.db.lock() {
                        if db.insert_session(&session).is_ok() {
                            *active_guard = Some(ActiveSessionRuntime {
                                session_id: id,
                                process_name: proc_name.clone(),
                                start_time: now_ms,
                                last_heartbeat_ms: now_ms,
                            });
                            status_changed = true;
                            append_log(
                                &self.current_data_dir(),
                                "INFO",
                                &format!("检测到游戏启动 ({proc_name})，开始打卡记录"),
                            );
                        }
                    }
                }
                // Active -> Active（每 30 秒落盘心跳 + 检查工时提醒）
                (Some(rt), Some(_)) => {
                    if now_ms - rt.last_heartbeat_ms >= 30_000 {
                        if let Ok(db) = self.db.lock() {
                            let _ = db.update_heartbeat(&rt.session_id, now_ms);
                            rt.last_heartbeat_ms = now_ms;

                            // 检查工时提醒
                            let cutoff_min = parse_cutoff_minutes(&settings.data.day_cutoff_time);
                            let current_wd = workday_of_timestamp(now_ms, cutoff_min);
                            let (day_start, day_end) = workday_bounds_ms(current_wd, cutoff_min);
                            let sessions = db
                                .list_sessions_overlapping(day_start, day_end)
                                .unwrap_or_default();
                            let today_ms = compute_workday_duration_ms(
                                &sessions, current_wd, cutoff_min, now_ms,
                            );
                            check_and_trigger_reminder(
                                app,
                                &db,
                                &current_wd.format("%Y-%m-%d").to_string(),
                                today_ms,
                                settings.reminder.daily_limit_minutes,
                                now_ms,
                            );
                        }
                    }
                }
                // Active -> Idle（进程退出，闭合会话）
                (Some(rt), None) => {
                    let duration_sec = ((now_ms - rt.start_time).max(0) / 1000) as u64;
                    let session_id = rt.session_id.clone();
                    let proc_name = rt.process_name.clone();
                    *active_guard = None;
                    status_changed = true;

                    if let Ok(db) = self.db.lock() {
                        if duration_sec < settings.general.min_session_duration_sec {
                            let _ = db.hard_delete_session(&session_id);
                            append_log(
                                &self.current_data_dir(),
                                "INFO",
                                &format!(
                                    "忽略过短会话 ({proc_name}, {duration_sec}s < {}s)",
                                    settings.general.min_session_duration_sec
                                ),
                            );
                        } else {
                            let _ =
                                db.complete_session(&session_id, now_ms, SessionStatus::Completed);
                            append_log(
                                &self.current_data_dir(),
                                "INFO",
                                &format!("检测到游戏退出 ({proc_name})，本次时长 {duration_sec}s"),
                            );
                        }
                    }
                }
                (None, None) => {}
            }
        }

        let live = self.get_live_status();
        tray::refresh_tray_menu(app, &live);

        if status_changed {
            let _ = app.emit("punch://status-changed", &live);
        }
    }

    /// 系统睡眠/休眠/关机或用户主动退出软件时，立即安全结算当前活跃会话
    pub fn force_close_active_session(&self, app: Option<&AppHandle>, reason: &str) {
        let now_ms = Utc::now().timestamp_millis();
        let closed = if let Ok(mut active_guard) = self.active_session.lock() {
            active_guard.take()
        } else {
            None
        };

        if reason == "system_suspend" {
            if let Ok(mut waiting) = self.suspended_waiting_restart.lock() {
                *waiting = true;
            }
        }

        if let Some(rt) = closed {
            if let Ok(db) = self.db.lock() {
                let _ = db.complete_session(&rt.session_id, now_ms, SessionStatus::Completed);
            }
            append_log(
                &self.current_data_dir(),
                "INFO",
                &format!("因 {reason} 自动结算当前会话 ({})", rt.session_id),
            );
            if let Some(app_handle) = app {
                let live = self.get_live_status();
                tray::refresh_tray_menu(app_handle, &live);
                let _ = app_handle.emit("punch://status-changed", &live);
            }
        }
    }
}

pub fn spawn_monitor_loop(app: AppHandle, state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        loop {
            state.tick_monitor(&app);
            let interval_sec = state
                .current_settings()
                .general
                .poll_interval_sec
                .clamp(1, 60);
            tokio::time::sleep(std::time::Duration::from_secs(interval_sec)).await;
        }
    });
}
