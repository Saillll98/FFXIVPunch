use crate::config::{self, db_file_path};
use crate::core::state_machine::AppState;
use crate::db::Database;
use crate::models::{ImportPreview, ImportResult, PunchSession, SessionSource, SessionStatus};
use base64::Engine;
use chrono::{DateTime, Local, NaiveDateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExportPayload {
    app: String,
    format_version: u32,
    exported_at: String,
    sessions: Vec<ExportSessionRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExportSessionRow {
    id: Option<String>,
    start_time: String,
    end_time: String,
    source: Option<String>,
    note: Option<String>,
}

struct ParsedImportRow {
    id: Option<String>,
    start_time: i64,
    end_time: i64,
    source: SessionSource,
    note: String,
}

fn parse_flexible_timestamp(raw: &str) -> Result<i64, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("时间字段为空".to_string());
    }

    // 1. 纯数字时间戳（毫秒或秒）
    if let Ok(num) = trimmed.parse::<i64>() {
        return if num > 10_000_000_000 {
            Ok(num)
        } else {
            Ok(num * 1000)
        };
    }

    // 2. ISO 8601 / RFC 3339
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Ok(dt.timestamp_millis());
    }

    // 3. 常见本地时间格式
    let patterns = [
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%Y/%m/%d %H:%M:%S",
        "%Y/%m/%d %H:%M",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%dT%H:%M",
    ];
    for fmt in patterns {
        if let Ok(naive) = NaiveDateTime::parse_from_str(trimmed, fmt) {
            if let Some(dt) = Local.from_local_datetime(&naive).earliest() {
                return Ok(dt.timestamp_millis());
            }
        }
    }

    Err(format!("无法识别的时间格式: {trimmed}"))
}

fn parse_import_file(path: &Path) -> Result<(String, Vec<ParsedImportRow>, Vec<String>), String> {
    let content = fs::read_to_string(path).map_err(|e| format!("读取导入文件失败: {e}"))?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ext == "json"
        || content.trim_start().starts_with('{')
        || content.trim_start().starts_with('[')
    {
        let mut errors = Vec::new();
        let mut rows = Vec::new();

        let raw_rows: Vec<ExportSessionRow> =
            if let Ok(payload) = serde_json::from_str::<ExportPayload>(&content) {
                payload.sessions
            } else if let Ok(list) = serde_json::from_str::<Vec<ExportSessionRow>>(&content) {
                list
            } else {
                return Err("JSON 文件格式不符合 FFXIVPunch 规范".to_string());
            };

        for (idx, item) in raw_rows.into_iter().enumerate() {
            let start = match parse_flexible_timestamp(&item.start_time) {
                Ok(v) => v,
                Err(e) => {
                    errors.push(format!("第 {} 条开始时间无效: {e}", idx + 1));
                    continue;
                }
            };
            let end = match parse_flexible_timestamp(&item.end_time) {
                Ok(v) => v,
                Err(e) => {
                    errors.push(format!("第 {} 条结束时间无效: {e}", idx + 1));
                    continue;
                }
            };
            if end <= start {
                errors.push(format!("第 {} 条结束时间必须晚于开始时间", idx + 1));
                continue;
            }
            rows.push(ParsedImportRow {
                id: item.id.filter(|s| !s.trim().is_empty()),
                start_time: start,
                end_time: end,
                source: item
                    .source
                    .as_deref()
                    .map(SessionSource::from_db)
                    .unwrap_or(SessionSource::Import),
                note: item.note.unwrap_or_default(),
            });
        }
        Ok(("json".to_string(), rows, errors))
    } else {
        let mut reader = csv::ReaderBuilder::new()
            .flexible(true)
            .trim(csv::Trim::All)
            .from_reader(content.as_bytes());
        let mut rows = Vec::new();
        let mut errors = Vec::new();

        for (idx, record_res) in reader.records().enumerate() {
            let rec = match record_res {
                Ok(r) => r,
                Err(e) => {
                    errors.push(format!("第 {} 行 CSV 解析失败: {e}", idx + 2));
                    continue;
                }
            };
            let start_raw = rec.get(0).unwrap_or("");
            let end_raw = rec.get(1).unwrap_or("");
            let source_raw = rec.get(2).unwrap_or("IMPORT");
            let note_raw = rec.get(3).unwrap_or("");

            let start = match parse_flexible_timestamp(start_raw) {
                Ok(v) => v,
                Err(e) => {
                    errors.push(format!("第 {} 行开始时间无效: {e}", idx + 2));
                    continue;
                }
            };
            let end = match parse_flexible_timestamp(end_raw) {
                Ok(v) => v,
                Err(e) => {
                    errors.push(format!("第 {} 行结束时间无效: {e}", idx + 2));
                    continue;
                }
            };
            if end <= start {
                errors.push(format!("第 {} 行结束时间必须晚于开始时间", idx + 2));
                continue;
            }
            rows.push(ParsedImportRow {
                id: None,
                start_time: start,
                end_time: end,
                source: SessionSource::from_db(source_raw),
                note: note_raw.to_string(),
            });
        }
        Ok(("csv".to_string(), rows, errors))
    }
}

