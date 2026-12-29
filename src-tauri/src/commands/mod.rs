use crate::config;
use crate::core::calculator::{
    compute_month_overview, compute_raid_overview, compute_workday_duration_ms, month_bounds_ms,
    parse_cutoff_minutes, workday_bounds_ms, workday_of_timestamp,
};
use crate::core::reminder::{self, STATE_KEY_LAST_REMINDED_WORKDAY};
use crate::core::state_machine::AppState;
use crate::core::todo::{build_todo_overview, compute_daily_cycle, compute_weekly_cycle};
use crate::io;
use crate::models::{
    AppRuntimeInfo, AppSettings, AssetDataResponse, ImportPreview, ImportResult, LiveStatus,
    MonthOverview, PunchSession, RaidCategory, RaidDuty, RaidEntryMode, RaidOverview, RaidSession,
    RaidStatus, SessionMutationResult, SessionSource, SessionStatus, TodoCycleType, TodoItem,
    TodoOverview, UpdateCheckResult, UpdateProgressEvent, APP_VERSION, REPO_NAME, REPO_OWNER,
};
use crate::tray;
use chrono::Utc;
use serde::Deserialize;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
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

    let (sessions, raid_records) = {
        let db = state
            .db
            .lock()
            .map_err(|_| "获取数据库锁失败".to_string())?;
        let s = db.list_sessions_overlapping(month_start, month_end)?;
        let r = db.list_calendar_raid_records_by_month(year, month)?;
        (s, r)
    };

    Ok(compute_month_overview(
        &sessions,
        &raid_records,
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

/// 同步 Windows 开机自启注册表项，确保注册表状态与 settings.json 保持一致
pub fn sync_autostart(app: &AppHandle, enabled: bool, data_dir: &Path) -> Result<(), String> {
    let autolaunch = app.autolaunch();
    if enabled {
        let was_enabled = autolaunch.is_enabled().unwrap_or(false);
        // 无论此前是否存在都幂等写入一次，确保升级重装或更换安装目录后 exe 路径始终最新
        autolaunch.enable().map_err(|e| {
            let msg = format!("写入开机自启动注册表失败: {e}");
            config::append_log(data_dir, "ERROR", &msg);
            msg
        })?;
        if !was_enabled {
            config::append_log(
                data_dir,
                "INFO",
                "启动自检已自动恢复 Windows 开机自启动注册表项",
            );
        }
    } else if autolaunch.is_enabled().unwrap_or(false) {
        autolaunch.disable().map_err(|e| {
            let msg = format!("关闭开机自启动注册表失败: {e}");
            config::append_log(data_dir, "ERROR", &msg);
            msg
        })?;
    }
    Ok(())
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

    let data_dir = state.current_data_dir();

    // 同步 Windows 开机自启注册表项（开启时每次保存也做幂等校验，关闭时移除）
    if new_settings.general.auto_start != old_settings.general.auto_start
        || new_settings.general.auto_start
    {
        sync_autostart(&app, new_settings.general.auto_start, &data_dir)?;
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
struct GithubReleaseAssetDto {
    name: String,
    browser_download_url: String,
    size: u64,
}

#[derive(Deserialize)]
struct GithubReleaseDto {
    tag_name: String,
    html_url: String,
    body: Option<String>,
    #[serde(default)]
    assets: Vec<GithubReleaseAssetDto>,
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

fn pick_windows_installer(assets: &[GithubReleaseAssetDto]) -> Option<&GithubReleaseAssetDto> {
    assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with("-setup.exe"))
        .or_else(|| {
            assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        })
        .or_else(|| {
            assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".msi"))
        })
}

fn apply_github_proxy(raw_url: &str, proxy_prefix: &str) -> String {
    let prefix = proxy_prefix.trim();
    if prefix.is_empty() {
        return raw_url.to_string();
    }
    if prefix.ends_with('/') {
        format!("{prefix}{raw_url}")
    } else {
        format!("{prefix}/{raw_url}")
    }
}

#[tauri::command]
pub async fn check_for_updates() -> Result<UpdateCheckResult, String> {
    let api_url = format!("https://api.github.com/repos/{REPO_OWNER}/{REPO_NAME}/releases/latest");
    let client = reqwest::Client::builder()
        .user_agent(format!("FFXIVPunch/{APP_VERSION}"))
        .timeout(std::time::Duration::from_secs(12))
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
            download_url: None,
            asset_name: None,
            asset_size: None,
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
    let installer = pick_windows_installer(&dto.assets);

    Ok(UpdateCheckResult {
        current_version: APP_VERSION.to_string(),
        latest_version: latest_clean,
        has_update,
        release_url: dto.html_url,
        release_notes: dto.body.unwrap_or_default(),
        download_url: installer.map(|a| a.browser_download_url.clone()),
        asset_name: installer.map(|a| a.name.clone()),
        asset_size: installer.map(|a| a.size),
    })
}

/// 应用内带实时进度条流式下载 Windows 安装包，下载完成后优雅闭合当前打卡会话、拉起安装器并退出旧进程
#[tauri::command]
pub async fn download_and_install_update(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    download_url: String,
    asset_name: String,
) -> Result<(), String> {
    let trimmed_url = download_url.trim();
    if !trimmed_url.starts_with("https://github.com/")
        && !trimmed_url.starts_with("https://objects.githubusercontent.com/")
    {
        return Err("仅允许从 GitHub 官方发布地址下载更新包".to_string());
    }

    let safe_name = Path::new(asset_name.trim())
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| {
            let lower = n.to_ascii_lowercase();
            lower.ends_with(".exe") || lower.ends_with(".msi")
        })
        .ok_or_else(|| "无效的安装包文件名".to_string())?
        .to_string();

    let proxy = state.current_settings().general.github_proxy_url;
    let final_url = apply_github_proxy(trimmed_url, &proxy);

    let client = reqwest::Client::builder()
        .user_agent(format!("FFXIVPunch/{APP_VERSION}"))
        .connect_timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("初始化下载客户端失败: {e}"))?;

    let mut resp = client
        .get(&final_url)
        .send()
        .await
        .map_err(|e| format!("下载更新包失败（如国内直连较慢可在下方配置加速前缀）: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("下载更新包返回异常状态: {}", resp.status()));
    }

    let total = resp.content_length();
    let update_dir = std::env::temp_dir().join("FFXIVPunch-Updates");
    std::fs::create_dir_all(&update_dir).map_err(|e| format!("创建临时更新目录失败: {e}"))?;
    let target_file = update_dir.join(&safe_name);
    let mut file =
        std::fs::File::create(&target_file).map_err(|e| format!("创建更新安装包文件失败: {e}"))?;

    let mut downloaded: u64 = 0;
    let mut last_emit = std::time::Instant::now();

    let _ = app.emit(
        "punch://update-progress",
        UpdateProgressEvent {
            downloaded: 0,
            total,
            percent: Some(0),
            status: "downloading".to_string(),
        },
    );

    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("读取更新包数据流中断: {e}"))?
    {
        file.write_all(&chunk)
            .map_err(|e| format!("写入安装包文件失败: {e}"))?;
        downloaded += chunk.len() as u64;

        if last_emit.elapsed() >= std::time::Duration::from_millis(120) {
            let percent = total
                .and_then(|t| downloaded.saturating_mul(100).checked_div(t))
                .map(|p| p.min(100) as u8);
            let _ = app.emit(
                "punch://update-progress",
                UpdateProgressEvent {
                    downloaded,
                    total,
                    percent,
                    status: "downloading".to_string(),
                },
            );
            last_emit = std::time::Instant::now();
        }
    }

    file.flush()
        .map_err(|e| format!("刷新安装包文件失败: {e}"))?;
    drop(file);

    if downloaded == 0 {
        return Err("下载的安装包为空，请稍后重试".to_string());
    }
    if let Some(expected) = total {
        if downloaded < expected {
            return Err("更新包下载不完整，请重试".to_string());
        }
    }

    let _ = app.emit(
        "punch://update-progress",
        UpdateProgressEvent {
            downloaded,
            total: Some(downloaded),
            percent: Some(100),
            status: "installing".to_string(),
        },
    );

    // 升级前先优雅闭合当前在线打卡会话，防止丢失统计
    state.force_close_active_session(Some(&app), "app_update");
    config::append_log(
        &state.current_data_dir(),
        "INFO",
        &format!("已下载新版安装包 ({safe_name})，准备拉起安装程序并退出旧版"),
    );

    // 启动安装程序
    let is_msi = safe_name.to_ascii_lowercase().ends_with(".msi");
    if is_msi {
        std::process::Command::new("msiexec")
            .arg("/i")
            .arg(&target_file)
            .spawn()
            .map_err(|e| format!("启动 MSI 安装程序失败: {e}"))?;
    } else {
        std::process::Command::new(&target_file)
            .spawn()
            .map_err(|e| format!("启动安装包失败: {e}"))?;
    }

    // 延迟退出旧进程以释放文件句柄，确保安装包顺畅覆盖
    let app_for_exit = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        app_for_exit.exit(0);
    });

    Ok(())
}

