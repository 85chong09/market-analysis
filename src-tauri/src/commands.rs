use crate::*;
use chrono::Utc;
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::{Emitter, State, Window};
use uuid::Uuid;

#[tauri::command]
pub fn greet(name: &str) -> String {
    format!("Hello, {}! Welcome to Market Analysis System.", name)
}

#[tauri::command]
pub fn create_backtest(
    state: State<'_, Arc<AppState>>,
    config: BacktestConfig,
) -> Result<Uuid, String> {
    let id = Uuid::new_v4();
    
    let backtest = BacktestState {
        id,
        name: config.name.clone(),
        status: BacktestStatus::Pending,
        config: Some(config),
        result: None,
        progress: 0.0,
        created_at: Utc::now(),
        started_at: None,
        completed_at: None,
        error: None,
    };
    
    state.backtests.insert(id, backtest);
    
    Ok(id)
}

#[tauri::command]
pub async fn start_backtest(
    state: State<'_, Arc<AppState>>,
    window: Window,
    backtest_id: Uuid,
) -> Result<(), String> {
    let mut backtest = state.backtests
        .get_mut(&backtest_id)
        .ok_or_else(|| format!("Backtest not found: {}", backtest_id))?;
    
    if backtest.status == BacktestStatus::Running {
        return Err(format!("Backtest is already running: {}", backtest_id));
    }
    
    backtest.status = BacktestStatus::Running;
    backtest.started_at = Some(Utc::now());
    backtest.progress = 0.0;
    
    drop(backtest);
    
    let state_clone = Arc::clone(state.inner());
    let window_clone = window.clone();
    
    tokio::spawn(async move {
        if let Err(e) = run_backtest_task(Arc::clone(&state_clone), window_clone.clone(), backtest_id).await {
            if let Some(mut backtest) = state_clone.backtests.get_mut(&backtest_id) {
                backtest.status = BacktestStatus::Error;
                backtest.error = Some(e.to_string());
            }
            let _ = window_clone.emit(
                "backtest-error",
                BacktestErrorEvent {
                    backtest_id,
                    error: e.to_string(),
                },
            );
        }
    });
    
    Ok(())
}

async fn run_backtest_task(
    state: Arc<AppState>,
    window: Window,
    backtest_id: Uuid,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    for i in 0..=100 {
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
        
        if let Some(mut backtest) = state.backtests.get_mut(&backtest_id) {
            if backtest.status == BacktestStatus::Stopped {
                break;
            }
            
            if backtest.status == BacktestStatus::Paused {
                while backtest.status == BacktestStatus::Paused {
                    tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
                }
                continue;
            }
            
            backtest.progress = i as f64 / 100.0;
        }
        
        let _ = window.emit(
            "backtest-progress",
            BacktestProgressEvent {
                backtest_id,
                progress: i as f64 / 100.0,
            },
        );
    }
    
    if let Some(mut backtest) = state.backtests.get_mut(&backtest_id) {
        if backtest.status != BacktestStatus::Stopped {
            backtest.status = BacktestStatus::Completed;
            backtest.progress = 1.0;
            backtest.completed_at = Some(Utc::now());
            backtest.result = Some(BacktestResult {
                total_return: 0.15,
                annualized_return: 0.12,
                sharpe_ratio: 1.5,
                sortino_ratio: 2.0,
                max_drawdown: 0.1,
                max_drawdown_duration: 30,
                win_rate: 0.6,
                profit_factor: 1.8,
                total_trades: 100,
                winning_trades: 60,
                losing_trades: 40,
                avg_win: 200.0,
                avg_loss: -150.0,
                avg_holding_period: 86400,
                final_equity: 1150000.0,
                equity_curve: vec![],
                trade_history: vec![],
            });
        }
    }
    
    let _ = window.emit(
        "backtest-completed",
        BacktestCompletedEvent {
            backtest_id,
            success: true,
        },
    );
    
    Ok(())
}

