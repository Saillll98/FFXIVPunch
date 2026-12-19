use crate::core::state_machine::AppState;
use crate::models::LiveStatus;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

pub const MAIN_TRAY_ID: &str = "main-tray";

fn format_hms(duration_ms: i64) -> String {
    let total_sec = (duration_ms.max(0) / 1000) as u64;
    let h = total_sec / 3600;
    let m = (total_sec % 3600) / 60;
    let s = total_sec % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

fn build_tray_menu(app: &AppHandle, live: &LiveStatus) -> tauri::Result<Menu<tauri::Wry>> {
    let status_text = if live.is_online {
        let elapsed = live
            .session_start_time
            .map(|start| chrono::Utc::now().timestamp_millis() - start)
            .unwrap_or(0);
        format!("状态：已登录 (已在线 {})", format_hms(elapsed))
    } else {
        "状态：未登录".to_string()
    };

    let today_text = format!("今日工时：{}", format_hms(live.today_total_duration_ms));

    let status_item = MenuItem::with_id(app, "tray-status", status_text, false, None::<&str>)?;
    let today_item = MenuItem::with_id(app, "tray-today", today_text, false, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let show_item = MenuItem::with_id(app, "tray-show", "打开主界面", true, None::<&str>)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "tray-quit", "退出 FFXIVPunch", true, None::<&str>)?;

    Menu::with_items(
        app,
        &[
            &status_item,
            &today_item,
            &sep1,
            &show_item,
            &sep2,
            &quit_item,
        ],
    )
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn init_tray(app: &AppHandle, state: Arc<AppState>) -> tauri::Result<()> {
    let live = state.get_live_status();
    let menu = build_tray_menu(app, &live)?;

    let mut builder = TrayIconBuilder::with_id(MAIN_TRAY_ID)
        .menu(&menu)
        .tooltip("FFXIVPunch - 未登录")
        .show_menu_on_left_click(false)
        .on_menu_event({
            let state_clone = Arc::clone(&state);
            move |app_handle, event| match event.id.as_ref() {
                "tray-show" => show_main_window(app_handle),
                "tray-quit" => {
                    state_clone.force_close_active_session(Some(app_handle), "user_quit");
                    app_handle.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}

pub fn refresh_tray_menu(app: &AppHandle, live: &LiveStatus) {
    if let Some(tray) = app.tray_by_id(MAIN_TRAY_ID) {
        if let Ok(menu) = build_tray_menu(app, live) {
            let _ = tray.set_menu(Some(menu));
        }
        let tooltip = if live.is_online {
            format!(
                "FFXIVPunch - 游戏中 | 今日 {}",
                format_hms(live.today_total_duration_ms)
            )
        } else {
            format!(
                "FFXIVPunch - 未登录 | 今日 {}",
                format_hms(live.today_total_duration_ms)
            )
        };
        let _ = tray.set_tooltip(Some(tooltip));
    }
}
