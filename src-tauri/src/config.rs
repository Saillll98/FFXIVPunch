use crate::models::AppSettings;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BootstrapConfig {
    data_dir: String,
}

pub fn default_appdata_root() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("FFXIVPunch")
}

pub fn bootstrap_file_path() -> PathBuf {
    default_appdata_root().join("bootstrap.json")
}

pub fn current_app_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|dir| dir.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

/// 解析当前生效的数据缓存目录：
/// 1. 若程序同级存在 portable.flag，使用便携模式目录
/// 2. 否则读取 %APPDATA%\FFXIVPunch\bootstrap.json 指向的自定义目录
/// 3. 默认回退到 %APPDATA%\FFXIVPunch
pub fn resolve_data_dir() -> PathBuf {
    let app_dir = current_app_dir();
    if app_dir.join("portable.flag").exists() {
        return app_dir.join("portable_data");
    }

    let bootstrap_path = bootstrap_file_path();
    if let Ok(content) = fs::read_to_string(&bootstrap_path) {
        if let Ok(cfg) = serde_json::from_str::<BootstrapConfig>(&content) {
            let trimmed = cfg.data_dir.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed);
            }
        }
    }

    default_appdata_root()
}

pub fn save_bootstrap_data_dir(new_data_dir: &Path) -> Result<(), String> {
    let root = default_appdata_root();
    fs::create_dir_all(&root).map_err(|e| format!("创建默认配置目录失败: {e}"))?;
    let cfg = BootstrapConfig {
        data_dir: new_data_dir.to_string_lossy().to_string(),
    };
    let json =
        serde_json::to_string_pretty(&cfg).map_err(|e| format!("序列化引导配置失败: {e}"))?;
    fs::write(bootstrap_file_path(), json).map_err(|e| format!("写入引导配置失败: {e}"))
}

pub fn ensure_data_subdirs(data_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(data_dir.join("data")).map_err(|e| format!("创建 data 目录失败: {e}"))?;
    fs::create_dir_all(data_dir.join("assets"))
        .map_err(|e| format!("创建 assets 目录失败: {e}"))?;
    fs::create_dir_all(data_dir.join("logs")).map_err(|e| format!("创建 logs 目录失败: {e}"))?;
    Ok(())
}

pub fn db_file_path(data_dir: &Path) -> PathBuf {
    data_dir.join("data").join("ffxivpunch.db")
}

pub fn settings_file_path(data_dir: &Path) -> PathBuf {
    data_dir.join("settings.json")
}

pub fn load_settings(data_dir: &Path) -> AppSettings {
    let path = settings_file_path(data_dir);
    let content = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => {
            let default_settings = AppSettings::default();
            let _ = save_settings(data_dir, &default_settings);
            return default_settings;
        }
    };

    match serde_json::from_str::<AppSettings>(&content) {
        Ok(mut parsed) => {
            normalize_settings(&mut parsed);
            let recovered = recover_orphaned_assets(data_dir, &mut parsed);
            if recovered {
                let _ = save_settings(data_dir, &parsed);
            }
            parsed
        }
        Err(_) => {
            let default_settings = AppSettings::default();
            let _ = save_settings(data_dir, &default_settings);
            default_settings
        }
    }
}

pub fn save_settings(data_dir: &Path, settings: &AppSettings) -> Result<(), String> {
    ensure_data_subdirs(data_dir)?;
    let mut normalized = settings.clone();
    normalize_settings(&mut normalized);
    let json = serde_json::to_string_pretty(&normalized)
        .map_err(|e| format!("序列化配置文件失败: {e}"))?;
    fs::write(settings_file_path(data_dir), json).map_err(|e| format!("写入配置文件失败: {e}"))
}

pub fn normalize_settings(settings: &mut AppSettings) {
    settings.schema_version = 1;
    if settings.general.monitored_processes.is_empty() {
        settings.general.monitored_processes =
            vec!["ffxiv_dx11.exe".to_string(), "ffxiv.exe".to_string()];
    }
    settings.general.poll_interval_sec = settings.general.poll_interval_sec.clamp(1, 60);
    settings.general.min_session_duration_sec =
        settings.general.min_session_duration_sec.clamp(0, 600);
    settings.general.merge_gap_sec = settings.general.merge_gap_sec.min(1800);
    settings.general.github_proxy_url = settings.general.github_proxy_url.trim().to_string();
    if !is_valid_cutoff_time(&settings.data.day_cutoff_time) {
        settings.data.day_cutoff_time = "04:00".to_string();
    }
    if !is_valid_cutoff_time(&settings.data.daily_reset_time) {
        settings.data.daily_reset_time = "23:00".to_string();
    }
    if !is_valid_cutoff_time(&settings.data.weekly_reset_time) {
        settings.data.weekly_reset_time = "16:00".to_string();
    }
    settings.data.weekly_reset_weekday = settings.data.weekly_reset_weekday.clamp(1, 7);
    settings.personalization.character_name = settings
        .personalization
        .character_name
        .trim()
        .chars()
        .take(32)
        .collect();
    if settings.personalization.character_name.is_empty() {
        settings.personalization.character_name = "光之战士".to_string();
    }
    settings.personalization.background_opacity =
        settings.personalization.background_opacity.clamp(0.05, 1.0);
    settings.personalization.background_blur_px =
        settings.personalization.background_blur_px.min(32);
}

/// 兼容修复 v0.1.0 已知问题：若配置中路径为 None 但 assets/ 下存在对应图片文件，自动恢复引用
fn recover_orphaned_assets(data_dir: &Path, settings: &mut AppSettings) -> bool {
    let mut changed = false;
    if settings.personalization.avatar_file.is_none() {
        if let Some(found) = find_existing_asset(data_dir, "avatar") {
            settings.personalization.avatar_file = Some(found);
            changed = true;
        }
    }
    if settings.personalization.background_file.is_none() {
        if let Some(found) = find_existing_asset(data_dir, "background") {
            settings.personalization.background_file = Some(found);
            changed = true;
        }
    }
    changed
}

fn find_existing_asset(data_dir: &Path, stem: &str) -> Option<String> {
    for ext in ["webp", "png", "jpg", "jpeg"] {
        let rel = format!("assets/{stem}.{ext}");
        if data_dir.join(&rel).is_file() {
            return Some(rel);
        }
    }
    None
}

pub fn is_valid_cutoff_time(value: &str) -> bool {
    let parts: Vec<&str> = value.split(':').collect();
    if parts.len() != 2 {
        return false;
    }
    let hour: Result<u32, _> = parts[0].parse();
    let minute: Result<u32, _> = parts[1].parse();
    matches!((hour, minute), (Ok(h), Ok(m)) if h < 24 && m < 60)
}

pub fn append_log(data_dir: &Path, level: &str, message: &str) {
    let now = chrono::Local::now();
    let file_name = format!("app-{}.log", now.format("%Y-%m-%d"));
    let log_dir = data_dir.join("logs");
    if fs::create_dir_all(&log_dir).is_err() {
        return;
    }
    let line = format!(
        "[{}] [{}] {}\n",
        now.format("%Y-%m-%d %H:%M:%S"),
        level,
        message
    );
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_dir.join(file_name))
        .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
}
