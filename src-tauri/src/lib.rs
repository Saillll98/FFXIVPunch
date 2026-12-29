pub mod commands;
pub mod config;
pub mod core;
pub mod db;
pub mod io;
pub mod models;
pub mod tray;

use crate::core::power;
use crate::core::state_machine::{self, AppState};
use std::sync::Arc;
use tauri::{Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_state = AppState::initialize().expect("初始化 FFXIVPunch 核心状态失败");
    let start_minimized_arg = std::env::args().any(|arg| arg == "--minimized");

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main_window(app);
        }))
        .manage(Arc::clone(&app_state))
        .setup({
            let state = Arc::clone(&app_state);
            move |app| {
                let handle = app.handle().clone();

                // 若带 --minimized 启动且设置允许启动时最小化，则直接驻留托盘
                if start_minimized_arg && state.current_settings().general.start_minimized {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.hide();
                    }
                }

                // 发布版启动自检：若配置开启了开机自启，自动校验并补写/校正 Windows 注册表自启项
                // 防止 NSIS 覆盖升级卸载旧版时清除自启项，或更换安装目录后路径失效
                #[cfg(not(debug_assertions))]
                if state.current_settings().general.auto_start {
                    let _ = commands::sync_autostart(&handle, true, &state.current_data_dir());
                }

                // 初始化系统托盘
                tray::init_tray(&handle, Arc::clone(&state))?;

                // 启动后台进程轮询循环
                state_machine::spawn_monitor_loop(handle.clone(), Arc::clone(&state));

                // 启动 Windows 休眠/睡眠/关机监听
                let power_state = Arc::clone(&state);
                let power_handle = handle.clone();
                power::spawn_power_listener(move |reason| {
                    power_state.force_close_active_session(Some(&power_handle), reason);
                });

                Ok(())
            }
        })
        .on_window_event({
            let state = Arc::clone(&app_state);
            move |window, event| {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    if state.current_settings().general.close_to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    } else {
                        state.force_close_active_session(Some(window.app_handle()), "window_close");
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_month_overview,
            commands::get_live_status,
            commands::create_manual_session,
            commands::update_session,
            commands::delete_session,
            commands::get_settings,
            commands::update_settings,
            commands::get_runtime_info,
            commands::get_assets_data,
            commands::upload_avatar,
            commands::upload_background,
            commands::clear_background,
            commands::migrate_data_dir,
            commands::preview_import,
            commands::execute_import,
            commands::export_data,
            commands::send_test_notification,
            commands::open_local_directory,
            commands::check_for_updates,
            commands::download_and_install_update,
            commands::get_raid_overview,
            commands::create_raid_duty,
            commands::update_raid_duty,
            commands::delete_raid_duty,
            commands::create_raid_session,
            commands::update_raid_session,
            commands::delete_raid_session,
            commands::get_todo_overview,
            commands::create_todo_item,
            commands::update_todo_item,
            commands::toggle_todo_item,
            commands::delete_todo_item,
            commands::reset_todo_cycle,
            commands::reorder_todo_items,
        ])
        .run(tauri::generate_context!())
        .expect("运行 FFXIVPunch Tauri 应用时出错");
}