#[tauri::command]
pub fn pause_backtest(state: State<'_, Arc<AppState>>, backtest_id: Uuid) -> Result<(), String> {
    let mut backtest = state.backtests
        .get_mut(&backtest_id)
        .ok_or_else(|| format!("Backtest not found: {}", backtest_id))?;
    
    if backtest.status != BacktestStatus::Running {
        return Err(format!("Backtest is not running: {}", backtest_id));
    }
    
    backtest.status = BacktestStatus::Paused;
    
    Ok(())
}

#[tauri::command]
pub fn resume_backtest(state: State<'_, Arc<AppState>>, backtest_id: Uuid) -> Result<(), String> {
    let mut backtest = state.backtests
        .get_mut(&backtest_id)
        .ok_or_else(|| format!("Backtest not found: {}", backtest_id))?;
    
    if backtest.status != BacktestStatus::Paused {
        return Err(format!("Backtest is not paused: {}", backtest_id));
    }
    
    backtest.status = BacktestStatus::Running;
    
    Ok(())
}

#[tauri::command]
pub fn stop_backtest(state: State<'_, Arc<AppState>>, backtest_id: Uuid) -> Result<(), String> {
    let mut backtest = state.backtests
        .get_mut(&backtest_id)
        .ok_or_else(|| format!("Backtest not found: {}", backtest_id))?;
    
    backtest.status = BacktestStatus::Stopped;
    
    Ok(())
}

#[tauri::command]
pub fn get_backtest_status(state: State<'_, Arc<AppState>>, backtest_id: Uuid) -> Result<BacktestStatusResponse, String> {
    let backtest = state.backtests
        .get(&backtest_id)
        .ok_or_else(|| format!("Backtest not found: {}", backtest_id))?;
    
    Ok(BacktestStatusResponse {
        id: backtest.id,
        status: backtest.status.clone(),
        progress: backtest.progress,
        name: backtest.name.clone(),
        created_at: backtest.created_at.to_rfc3339(),
        started_at: backtest.started_at.map(|t| t.to_rfc3339()),
        completed_at: backtest.completed_at.map(|t| t.to_rfc3339()),
        error: backtest.error.clone(),
    })
}

#[tauri::command]
pub fn get_backtest_result(state: State<'_, Arc<AppState>>, backtest_id: Uuid) -> Result<Option<BacktestResult>, String> {
    let backtest = state.backtests
        .get(&backtest_id)
        .ok_or_else(|| format!("Backtest not found: {}", backtest_id))?;
    
    Ok(backtest.result.clone())
}

#[tauri::command]
pub fn get_backtest_list(state: State<'_, Arc<AppState>>) -> Vec<BacktestListItem> {
    state.backtests
        .iter()
        .map(|entry| BacktestListItem {
            id: entry.id,
            name: entry.name.clone(),
            status: entry.status.clone(),
            progress: entry.progress,
            created_at: entry.created_at.to_rfc3339(),
            total_return: entry.result.as_ref().map(|r| r.total_return),
            sharpe_ratio: entry.result.as_ref().map(|r| r.sharpe_ratio),
            max_drawdown: entry.result.as_ref().map(|r| r.max_drawdown),
        })
        .collect()
}

#[tauri::command]
pub fn delete_backtest(state: State<'_, Arc<AppState>>, backtest_id: Uuid) -> Result<(), String> {
    state.backtests
        .remove(&backtest_id)
        .ok_or_else(|| format!("Backtest not found: {}", backtest_id))?;
    
    Ok(())
}

#[tauri::command]
pub fn generate_simulated_data(
    state: State<'_, Arc<AppState>>,
    symbol: String,
    start_date: String,
    end_date: String,
    interval: String,
) -> Result<(), String> {
    Ok(())
}

#[tauri::command]
pub fn import_data_from_csv(
    state: State<'_, Arc<AppState>>,
    file_path: String,
    symbol: String,
) -> Result<(), String> {
    Ok(())
}

#[tauri::command]
pub fn export_data_to_csv(
    state: State<'_, Arc<AppState>>,
    symbol: String,
    output_path: String,
) -> Result<(), String> {
    Ok(())
}

