#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

use market_analysis_tauri::commands::*;
use tauri::Manager;

fn main() {
    env_logger::init();
    
    tauri::Builder::default()
        .setup(|app| {
            #[cfg(debug_assertions)]
            {
                let window = app.get_webview_window("main").unwrap();
                window.open_devtools();
            }
            
            let app_handle = app.handle();
            let state = market_analysis_tauri::AppState::new();
            app.manage(state);
            
            Ok(())
        })
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            greet,
            create_backtest,
            start_backtest,
            pause_backtest,
            resume_backtest,
            stop_backtest,
            get_backtest_status,
            get_backtest_result,
            get_backtest_list,
            delete_backtest,
            generate_simulated_data,
            import_data_from_csv,
            export_data_to_csv,
            get_available_symbols,
            get_data_series,
            calculate_indicator,
            run_strategy,
            get_strategy_list,
            save_strategy,
            delete_strategy,
            get_system_stats,
            get_storage_info,
            clear_cache,
            get_datasource_list,
            get_datasource,
            save_datasource,
            delete_datasource,
            test_datasource_connection,
            update_health_check_config,
            update_circuit_breaker_config,
            update_failover_config,
            update_alert_config,
            add_validation_rule,
            remove_validation_rule,
            reset_circuit_breaker,
            get_datasource_statistics,
            reset_datasource_statistics,
            download_klines,
            download_and_store_klines,
            get_stored_symbols,
            delete_stored_symbol,
            get_klines_data,
            download_klines_with_fallback,
            download_and_store_klines_with_fallback,
            batch_download_and_store,
            import_json_data,
            check_download_environment,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
