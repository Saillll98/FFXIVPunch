use crate::config;
use crate::core::calculator::{
    compute_month_overview, compute_workday_duration_ms, month_bounds_ms, parse_cutoff_minutes,
    workday_bounds_ms, workday_of_timestamp,
};
use crate::core::reminder::{self, STATE_KEY_LAST_REMINDED_WORKDAY};
use crate::core::state_machine::AppState;
use crate::io;
use crate::models::{
    AppRuntimeInfo, AppSettings, AssetDataResponse, ImportPreview, ImportResult, LiveStatus,
    MonthOverview, PunchSession, SessionMutationResult, SessionSource, SessionStatus,
    UpdateCheckResult, APP_VERSION, REPO_NAME, REPO_OWNER,
};
use crate::tray;
use chrono::Utc;
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;
use uuid::Uuid;

#[tauri::command]
pub fn get_month_overview(
    state: State<'_, Arc<AppState>>,
    year: i32,
    month: u32,
) -> Result<MonthOverview, String> {
    if !(1..=12).contains(&month) {
        return Err("无效的月份参数".to_string());
    }
    let settings = state.current_settings();
    let cutoff_min = parse_cutoff_minutes(&settings.data.day_cutoff_time);
    let (month_start, month_end) = month_bounds_ms(year, month, cutoff_min);
    let now_ms = Utc::now().timestamp_millis();

    let sessions = {
        let db = state
            .db
            .lock()
            .map_err(|_| "获取数据库锁失败".to_string())?;
        db.list_sessions_overlapping(month_start, month_end)?
    };

    Ok(compute_month_overview(
        &sessions,
        year,
        month,
        &settings.data.day_cutoff_time,
        settings.data.monthly_avg_mode,
        now_ms,
    ))
}

#[tauri::command]
pub fn get_live_status(state: State<'_, Arc<AppState>>) -> LiveStatus {
    state.get_live_status()
}

#[tauri::command]
pub fn create_manual_session(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    start_time: i64,
    end_time: i64,
    note: String,
) -> Result<SessionMutationResult, String> {
    let now_ms = Utc::now().timestamp_millis();
    if end_time <= start_time {
        return Err("结束时间必须晚于开始时间".to_string());
    }
    if end_time > now_ms + 60_000 {
        return Err("不允许添加未来的打卡时段".to_string());
    }

    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    let overlap_count = db.count_overlapping_sessions(start_time, end_time, None)?;

    let session = PunchSession {
        id: Uuid::now_v7().to_string(),
        start_time,
        end_time: Some(end_time),
        last_seen_at: end_time,
        source: SessionSource::Manual,
        status: SessionStatus::Completed,
        process_name: None,
        note: note.trim().to_string(),
        created_at: now_ms,
        updated_at: now_ms,
    };
    db.insert_session(&session)?;
    drop(db);

    tray::refresh_tray_menu(&app, &state.get_live_status());
    Ok(SessionMutationResult {
        session,
        has_overlap: overlap_count > 0,
        overlap_count,
    })
}

#[tauri::command]
pub fn update_session(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
    start_time: i64,
    end_time: i64,
    note: String,
) -> Result<SessionMutationResult, String> {
    let now_ms = Utc::now().timestamp_millis();
    if end_time <= start_time {
        return Err("结束时间必须晚于开始时间".to_string());
    }
    if end_time > now_ms + 60_000 {
        return Err("结束时间不能晚于当前时间".to_string());
    }

    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    let overlap_count = db.count_overlapping_sessions(start_time, end_time, Some(&id))?;
    let updated = db.update_session_fields(&id, start_time, end_time, note.trim(), now_ms)?;
    drop(db);

    tray::refresh_tray_menu(&app, &state.get_live_status());
    Ok(SessionMutationResult {
        session: updated,
        has_overlap: overlap_count > 0,
        overlap_count,
    })
}

