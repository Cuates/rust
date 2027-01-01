pub mod commands;
pub mod error;
pub mod history;
pub mod loose;
pub mod models;
pub mod process;
pub mod subtitle;
pub mod work;

use crate::models::AppState;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Emitter, Manager};
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

/// Tauri event emitted when the SQLite history database fails to initialize.
pub const EVENT_DB_INIT_FAILED: &str = "db-init-failed";

/// Label Tauri gives the window in `tauri.conf.json` when none is set.
pub const MAIN_WINDOW_LABEL: &str = "main";
/// How long the page gets to show the window before the backend does it.
pub const WINDOW_SHOW_FALLBACK: std::time::Duration = std::time::Duration::from_secs(3);

/// Set once the user closes the window, so the show fallback never brings it back.
static CLOSING: AtomicBool = AtomicBool::new(false);

/// Visibility stays out of the saved window state: the plugin would show the window before the
/// page has applied its theme, flashing the native default colors.
fn window_state_flags() -> StateFlags {
    StateFlags::all() - StateFlags::VISIBLE
}

pub fn app_builder<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        .manage(AppState::default())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(window_state_flags())
                .build(),
        )
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let handle = app.handle().clone();

            // Install a panic hook that logs the panic info before crashing.
            std::panic::set_hook(Box::new({
                let handle = handle.clone();
                move |info| {
                    tracing::error!("FATAL PANIC: {}", info);
                    crate::process::append_log(&handle, format!("  | [FATAL] PANIC: {}", info));
                    crate::process::flush_log_writer(&handle);
                }
            }));

            // Initialize the SQLite history database.
            let state = handle.state::<AppState>();
            // The page is not loaded yet, so an event emitted here would be lost. The message is
            // kept in the state and the page asks for it with `get_history_notice`.
            match crate::history::init_db_recovering(&handle) {
                Ok((conn, notice)) => {
                    *state.db.blocking_lock() = Some(conn);
                    if let Some(msg) = notice {
                        tracing::error!("{}", msg);
                        *state.db_notice.lock().unwrap_or_else(|e| e.into_inner()) = Some(msg);
                    }
                }
                Err(e) => {
                    tracing::error!("Failed to initialize history database: {:?}", e);
                    let msg = format!("The processing history is unavailable: {}", e);
                    *state.db_notice.lock().unwrap_or_else(|e| e.into_inner()) = Some(msg.clone());
                    let _ = handle.emit(EVENT_DB_INIT_FAILED, msg);
                }
            }

            // The page normally shows the window once its theme is applied. If it fails to load
            // or throws first, show the window anyway so the app is never running hidden.
            let fallback_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(WINDOW_SHOW_FALLBACK).await;
                if let Some(window) = fallback_handle.get_webview_window(MAIN_WINDOW_LABEL)
                    && !CLOSING.load(Ordering::SeqCst)
                    && !window.is_visible().unwrap_or(true)
                {
                    tracing::warn!("Page did not show the window in time; showing it");
                    let _ = window.show();
                }
            });

            Ok(())
        })
        // Fix C-1: handle close on the event thread without blocking sleep.
        // The async cleanup is spawned to avoid freezing the native event loop.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();

                // Save the size and position first, then hide the window so closing feels instant
                // while the cleanup below finishes out of sight.
                CLOSING.store(true, Ordering::SeqCst);
                if let Err(e) = window.app_handle().save_window_state(window_state_flags()) {
                    tracing::warn!("Could not save the window state: {}", e);
                }
                let _ = window.hide();

                let window_clone = window.clone();
                tauri::async_runtime::spawn(async move {
                    // Signal cancellation and stop any running children.
                    if let Some(state) = window_clone.try_state::<AppState>() {
                        let mut session = state.process.lock().await;
                        session.cancel.cancel();
                        for (_, child) in session.children.drain() {
                            let _ = child.kill();
                        }
                    }

                    // Bounded wait (does NOT block the event thread): in-flight workers see the
                    // cancellation and drop their own temporary files.
                    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

                    // Delete what the session still tracks, then once more for anything a
                    // late worker registered in the meantime. Only tracked paths are touched.
                    for _ in 0..2 {
                        if let Some(state) = window_clone.try_state::<AppState>() {
                            let mut session = state.process.lock().await;
                            for path in session.session_output_files.drain(..) {
                                if path.exists() {
                                    let _ = std::fs::remove_file(&path);
                                }
                            }
                            commands::remove_empty_tmp_dirs(&session.tmp_dirs);
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    }

                    let _ = window_clone.destroy();
                });
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::process_mkv_directory,
            commands::abort_mkv_directory_processing,
            commands::check_folder_reports,
            commands::get_directory_stats,
            commands::get_sidecar_version,
            commands::initialize_session_log,
            commands::check_session_log,
            commands::read_session_log,
            commands::save_log_file,
            commands::get_history_count,
            commands::clear_processing_history,
            commands::get_history_notice,
            commands::read_report_file,
        ])
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("error")),
        )
        .with_target(false)
        .with_thread_ids(false)
        .init();

    app_builder(tauri::Builder::default())
        .run(tauri::generate_context!())
        .expect("Failed to launch application");
}

#[cfg(test)]
#[cfg(not(target_os = "windows"))] // Fix Windows headless WebView2 issues
mod integration_tests {
    use super::*;

    #[test]
    fn test_app_builder_creates_successfully() {
        let builder = tauri::test::mock_builder();

        // This exercises the Tauri Builder setup path — specifically that
        // all .manage(), .plugin(), and .invoke_handler() calls succeed and
        // produce a valid AppHandle without panicking.
        //
        // Note: setup() does not run in mock context, so the SQLite DB
        // will be None. Per-command DB access is tested in test_history_commands.
        let app = app_builder(builder)
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .expect("Failed to build mock app");

        let state = app.state::<crate::models::AppState>();

        let db_lock = state.db.blocking_lock();
        assert!(
            db_lock.is_none(),
            "Database should be uninitialized before setup runs"
        );
    }
}
