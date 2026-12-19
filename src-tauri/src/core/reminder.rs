use crate::db::Database;
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

pub const STATE_KEY_LAST_REMINDED_WORKDAY: &str = "last_reminded_workday";

pub fn format_minutes_human(minutes: u32) -> String {
    let h = minutes / 60;
    let m = minutes % 60;
    if h > 0 && m > 0 {
        format!("{h} 小时 {m} 分钟")
    } else if h > 0 {
        format!("{h} 小时")
    } else {
        format!("{m} 分钟")
    }
}

/// 检查并在满足条件时发送当日工时提醒（每个逻辑日仅触发一次）
pub fn check_and_trigger_reminder(
    app: &AppHandle,
    db: &Database,
    current_workday: &str,
    today_duration_ms: i64,
    limit_minutes: u32,
    now_ms: i64,
) -> bool {
    if limit_minutes == 0 {
        return false;
    }

    let limit_ms = (limit_minutes as i64) * 60 * 1000;
    if today_duration_ms < limit_ms {
        return false;
    }

    if let Ok(Some(last_reminded)) = db.get_state(STATE_KEY_LAST_REMINDED_WORKDAY) {
        if last_reminded == current_workday {
            return false;
        }
    }

    let _ = db.set_state(STATE_KEY_LAST_REMINDED_WORKDAY, current_workday, now_ms);
    let human = format_minutes_human(limit_minutes);
    let body = format!("光之战士，今日已连续或累计上班满 {human} 啦，记得起身活动休息一下~");

    let _ = app
        .notification()
        .builder()
        .title("FFXIVPunch 工时提醒")
        .body(&body)
        .show();

    let _ = app.emit(
        "punch://reminder-triggered",
        serde_json::json!({
            "workday": current_workday,
            "limitMinutes": limit_minutes,
            "message": body
        }),
    );
    true
}

pub fn send_test_notification(app: &AppHandle) -> Result<(), String> {
    app.notification()
        .builder()
        .title("FFXIVPunch 测试通知")
        .body("通知通道工作正常！当日游戏时长超过设定阈值时将通过此处提醒您。")
        .show()
        .map_err(|e| format!("发送测试通知失败: {e}"))
}
