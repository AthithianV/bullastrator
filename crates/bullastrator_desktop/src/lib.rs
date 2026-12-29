use bullastrator_core::state::AppState;
use bullastrator_core::utils::keychain::initialize_encryption_key;
use tauri::{Emitter, Manager, WindowEvent};
use tauri_plugin_deep_link::DeepLinkExt;

#[cfg(debug_assertions)]
fn build_log_plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    use tauri_plugin_log::{RotationStrategy, Target, TargetKind, log::LevelFilter};

    tauri_plugin_log::Builder::new()
        .clear_targets()
        .target(Target::new(TargetKind::Stdout))
        .target(Target::new(TargetKind::LogDir { file_name: None }))
        .target(Target::new(TargetKind::Webview))
        .rotation_strategy(RotationStrategy::KeepSome(5))
        .max_file_size(5_000_000)
        .level(LevelFilter::Info)
        .level_for("bullastrator_core", LevelFilter::Debug)
        .level_for("bullastrator_lib", LevelFilter::Debug)
        .level_for("bullmq", LevelFilter::Debug)
        .build()
}

const MIN_WINDOW_WIDTH: f64 = 900.0;
const MIN_WINDOW_HEIGHT: f64 = 600.0;

pub mod commands;

pub use commands::audit_log_command::*;
pub use commands::connection_command::*;
pub use commands::folder_command::*;
pub use commands::job_command::*;
pub use commands::queue_command::*;
pub use commands::settings_command::*;
pub use commands::tab_command::*;
pub use commands::workspace_command::*;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if let Err(error) = initialize_encryption_key() {
        eprintln!("{error}");
        std::process::exit(1);
    }
    let app_state = match tauri::async_runtime::block_on(async {
        let pool = bullastrator_storage::initialize_database(false)
            .await
            .map_err(|error| format!("Failed to initialize database: {error}"))?;
        let state = AppState::new(pool)
            .await
            .map_err(|error| format!("Failed to initialize application state: {error}"))?;
        state
            .initialize_default_desktop_user()
            .await
            .map_err(|error| format!("Failed to initialize default desktop user: {error}"))?;
        Ok::<AppState, String>(state)
    }) {
        Ok(state) => state,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    };

    let builder = tauri::Builder::default();
    #[cfg(debug_assertions)]
    let builder = builder.plugin(build_log_plugin());

    if let Err(error) = builder
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_process::init())
        .on_window_event(|window, event| {
            if let WindowEvent::Focused(true) = event {
                let _ = window.emit("resume-focus", ());
            }
        })
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
            }

            for arg in args {
                if arg.starts_with("bullastrator://") {
                    // Logic to process the URL (Refactor this into a helper function)
                    #[cfg(debug_assertions)]
                    tauri_plugin_log::log::info!("Deep link ARG: {}", arg);
                }
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(app_state.clone())
        .setup(|app| {
            let handle_for_deep_link = app.handle().clone();
            let handle_for_db = app.handle().clone();

            #[cfg(target_os = "macos")]
            {
                use tauri::{LogicalPosition, TitleBarStyle, WebviewUrl, WebviewWindowBuilder};
                // macOS: native titlebar
                WebviewWindowBuilder::new(
                    &handle_for_db,
                    "main",
                    WebviewUrl::App("index.html".into()),
                )
                .title("")
                .decorations(true)
                .title_bar_style(TitleBarStyle::Overlay)
                .hidden_title(true)
                .traffic_light_position(LogicalPosition::new(16.0, 20.0))
                .min_inner_size(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT)
                .maximized(true)
                // .visible(false)
                .build()?;
            }

            #[cfg(not(target_os = "macos"))]
            {
                // Windows/Linux: custom titlebar
                use tauri::{WebviewUrl, WebviewWindowBuilder};
                WebviewWindowBuilder::new(
                    &handle_for_db,
                    "main",
                    WebviewUrl::App("index.html".into()),
                )
                .title("Bullastrator")
                .decorations(false)
                .transparent(false)
                .min_inner_size(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT)
                .maximized(true)
                // .visible(false)
                .build()?;
            }

            // let handle_clone = handle_for_deep_link.clone();
            handle_for_deep_link.deep_link().on_open_url(move |event| {
                #[cfg(debug_assertions)]
                for url in event.urls() {
                    tauri_plugin_log::log::info!("Deep link URL: {}", url);
                }
                #[cfg(not(debug_assertions))]
                let _ = event.urls();
            });

            let args: Vec<String> = std::env::args().collect();
            if args.len() > 1 && args[1].starts_with("bullastrator://") {
                #[cfg(debug_assertions)]
                tauri_plugin_log::log::info!("Deep link ARG: {}", args[1]);
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Connection Commands
            create_connection,
            update_connection,
            delete_connection,
            get_connection,
            get_all_connections,
            start_health_check,
            test_redis_connection,
            // Workspace Commands
            create_workspace,
            get_all_workspaces,
            get_workspace_by_id,
            get_active_workspace,
            set_active_workspace,
            update_workspace,
            delete_workspace,
            // Queue Commands
            sync_all_queue_names,
            get_all_queues_by_connection,
            get_all_queues_by_workspace,
            pause_queue,
            obliterate_queue,
            get_queue_details,
            get_queue_workers,
            get_queue_metrics,
            // Tabs Commands
            create_tab,
            update_tab,
            delete_tab,
            get_tab,
            get_all_tabs,
            reorder_tabs,
            set_active_tab,
            get_active_tab,
            get_jobs_data,
            // Job Commands
            get_jobs_in_queue,
            get_job_count_in_queue,
            add_job_to_queue,
            update_job_data,
            retry_failed_jobs,
            retry_all_failed_jobs,
            retry_filtered_jobs,
            promote_jobs,
            promote_all_jobs,
            promote_filtered_jobs,
            delete_jobs,
            delete_all_jobs,
            delete_filtered_jobs,
            get_jobs_by_id,
            get_job_logs,
            // Folder Commands
            create_folder,
            get_all_folders,
            get_folder_by_id,
            update_folder,
            delete_folder,
            toggle_queue_in_folder,
            reorder_folder_queues,
            reorder_folders,
            get_queues_for_folder,
            // Settings Commands
            set_app_zoom,
            show_main_window,
            // Audit Log Commands
            get_audit_logs,
            clear_audit_logs,
        ])
        .run(tauri::generate_context!())
    {
        eprintln!("error while running tauri application: {error}");
        std::process::exit(1);
    }
}