#[tauri::command]
pub fn get_available_symbols(state: State<'_, Arc<AppState>>) -> Vec<SymbolInfo> {
    vec![
        SymbolInfo {
            symbol: "AAPL".to_string(),
            name: "Apple Inc.".to_string(),
            market: "NASDAQ".to_string(),
            instrument_type: InstrumentType::Stock,
            available_from: "2000-01-01".to_string(),
            available_to: "2025-12-31".to_string(),
            resolution: vec!["1m".to_string(), "5m".to_string(), "15m".to_string(), "1h".to_string(), "1d".to_string()],
        },
        SymbolInfo {
            symbol: "MSFT".to_string(),
            name: "Microsoft Corporation".to_string(),
            market: "NASDAQ".to_string(),
            instrument_type: InstrumentType::Stock,
            available_from: "2000-01-01".to_string(),
            available_to: "2025-12-31".to_string(),
            resolution: vec!["1m".to_string(), "5m".to_string(), "15m".to_string(), "1h".to_string(), "1d".to_string()],
        },
    ]
}

#[tauri::command]
pub fn get_data_series(
    state: State<'_, Arc<AppState>>,
    symbol: String,
    start_date: String,
    end_date: String,
    resolution: String,
) -> Result<Vec<DataPoint>, String> {
    let mut points = Vec::new();
    let mut price: f64 = 100.0;
    
    let mut rng = rand::thread_rng();
    for i in 0..100 {
        let change = (rng.gen::<f64>() - 0.5) * 0.05;
        let open = price;
        let close = open * (1.0 + change);
        let high = open.max(close) * (1.0 + rng.gen::<f64>() * 0.01);
        let low = open.min(close) * (1.0 - rng.gen::<f64>() * 0.01);
        let volume = (rng.gen::<u64>() % 1000000) + 10000;
        
        points.push(DataPoint {
            timestamp: format!("2024-01-{:02}", i + 1),
            open,
            high,
            low,
            close,
            volume,
        });
        
        price = close;
    }
    
    Ok(points)
}

#[tauri::command]
pub fn calculate_indicator(
    state: State<'_, Arc<AppState>>,
    indicator_type: String,
    data: Vec<f64>,
    params: std::collections::HashMap<String, String>,
) -> Result<Vec<f64>, String> {
    let window = params.get("window")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(14);
    
    let mut result = vec![f64::NAN; data.len()];
    
    if data.len() >= window {
        for i in window - 1..data.len() {
            let slice = &data[i - window + 1..=i];
            let sum: f64 = slice.iter().sum();
            result[i] = sum / window as f64;
        }
    }
    
    Ok(result)
}

#[tauri::command]
pub fn run_strategy(
    state: State<'_, Arc<AppState>>,
    strategy_id: Uuid,
    backtest_config: BacktestConfig,
) -> Result<Uuid, String> {
    create_backtest(state, backtest_config)
}

#[tauri::command]
pub fn get_strategy_list(state: State<'_, Arc<AppState>>) -> Vec<StrategyInfo> {
    state.strategies
        .iter()
        .map(|entry| entry.value().clone())
        .collect()
}

#[tauri::command]
pub fn save_strategy(
    state: State<'_, Arc<AppState>>,
    mut strategy: StrategyInfo,
) -> Result<Uuid, String> {
    if strategy.id.is_nil() {
        strategy.id = Uuid::new_v4();
        strategy.created_at = Utc::now();
    }
    strategy.updated_at = Utc::now();
    
    let id = strategy.id;
    state.strategies.insert(id, strategy);
    
    Ok(id)
}

#[tauri::command]
pub fn delete_strategy(state: State<'_, Arc<AppState>>, strategy_id: Uuid) -> Result<(), String> {
    state.strategies
        .remove(&strategy_id)
        .ok_or_else(|| format!("Strategy not found: {}", strategy_id))?;
    
    Ok(())
}