#[tauri::command]
pub fn delete_session(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<(), String> {
    let now_ms = Utc::now().timestamp_millis();
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    db.soft_delete_session(&id, now_ms)?;
    drop(db);

    tray::refresh_tray_menu(&app, &state.get_live_status());
    Ok(())
}

#[tauri::command]
pub fn get_settings(state: State<'_, Arc<AppState>>) -> AppSettings {
    state.current_settings()
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    mut new_settings: AppSettings,
) -> Result<AppSettings, String> {
    let old_settings = state.current_settings();

    // 头像与背景图路径由专用上传/清除命令管理，防止前端提交其他设置时意外将其覆写为 null
    new_settings.personalization.avatar_file = old_settings.personalization.avatar_file.clone();
    new_settings.personalization.background_file =
        old_settings.personalization.background_file.clone();

    config::normalize_settings(&mut new_settings);

    // 同步 Windows 开机自启注册表项
    if new_settings.general.auto_start != old_settings.general.auto_start {
        let autolaunch = app.autolaunch();
        if new_settings.general.auto_start {
            let _ = autolaunch.enable();
        } else {
            let _ = autolaunch.disable();
        }
    }

    // 若用户调高了当日提醒阈值且当前累计时长尚未超过新阈值，重置今日防重标记以便再次提醒
    if new_settings.reminder.daily_limit_minutes > old_settings.reminder.daily_limit_minutes {
        let now_ms = Utc::now().timestamp_millis();
        let cutoff_min = parse_cutoff_minutes(&new_settings.data.day_cutoff_time);
        let wd = workday_of_timestamp(now_ms, cutoff_min);
        let (ds, de) = workday_bounds_ms(wd, cutoff_min);
        if let Ok(db) = state.db.lock() {
            let sessions = db.list_sessions_overlapping(ds, de).unwrap_or_default();
            let today_ms = compute_workday_duration_ms(&sessions, wd, cutoff_min, now_ms);
            let new_limit_ms = (new_settings.reminder.daily_limit_minutes as i64) * 60 * 1000;
            if today_ms < new_limit_ms {
                let _ = db.delete_state(STATE_KEY_LAST_REMINDED_WORKDAY);
            }
        }
    }

    let data_dir = state.current_data_dir();
    config::save_settings(&data_dir, &new_settings)?;

    if let Ok(mut guard) = state.settings.write() {
        *guard = new_settings.clone();
    }

    tray::refresh_tray_menu(&app, &state.get_live_status());
    Ok(new_settings)
}

#[tauri::command]
pub fn get_runtime_info(state: State<'_, Arc<AppState>>) -> AppRuntimeInfo {
    let repo_url = format!("https://github.com/{REPO_OWNER}/{REPO_NAME}");
    AppRuntimeInfo {
        version: APP_VERSION.to_string(),
        data_dir: state.current_data_dir().to_string_lossy().to_string(),
        app_dir: config::current_app_dir().to_string_lossy().to_string(),
        bug_report_url: format!("{repo_url}/issues/new?template=bug_report.yml"),
        feature_request_url: format!("{repo_url}/issues/new?template=feature_request.yml"),
        repo_url,
    }
}

#[tauri::command]
pub fn get_assets_data(state: State<'_, Arc<AppState>>) -> AssetDataResponse {
    let data_dir = state.current_data_dir();
    let settings = state.current_settings();

    let avatar_data_url = settings
        .personalization
        .avatar_file
        .as_deref()
        .and_then(|rel| io::read_asset_as_data_url(&data_dir, rel));
    let background_data_url = settings
        .personalization
        .background_file
        .as_deref()
        .and_then(|rel| io::read_asset_as_data_url(&data_dir, rel));

    AssetDataResponse {
        avatar_data_url,
        background_data_url,
    }
}

#[tauri::command]
pub fn upload_avatar(state: State<'_, Arc<AppState>>, data_url: String) -> Result<String, String> {
    let data_dir = state.current_data_dir();
    let mut settings = state.current_settings();
    let old_file = settings.personalization.avatar_file.clone();
    let rel_path = io::save_asset_from_data_url(&data_dir, "avatar", &data_url)?;

    if let Some(old) = old_file {
        if old != rel_path {
            let _ = std::fs::remove_file(data_dir.join(old));
        }
    }

    settings.personalization.avatar_file = Some(rel_path);
    config::save_settings(&data_dir, &settings)?;
    if let Ok(mut guard) = state.settings.write() {
        *guard = settings;
    }

    Ok(data_url)
}

#[tauri::command]
pub fn upload_background(
    state: State<'_, Arc<AppState>>,
    data_url: String,
) -> Result<String, String> {
    let data_dir = state.current_data_dir();
    let mut settings = state.current_settings();
    let old_file = settings.personalization.background_file.clone();
    let rel_path = io::save_asset_from_data_url(&data_dir, "background", &data_url)?;

    if let Some(old) = old_file {
        if old != rel_path {
            let _ = std::fs::remove_file(data_dir.join(old));
        }
    }

    settings.personalization.background_file = Some(rel_path);
    config::save_settings(&data_dir, &settings)?;
    if let Ok(mut guard) = state.settings.write() {
        *guard = settings;
    }

    Ok(data_url)
}

#[tauri::command]
pub fn clear_background(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let data_dir = state.current_data_dir();
    let mut settings = state.current_settings();
    if let Some(rel) = settings.personalization.background_file.take() {
        let _ = std::fs::remove_file(data_dir.join(rel));
    }
    config::save_settings(&data_dir, &settings)?;
    if let Ok(mut guard) = state.settings.write() {
        *guard = settings;
    }
    Ok(())
}

#[tauri::command]
pub fn migrate_data_dir(
    state: State<'_, Arc<AppState>>,
    target_path: String,
) -> Result<String, String> {
    let trimmed = target_path.trim();
    if trimmed.is_empty() {
        return Err("目标目录路径不能为空".to_string());
    }
    io::migrate_data_directory(&state, PathBuf::from(trimmed))
}

#[tauri::command]
pub fn preview_import(
    state: State<'_, Arc<AppState>>,
    file_path: String,
) -> Result<ImportPreview, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    io::preview_import(&db, &PathBuf::from(file_path))
}

