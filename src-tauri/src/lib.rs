mod commands;
mod config;
mod core;
mod models;
mod platform;

use std::sync::{Arc, Mutex};

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager};

use crate::commands::AppState;
use crate::config::WorkspacePaths;
use crate::core::metrics::MetricsCollector;

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let workspace = WorkspacePaths::detect();
    let app_state = AppState {
        workspace,
        metrics: Arc::new(Mutex::new(MetricsCollector::new())),
        startup_notice: Mutex::new(None),
    };

    tauri::Builder::default()
        .manage(app_state)
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .setup(|app| {
            let show_item = MenuItem::with_id(app, "show", "Open WebDevDock", true, None::<&str>)?;
            let start_all_item = MenuItem::with_id(
                app,
                "stack_start",
                "Start All (Nginx + PHP)",
                true,
                None::<&str>,
            )?;
            let stop_all_item = MenuItem::with_id(
                app,
                "stack_stop",
                "Stop All (Nginx + PHP)",
                true,
                None::<&str>,
            )?;
            let start_nginx_item =
                MenuItem::with_id(app, "nginx_start", "Start Nginx", true, None::<&str>)?;
            let restart_nginx_item =
                MenuItem::with_id(app, "nginx_restart", "Restart Nginx", true, None::<&str>)?;
            let stop_nginx_item =
                MenuItem::with_id(app, "nginx_stop", "Stop Nginx", true, None::<&str>)?;
            let hide_item = MenuItem::with_id(app, "hide", "Hide to Tray", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit WebDevDock", true, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[
                    &show_item,
                    &start_all_item,
                    &stop_all_item,
                    &start_nginx_item,
                    &restart_nginx_item,
                    &stop_nginx_item,
                    &hide_item,
                    &quit_item,
                ],
            )?;

            let mut tray_builder = TrayIconBuilder::with_id("webdevdock-tray")
                .menu(&menu)
                .tooltip("WebDevDock — Local Server Control Panel")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "stack_start" | "stack_stop" => {
                        let cmd = event.id.as_ref().trim_start_matches("stack_").to_string();
                        let ws = app.state::<AppState>().workspace.clone();
                        tauri::async_runtime::spawn_blocking(move || {
                            let settings = ws.load_settings();
                            if cmd == "start" {
                                let _ = crate::core::stack::start_stack(&ws, &settings, true, true);
                            } else {
                                let _ = crate::core::stack::stop_stack(&ws);
                            }
                        });
                    }
                    "nginx_start" | "nginx_restart" | "nginx_stop" => {
                        let cmd = event.id.as_ref().trim_start_matches("nginx_").to_string();
                        let ws = app.state::<AppState>().workspace.clone();
                        tauri::async_runtime::spawn_blocking(move || {
                            let _ = crate::core::nginx::toggle_nginx(&ws, &cmd);
                        });
                    }
                    "hide" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.hide();
                        }
                    }
                    "quit" => {
                        let ws = app.state::<AppState>().workspace.clone();
                        let settings = ws.load_settings();
                        if settings.startup.stop_services_on_quit {
                            let handle = app.clone();
                            tauri::async_runtime::spawn_blocking(move || {
                                let _ = crate::core::stack::stop_stack(&ws);
                                handle.exit(0);
                            });
                        } else {
                            app.exit(0);
                        }
                    }
                    _ => {}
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

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app)?;

            // Non-blocking startup auto-start for Nginx & PHP FastCGI
            let auto_ws = app.state::<AppState>().workspace.clone();
            let auto_handle = app.handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                if let Some(res) = crate::core::stack::run_startup_autostart(&auto_ws) {
                    if let Ok(mut guard) = auto_handle.state::<AppState>().startup_notice.lock() {
                        *guard = Some(res.clone());
                    }
                    let _ = auto_handle.emit("startup-autostart-done", &res);
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_workspace_info,
            commands::get_system_status,
            commands::list_projects,
            commands::get_settings,
            commands::save_settings,
            commands::read_config_file,
            commands::write_config_file,
            commands::get_nginx_logs,
            commands::get_project_logs,
            commands::open_folder,
            commands::open_url,
            commands::open_app,
            commands::open_system_tool,
            commands::consume_startup_notice,
            commands::toggle_all_services,
            commands::toggle_nginx,
            commands::toggle_php,
            commands::toggle_db_service,
            commands::toggle_project_runtime,
            commands::create_project,
            commands::delete_project,
            commands::fix_project,
            commands::generate_root_ca,
            commands::generate_project_ssl,
            commands::create_database,
            commands::test_db_connection,
            commands::setup_composer,
            commands::setup_nvm,
            commands::fix_path,
            commands::run_maintenance,
        ])
        .run(tauri::generate_context!())
        .expect("error while running WebDevDock");
}