#[tauri::command]
pub fn get_system_stats(state: State<'_, Arc<AppState>>) -> SystemStats {
    SystemStats {
        total_backtests: state.backtests.len(),
        running_backtests: state.backtests
            .iter()
            .filter(|e| e.status == BacktestStatus::Running)
            .count(),
        total_strategies: state.strategies.len(),
        total_symbols: state.symbols.len(),
        memory_usage_bytes: 0,
        storage_usage_bytes: 0,
        storage_available_bytes: 0,
        cpu_usage_percent: 0.0,
    }
}

#[tauri::command]
pub fn get_storage_info(state: State<'_, Arc<AppState>>) -> StorageInfo {
    StorageInfo {
        total_size_bytes: 1024 * 1024 * 1024 * 100,
        used_size_bytes: 1024 * 1024 * 1024 * 10,
        available_size_bytes: 1024 * 1024 * 1024 * 90,
        tier_info: vec![
            TierInfo {
                tier_name: "Memory".to_string(),
                total_size_bytes: 1024 * 1024 * 1024 * 8,
                used_size_bytes: 1024 * 1024 * 1024,
                object_count: 100,
                hit_rate: 0.95,
            },
            TierInfo {
                tier_name: "SSD".to_string(),
                total_size_bytes: 1024 * 1024 * 1024 * 100,
                used_size_bytes: 1024 * 1024 * 1024 * 10,
                object_count: 1000,
                hit_rate: 0.5,
            },
        ],
    }
}