// ==================== 开荒记录（固定队）IPC 命令 ====================

#[tauri::command]
pub fn get_raid_overview(state: State<'_, Arc<AppState>>) -> Result<RaidOverview, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    let duties = db.list_raid_duties()?;
    let sessions = db.list_all_raid_sessions()?;
    Ok(compute_raid_overview(duties, sessions))
}

#[tauri::command]
pub fn create_raid_duty(
    state: State<'_, Arc<AppState>>,
    name: String,
    category: RaidCategory,
    status: RaidStatus,
) -> Result<RaidDuty, String> {
    let trimmed = name.trim().to_string();
    if trimmed.is_empty() {
        return Err("副本名称不能为空".to_string());
    }
    let now_ms = Utc::now().timestamp_millis();
    let duty = RaidDuty {
        id: Uuid::now_v7().to_string(),
        name: trimmed.chars().take(48).collect(),
        category,
        status,
        created_at: now_ms,
        updated_at: now_ms,
    };
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    db.insert_raid_duty(&duty)?;
    Ok(duty)
}

#[tauri::command]
pub fn update_raid_duty(
    state: State<'_, Arc<AppState>>,
    id: String,
    name: String,
    category: RaidCategory,
    status: RaidStatus,
) -> Result<RaidDuty, String> {
    let trimmed: String = name.trim().chars().take(48).collect();
    if trimmed.is_empty() {
        return Err("副本名称不能为空".to_string());
    }
    let now_ms = Utc::now().timestamp_millis();
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    db.update_raid_duty(&id, &trimmed, category, status, now_ms)
}

