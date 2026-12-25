//! Nexus Client — точка входа Tauri-приложения.
//!
//! Слой намеренно тонкий: вся логика в `nexus-core`, здесь только регистрация
//! команд, состояние и события для фронтенда.

mod commands;
mod error;
mod state;
mod system;

use state::AppState;
use tauri::Manager;

pub fn run() {
    // Логи лаунчера: NEXUS_LOG=debug для подробностей.
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("nexus_client_lib=info,nexus_core=info,warn"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let state = AppState::new().map_err(|e| -> Box<dyn std::error::Error> {
                Box::new(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    format!("не удалось инициализировать состояние: {e}"),
                ))
            })?;
            tracing::info!("данные лаунчера: {}", state.paths.root().display());
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // система
            commands::system::bootstrap,
            commands::system::system_snapshot,
            commands::system::recommend_settings,
            commands::system::java_runtimes,
            commands::system::validate_java_path,
            commands::system::install_java,
            commands::system::cancel_operation,
            commands::system::reveal_in_finder,
            commands::system::export_diagnostics,
            commands::system::clean_temp,
            commands::system::storage_usage,
            // версии и лоадеры
            commands::versions::fetch_versions,
            commands::versions::installed_versions,
            commands::versions::install_version,
            commands::versions::cancel_install,
            commands::versions::cancel_all,
            commands::versions::verify_version,
            commands::versions::remove_version,
            commands::versions::loader_builds,
            commands::versions::install_loader,
            // авторизация
            commands::auth::set_client_id,
            commands::auth::begin_login,
            commands::auth::cancel_login,
            commands::auth::refresh_session,
            commands::auth::current_session,
            commands::auth::logout,
            commands::auth::list_accounts,
            commands::auth::set_active_account,
            commands::auth::remove_account,
            commands::auth::minecraft_profile,
            commands::auth::has_stored_token,
            // профили и запуск
            commands::instances::list_instances,
            commands::instances::save_instance,
            commands::instances::create_instance,
            commands::instances::delete_instance,
            commands::instances::launch,
            commands::instances::kill_game,
            commands::instances::game_status,
            commands::instances::preview_launch,
            // моды
            commands::mods::list_mods,
            commands::mods::toggle_mod,
            commands::mods::delete_mod,
            commands::mods::import_mod,
            commands::mods::search_mods,
            commands::mods::install_mod,
            commands::mods::backup_mods,
            commands::mods::mod_sanity_check,
            // настройки, серверы, статистика, логи, новости
            commands::misc::get_settings,
            commands::misc::save_settings,
            commands::misc::list_servers,
            commands::misc::save_server,
            commands::misc::toggle_server_favorite,
            commands::misc::delete_server,
            commands::misc::touch_server,
            commands::misc::history,
            commands::misc::stats,
            commands::misc::list_screenshots,
            commands::misc::list_logs,
            commands::misc::read_log,
            commands::misc::fetch_news,
        ])
        .run(tauri::generate_context!())
        .expect("ошибка при запуске Nexus Client");
}