#[tauri::command]
pub fn clear_cache(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestProgressEvent {
    pub backtest_id: Uuid,
    pub progress: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestCompletedEvent {
    pub backtest_id: Uuid,
    pub success: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestErrorEvent {
    pub backtest_id: Uuid,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestStatusResponse {
    pub id: Uuid,
    pub status: BacktestStatus,
    pub progress: f64,
    pub name: String,
    pub created_at: String,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestListItem {
    pub id: Uuid,
    pub name: String,
    pub status: BacktestStatus,
    pub progress: f64,
    pub created_at: String,
    pub total_return: Option<f64>,
    pub sharpe_ratio: Option<f64>,
    pub max_drawdown: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataPoint {
    pub timestamp: String,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveDataSourceRequest {
    pub id: Option<Uuid>,
    pub name: String,
    pub description: String,
    pub usage_type: DataSourceUsage,
    pub config: serde_json::Value,
    pub script: String,
}

#[tauri::command]
pub fn get_datasource_list(
    state: State<'_, Arc<AppState>>,
    usage_type: Option<String>,
) -> Vec<DataSourceListItem> {
    state
        .datasources
        .iter()
        .filter(|entry| {
            if let Some(ref ut) = usage_type {
                match ut.as_str() {
                    "backtest" => entry.usage_type == DataSourceUsage::Backtest,
                    "live" => entry.usage_type == DataSourceUsage::Live,
                    _ => true,
                }
            } else {
                true
            }
        })
        .map(|entry| DataSourceListItem {
            id: entry.id,
            name: entry.name.clone(),
            description: entry.description.clone(),
            source_type: entry.source_type.clone(),
            usage_type: entry.usage_type.clone(),
            status: entry.status.clone(),
            last_test_at: entry.last_test_at.map(|t| t.to_rfc3339()),
            last_error: entry.last_error.clone(),
            created_at: entry.created_at.to_rfc3339(),
        })
        .collect()
}

#[tauri::command]
pub fn get_datasource(
    state: State<'_, Arc<AppState>>,
    id: Uuid,
) -> Result<DataSource, String> {
    state
        .datasources
        .get(&id)
        .map(|entry| entry.clone())
        .ok_or_else(|| format!("DataSource not found: {}", id))
}

#[tauri::command]
pub fn save_datasource(
    state: State<'_, Arc<AppState>>,
    request: SaveDataSourceRequest,
) -> Result<Uuid, String> {
    let id = request.id.unwrap_or_else(Uuid::new_v4);
    let now = Utc::now();
    
    let existing = state.datasources.get(&id);
    let source_type = existing
        .map(|e| e.source_type.clone())
        .unwrap_or(DataSourceType::Custom);
    let created_at = existing
        .map(|e| e.created_at)
        .unwrap_or(now);
    
    let datasource = DataSource {
        id,
        name: request.name,
        description: request.description,
        source_type,
        usage_type: request.usage_type,
        config: request.config,
        script: request.script,
        status: ConnectionStatus::Unknown,
        last_test_at: None,
        last_error: None,
        created_at,
        updated_at: now,
    };
    
    state.datasources.insert(id, datasource);
    
    Ok(id)
}

#[tauri::command]
pub fn delete_datasource(
    state: State<'_, Arc<AppState>>,
    id: Uuid,
) -> Result<(), String> {
    let entry = state
        .datasources
        .get(&id)
        .ok_or_else(|| format!("DataSource not found: {}", id))?;
    
    if entry.source_type == DataSourceType::Builtin {
        return Err("Cannot delete builtin datasource".to_string());
    }
    
    state.datasources.remove(&id);
    
    Ok(())
}

#[tauri::command]
pub async fn test_datasource_connection(
    state: State<'_, Arc<AppState>>,
    id: Uuid,
    script: Option<String>,
) -> Result<ConnectionTestResult, String> {
    let datasource = state
        .datasources
        .get(&id)
        .ok_or_else(|| format!("DataSource not found: {}", id))?;
    
    let script_to_run = script.unwrap_or_else(|| datasource.script.clone());
    
    let result = execute_python_script(&script_to_run).await;
    
    drop(datasource);
    
    if let Some(mut ds) = state.datasources.get_mut(&id) {
        ds.last_test_at = Some(Utc::now());
        if result.success {
            ds.status = ConnectionStatus::Connected;
            ds.last_error = None;
        } else {
            ds.status = ConnectionStatus::Error;
            ds.last_error = Some(result.message.clone());
        }
        ds.updated_at = Utc::now();
    }
    
    Ok(result)
}

async fn execute_python_script(script: &str) -> ConnectionTestResult {
    let temp_dir = match std::env::temp_dir().to_str() {
        Some(dir) => dir.to_string(),
        None => {
            return ConnectionTestResult {
                success: false,
                message: "Failed to get temp directory".to_string(),
                output: String::new(),
            };
        }
    };
    
    let script_path = format!("{}/datasource_test_{}.py", temp_dir, uuid::Uuid::new_v4());
    
    if let Err(e) = std::fs::write(&script_path, script) {
        return ConnectionTestResult {
            success: false,
            message: format!("Failed to write script: {}", e),
            output: String::new(),
        };
    }
    
    let output = tokio::process::Command::new("python")
        .arg(&script_path)
        .output()
        .await;
    
    let _ = std::fs::remove_file(&script_path);
    
    match output {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout).to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            let combined_output = format!("STDOUT:\n{}\n\nSTDERR:\n{}", stdout, stderr);
            
            if output.status.success() && stdout.trim().contains("SUCCESS") {
                ConnectionTestResult {
                    success: true,
                    message: "Connection successful".to_string(),
                    output: combined_output,
                }
            } else {
                let error_msg = if stdout.contains("FAILED:") {
                    stdout
                        .lines()
                        .find(|l| l.starts_with("FAILED:"))
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| "Connection failed".to_string())
                } else if !stderr.is_empty() {
                    stderr.lines().next().unwrap_or("Unknown error").to_string()
                } else {
                    "Connection failed".to_string()
                };
                
                ConnectionTestResult {
                    success: false,
                    message: error_msg,
                    output: combined_output,
                }
            }
        }
        Err(e) => {
            if e.kind() == std::io::ErrorKind::NotFound {
                ConnectionTestResult {
                    success: false,
                    message: "Python not found in PATH. Please install Python and add it to PATH.".to_string(),
                    output: format!("IO Error: {}", e),
                }
            } else {
                ConnectionTestResult {
                    success: false,
                    message: format!("Failed to execute Python: {}", e),
                    output: format!("IO Error: {}", e),
                }
            }
        }
    }
}