#[tauri::command]
pub fn delete_raid_duty(state: State<'_, Arc<AppState>>, id: String) -> Result<(), String> {
    let now_ms = Utc::now().timestamp_millis();
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    db.soft_delete_raid_duty(&id, now_ms)
}

fn validate_and_normalize_raid_session(
    entry_mode: RaidEntryMode,
    workday: String,
    start_time: Option<i64>,
    end_time: Option<i64>,
    duration_ms: i64,
    cutoff_time: &str,
) -> Result<(String, Option<i64>, Option<i64>, i64), String> {
    match entry_mode {
        RaidEntryMode::Range => {
            let s = start_time.ok_or_else(|| "请选择开始时间".to_string())?;
            let e = end_time.ok_or_else(|| "请选择结束时间".to_string())?;
            if e <= s {
                return Err("结束时间必须晚于开始时间".to_string());
            }
            let diff = e - s;
            if diff > 24 * 3600 * 1000 {
                return Err("单次打本时长不能超过 24 小时".to_string());
            }
            let cutoff_min = parse_cutoff_minutes(cutoff_time);
            let wd = workday_of_timestamp(s, cutoff_min)
                .format("%Y-%m-%d")
                .to_string();
            Ok((wd, Some(s), Some(e), diff))
        }
        RaidEntryMode::Duration => {
            if chrono::NaiveDate::parse_from_str(workday.trim(), "%Y-%m-%d").is_err() {
                return Err("请选择有效的日期".to_string());
            }
            if duration_ms <= 0 {
                return Err("打本时长必须大于 0".to_string());
            }
            if duration_ms > 24 * 3600 * 1000 {
                return Err("单次打本时长不能超过 24 小时".to_string());
            }
            Ok((workday.trim().to_string(), None, None, duration_ms))
        }
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn create_raid_session(
    state: State<'_, Arc<AppState>>,
    duty_id: String,
    entry_mode: RaidEntryMode,
    workday: String,
    start_time: Option<i64>,
    end_time: Option<i64>,
    duration_ms: i64,
    note: String,
) -> Result<RaidSession, String> {
    let settings = state.current_settings();
    let (norm_wd, norm_s, norm_e, norm_dur) = validate_and_normalize_raid_session(
        entry_mode,
        workday,
        start_time,
        end_time,
        duration_ms,
        &settings.data.day_cutoff_time,
    )?;

    let now_ms = Utc::now().timestamp_millis();
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    if db.get_raid_duty_by_id(&duty_id)?.is_none() {
        return Err("所选副本不存在".to_string());
    }

    let session = RaidSession {
        id: Uuid::now_v7().to_string(),
        duty_id,
        entry_mode,
        workday: norm_wd,
        start_time: norm_s,
        end_time: norm_e,
        duration_ms: norm_dur,
        note: note.trim().chars().take(120).collect(),
        created_at: now_ms,
        updated_at: now_ms,
    };
    db.insert_raid_session(&session)?;
    Ok(session)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn update_raid_session(
    state: State<'_, Arc<AppState>>,
    id: String,
    duty_id: String,
    entry_mode: RaidEntryMode,
    workday: String,
    start_time: Option<i64>,
    end_time: Option<i64>,
    duration_ms: i64,
    note: String,
) -> Result<RaidSession, String> {
    let settings = state.current_settings();
    let (norm_wd, norm_s, norm_e, norm_dur) = validate_and_normalize_raid_session(
        entry_mode,
        workday,
        start_time,
        end_time,
        duration_ms,
        &settings.data.day_cutoff_time,
    )?;

    let now_ms = Utc::now().timestamp_millis();
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    if db.get_raid_duty_by_id(&duty_id)?.is_none() {
        return Err("所选副本不存在".to_string());
    }

    db.update_raid_session(
        &id,
        &duty_id,
        entry_mode,
        &norm_wd,
        norm_s,
        norm_e,
        norm_dur,
        &note.trim().chars().take(120).collect::<String>(),
        now_ms,
    )
}

#[tauri::command]
pub fn delete_raid_session(state: State<'_, Arc<AppState>>, id: String) -> Result<(), String> {
    let now_ms = Utc::now().timestamp_millis();
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    db.soft_delete_raid_session(&id, now_ms)
}

// ==================== 日常/周常待办清单 IPC 命令 ====================

#[tauri::command]
pub fn get_todo_overview(state: State<'_, Arc<AppState>>) -> Result<TodoOverview, String> {
    let settings = state.current_settings();
    let now_ms = Utc::now().timestamp_millis();
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    let _ = db.ensure_default_todos_seeded(now_ms);
    let items = db.list_all_todo_items()?;
    Ok(build_todo_overview(
        items,
        &settings.data.daily_reset_time,
        settings.data.weekly_reset_weekday,
        &settings.data.weekly_reset_time,
        now_ms,
    ))
}

#[tauri::command]
pub fn create_todo_item(
    state: State<'_, Arc<AppState>>,
    title: String,
    cycle_type: TodoCycleType,
    note: String,
) -> Result<TodoItem, String> {
    let trimmed: String = title.trim().chars().take(60).collect();
    if trimmed.is_empty() {
        return Err("待办标题不能为空".to_string());
    }
    let now_ms = Utc::now().timestamp_millis();
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    let sort_order = db.next_todo_sort_order(cycle_type)?;
    let item = TodoItem {
        id: Uuid::now_v7().to_string(),
        title: trimmed,
        cycle_type,
        note: note.trim().chars().take(120).collect(),
        sort_order,
        completed_cycle_key: None,
        completed_at: None,
        created_at: now_ms,
        updated_at: now_ms,
    };
    db.insert_todo_item(&item)?;
    Ok(item)
}

#[tauri::command]
pub fn update_todo_item(
    state: State<'_, Arc<AppState>>,
    id: String,
    title: String,
    cycle_type: TodoCycleType,
    note: String,
) -> Result<TodoItem, String> {
    let trimmed: String = title.trim().chars().take(60).collect();
    if trimmed.is_empty() {
        return Err("待办标题不能为空".to_string());
    }
    let now_ms = Utc::now().timestamp_millis();
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    db.update_todo_item(
        &id,
        &trimmed,
        cycle_type,
        &note.trim().chars().take(120).collect::<String>(),
        now_ms,
    )
}

#[tauri::command]
pub fn toggle_todo_item(
    state: State<'_, Arc<AppState>>,
    id: String,
    cycle_type: TodoCycleType,
    completed: bool,
) -> Result<(), String> {
    let settings = state.current_settings();
    let now_ms = Utc::now().timestamp_millis();
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;

    if completed {
        let cycle_key = match cycle_type {
            TodoCycleType::Daily => compute_daily_cycle(now_ms, &settings.data.daily_reset_time).0,
            TodoCycleType::Weekly => {
                compute_weekly_cycle(
                    now_ms,
                    settings.data.weekly_reset_weekday,
                    &settings.data.weekly_reset_time,
                )
                .0
            }
        };
        db.set_todo_completion(&id, Some(&cycle_key), Some(now_ms), now_ms)
    } else {
        db.set_todo_completion(&id, None, None, now_ms)
    }
}

#[tauri::command]
pub fn delete_todo_item(state: State<'_, Arc<AppState>>, id: String) -> Result<(), String> {
    let now_ms = Utc::now().timestamp_millis();
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    db.soft_delete_todo_item(&id, now_ms)
}

#[tauri::command]
pub fn reset_todo_cycle(
    state: State<'_, Arc<AppState>>,
    cycle_type: TodoCycleType,
) -> Result<(), String> {
    let now_ms = Utc::now().timestamp_millis();
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    db.reset_todo_cycle(cycle_type, now_ms)
}

#[tauri::command]
pub fn reorder_todo_items(
    state: State<'_, Arc<AppState>>,
    ordered_ids: Vec<String>,
) -> Result<(), String> {
    let now_ms = Utc::now().timestamp_millis();
    let db = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    db.reorder_todo_items(&ordered_ids, now_ms)
}