pub fn preview_import(db: &Database, file_path: &Path) -> Result<ImportPreview, String> {
    let (format, valid, errors) = parse_import_file(file_path)?;
    let existing = db.list_all_sessions()?;
    let existing_ids: HashSet<String> = existing.iter().map(|s| s.id.clone()).collect();
    let existing_pairs: HashSet<(i64, i64)> = existing
        .iter()
        .filter_map(|s| s.end_time.map(|e| (s.start_time, e)))
        .collect();

    let mut duplicate_rows = 0usize;
    for row in &valid {
        let dup_by_id = row
            .id
            .as_ref()
            .map(|id| existing_ids.contains(id))
            .unwrap_or(false);
        let dup_by_time = existing_pairs.contains(&(row.start_time, row.end_time));
        if dup_by_id || dup_by_time {
            duplicate_rows += 1;
        }
    }

    let valid_rows = valid.len();
    let invalid_rows = errors.len();
    Ok(ImportPreview {
        format,
        total_rows: valid_rows + invalid_rows,
        valid_rows,
        invalid_rows,
        duplicate_rows,
        new_rows: valid_rows.saturating_sub(duplicate_rows),
        errors: errors.into_iter().take(20).collect(),
    })
}

pub fn execute_import(
    db: &Database,
    data_dir: &Path,
    file_path: &Path,
    mode: &str,
) -> Result<ImportResult, String> {
    let (_format, valid, _errors) = parse_import_file(file_path)?;
    let now_ms = Utc::now().timestamp_millis();
    let mut backup_path: Option<String> = None;

    if mode == "overwrite" {
        let backup_file = data_dir.join("data").join(format!(
            "ffxivpunch-backup-{}.db",
            Local::now().format("%Y%m%d-%H%M%S")
        ));
        db.vacuum_into(&backup_file)?;
        backup_path = Some(backup_file.to_string_lossy().to_string());
        db.clear_all_sessions(now_ms)?;
    }

    let existing = db.list_all_sessions()?;
    let mut existing_ids: HashSet<String> = existing.iter().map(|s| s.id.clone()).collect();
    let mut existing_pairs: HashSet<(i64, i64)> = existing
        .iter()
        .filter_map(|s| s.end_time.map(|e| (s.start_time, e)))
        .collect();

    let mut imported_count = 0usize;
    let mut skipped_count = 0usize;

    for row in valid {
        let dup_by_id = row
            .id
            .as_ref()
            .map(|id| existing_ids.contains(id))
            .unwrap_or(false);
        let dup_by_time = existing_pairs.contains(&(row.start_time, row.end_time));

        if dup_by_id || dup_by_time {
            skipped_count += 1;
            continue;
        }

        let new_id = row.id.unwrap_or_else(|| Uuid::now_v7().to_string());
        let session = PunchSession {
            id: new_id.clone(),
            start_time: row.start_time,
            end_time: Some(row.end_time),
            last_seen_at: row.end_time,
            source: row.source,
            status: SessionStatus::Completed,
            process_name: None,
            note: row.note,
            created_at: now_ms,
            updated_at: now_ms,
        };
        db.insert_session(&session)?;
        existing_ids.insert(new_id);
        existing_pairs.insert((row.start_time, row.end_time));
        imported_count += 1;
    }

    Ok(ImportResult {
        imported_count,
        skipped_count,
        backup_path,
    })
}