#[tauri::command]
pub fn execute_import(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    file_path: String,
    mode: String,
) -> Result<ImportResult, String> {
    let data_dir = state.current_data_dir();
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    let result = io::execute_import(&db, &data_dir, &PathBuf::from(file_path), &mode)?;
    drop(db);

    tray::refresh_tray_menu(&app, &state.get_live_status());
    Ok(result)
}

#[tauri::command]
pub fn export_data(
    state: State<'_, Arc<AppState>>,
    format: String,
    target_path: String,
) -> Result<usize, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    io::export_data(&db, &format, &PathBuf::from(target_path))
}

#[tauri::command]
pub fn send_test_notification(app: AppHandle) -> Result<(), String> {
    reminder::send_test_notification(&app)
}

#[tauri::command]
pub fn open_local_directory(app: AppHandle, path: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("目录路径为空".to_string());
    }
    app.opener()
        .open_path(trimmed, None::<&str>)
        .map_err(|e| format!("打开目录失败: {e}"))
}

#[derive(Deserialize)]
struct GithubReleaseDto {
    tag_name: String,
    html_url: String,
    body: Option<String>,
}

fn parse_semver(ver: &str) -> (u32, u32, u32) {
    let clean = ver.trim().trim_start_matches('v').trim_start_matches('V');
    let mut parts = clean.split('.').map(|s| {
        s.split('-')
            .next()
            .unwrap_or("0")
            .parse::<u32>()
            .unwrap_or(0)
    });
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

#[tauri::command]
pub async fn check_for_updates() -> Result<UpdateCheckResult, String> {
    let api_url = format!("https://api.github.com/repos/{REPO_OWNER}/{REPO_NAME}/releases/latest");
    let client = reqwest::Client::builder()
        .user_agent(format!("FFXIVPunch/{APP_VERSION}"))
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| format!("初始化网络客户端失败: {e}"))?;

    let resp = client
        .get(&api_url)
        .send()
        .await
        .map_err(|e| format!("连接 GitHub 检查更新失败: {e}"))?;

    if resp.status().as_u16() == 404 {
        return Ok(UpdateCheckResult {
            current_version: APP_VERSION.to_string(),
            latest_version: APP_VERSION.to_string(),
            has_update: false,
            release_url: format!("https://github.com/{REPO_OWNER}/{REPO_NAME}/releases"),
            release_notes: "当前仓库尚未发布正式 Release 版本。".to_string(),
        });
    }

    if !resp.status().is_success() {
        return Err(format!("GitHub API 返回异常状态: {}", resp.status()));
    }

    let dto: GithubReleaseDto = resp
        .json()
        .await
        .map_err(|e| format!("解析更新信息失败: {e}"))?;
    let latest_clean = dto.tag_name.trim_start_matches('v').to_string();
    let has_update = parse_semver(&latest_clean) > parse_semver(APP_VERSION);

    Ok(UpdateCheckResult {
        current_version: APP_VERSION.to_string(),
        latest_version: latest_clean,
        has_update,
        release_url: dto.html_url,
        release_notes: dto.body.unwrap_or_default(),
    })
}