pub fn export_data(db: &Database, format: &str, target_path: &Path) -> Result<usize, String> {
    let sessions: Vec<PunchSession> = db
        .list_all_sessions()?
        .into_iter()
        .filter(|s| s.end_time.is_some())
        .collect();
    let count = sessions.len();

    if format.eq_ignore_ascii_case("csv") {
        let mut writer =
            csv::Writer::from_path(target_path).map_err(|e| format!("创建 CSV 文件失败: {e}"))?;
        writer
            .write_record(["start_time", "end_time", "source", "note"])
            .map_err(|e| format!("写入 CSV 表头失败: {e}"))?;

        for s in sessions {
            let start_str = Local
                .timestamp_millis_opt(s.start_time)
                .single()
                .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
                .unwrap_or_default();
            let end_str = s
                .end_time
                .and_then(|t| Local.timestamp_millis_opt(t).single())
                .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
                .unwrap_or_default();
            writer
                .write_record([start_str, end_str, s.source.as_str().to_string(), s.note])
                .map_err(|e| format!("写入 CSV 行失败: {e}"))?;
        }
        writer
            .flush()
            .map_err(|e| format!("刷新 CSV 文件失败: {e}"))?;
    } else {
        let rows: Vec<ExportSessionRow> = sessions
            .into_iter()
            .map(|s| {
                let start_iso = Local
                    .timestamp_millis_opt(s.start_time)
                    .single()
                    .map(|dt| dt.to_rfc3339())
                    .unwrap_or_default();
                let end_iso = s
                    .end_time
                    .and_then(|t| Local.timestamp_millis_opt(t).single())
                    .map(|dt| dt.to_rfc3339())
                    .unwrap_or_default();
                ExportSessionRow {
                    id: Some(s.id),
                    start_time: start_iso,
                    end_time: end_iso,
                    source: Some(s.source.as_str().to_string()),
                    note: Some(s.note),
                }
            })
            .collect();

        let payload = ExportPayload {
            app: "FFXIVPunch".to_string(),
            format_version: 1,
            exported_at: Local::now().to_rfc3339(),
            sessions: rows,
        };
        let json =
            serde_json::to_string_pretty(&payload).map_err(|e| format!("序列化 JSON 失败: {e}"))?;
        fs::write(target_path, json).map_err(|e| format!("写入 JSON 导出文件失败: {e}"))?;
    }

    Ok(count)
}

pub fn save_asset_from_data_url(
    data_dir: &Path,
    file_stem: &str,
    data_url: &str,
) -> Result<String, String> {
    let (meta, b64) = data_url
        .split_once(',')
        .ok_or_else(|| "无效的图片数据格式".to_string())?;
    let ext = if meta.contains("image/webp") {
        "webp"
    } else if meta.contains("image/jpeg") || meta.contains("image/jpg") {
        "jpg"
    } else {
        "png"
    };

    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|e| format!("解码图片数据失败: {e}"))?;

    let assets_dir = data_dir.join("assets");
    fs::create_dir_all(&assets_dir).map_err(|e| format!("创建资源目录失败: {e}"))?;

    let rel_path = format!("assets/{file_stem}.{ext}");
    fs::write(data_dir.join(&rel_path), bytes).map_err(|e| format!("保存图片文件失败: {e}"))?;
    Ok(rel_path)
}

pub fn read_asset_as_data_url(data_dir: &Path, rel_path: &str) -> Option<String> {
    let full_path = data_dir.join(rel_path);
    let bytes = fs::read(&full_path).ok()?;
    let ext = full_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "webp" => "image/webp",
        "jpg" | "jpeg" => "image/jpeg",
        _ => "image/png",
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:{mime};base64,{encoded}"))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    if !src.exists() {
        return Ok(());
    }
    fs::create_dir_all(dst).map_err(|e| format!("创建目录失败 {}: {e}", dst.display()))?;
    for entry in fs::read_dir(src).map_err(|e| format!("读取目录失败 {}: {e}", src.display()))?
    {
        let entry = entry.map_err(|e| format!("遍历目录项失败: {e}"))?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path)
                .map_err(|e| format!("复制文件失败 {}: {e}", src_path.display()))?;
        }
    }
    Ok(())
}

/// 安全迁移数据缓存目录（使用 SQLite VACUUM INTO 一致性备份）
pub fn migrate_data_directory(state: &AppState, target_dir: PathBuf) -> Result<String, String> {
    let current_dir = state.current_data_dir();
    if current_dir == target_dir {
        return Ok(current_dir.to_string_lossy().to_string());
    }

    let app_dir = config::current_app_dir();
    if target_dir == app_dir {
        return Err("数据缓存目录不能与程序运行目录完全相同，请选择独立目录".to_string());
    }

    // 1. 校验目标目录写权限
    config::ensure_data_subdirs(&target_dir)?;
    let probe = target_dir.join(".write_test");
    fs::write(&probe, b"ok").map_err(|e| format!("目标目录不可写: {e}"))?;
    let _ = fs::remove_file(&probe);

    // 2. 持锁执行数据库一致性导出与切换
    let mut db_guard = state
        .db
        .lock()
        .map_err(|_| "获取数据库锁失败".to_string())?;
    let new_db_path = db_file_path(&target_dir);
    if new_db_path.exists() {
        let _ = fs::remove_file(&new_db_path);
    }
    db_guard.vacuum_into(&new_db_path)?;

    // 3. 复制资源与配置
    copy_dir_recursive(&current_dir.join("assets"), &target_dir.join("assets"))?;
    let current_settings = state.current_settings();
    config::save_settings(&target_dir, &current_settings)?;

    // 4. 更新 bootstrap.json 并切换内存中的连接和路径
    config::save_bootstrap_data_dir(&target_dir)?;
    let reopened = Database::open(&new_db_path)?;
    *db_guard = reopened;

    if let Ok(mut dir_guard) = state.data_dir.write() {
        *dir_guard = target_dir.clone();
    }

    Ok(target_dir.to_string_lossy().to_string())
}
