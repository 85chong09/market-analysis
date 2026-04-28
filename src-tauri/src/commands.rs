use crate::*;
use chrono::Utc;
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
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
pub fn clear_cache(_state: State<'_, Arc<AppState>>) -> Result<(), String> {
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
    pub health_check_config: Option<HealthCheckConfig>,
    pub circuit_breaker_config: Option<CircuitBreakerConfig>,
    pub failover_config: Option<FailoverConfig>,
    pub alert_config: Option<AlertConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateHealthCheckConfigRequest {
    pub datasource_id: Uuid,
    pub config: HealthCheckConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCircuitBreakerConfigRequest {
    pub datasource_id: Uuid,
    pub config: CircuitBreakerConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateFailoverConfigRequest {
    pub datasource_id: Uuid,
    pub config: FailoverConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateAlertConfigRequest {
    pub datasource_id: Uuid,
    pub config: AlertConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddValidationRuleRequest {
    pub datasource_id: Uuid,
    pub rule: DataValidationRule,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoveValidationRuleRequest {
    pub datasource_id: Uuid,
    pub rule_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcknowledgeAlertRequest {
    pub alert_id: Uuid,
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
        .map(|entry| {
            let health_status = match entry.circuit_breaker_status.state {
                CircuitBreakerState::Open => "Open",
                CircuitBreakerState::HalfOpen => "HalfOpen",
                CircuitBreakerState::Closed => {
                    if entry.status == ConnectionStatus::Connected {
                        "Healthy"
                    } else if entry.status == ConnectionStatus::Degraded {
                        "Degraded"
                    } else {
                        "Unknown"
                    }
                }
            };
            
            DataSourceListItem {
                id: entry.id,
                name: entry.name.clone(),
                description: entry.description.clone(),
                source_type: entry.source_type.clone(),
                usage_type: entry.usage_type.clone(),
                status: entry.status.clone(),
                last_test_at: entry.last_test_at.map(|t| t.to_rfc3339()),
                last_error: entry.last_error.clone(),
                created_at: entry.created_at.to_rfc3339(),
                health_status: health_status.to_string(),
                data_quality_score: Some(entry.data_quality.overall_score),
                error_rate: entry.statistics.error_rate,
                role: entry.failover_config.role.clone(),
                priority: entry.failover_config.priority,
            }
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

fn default_health_check_config() -> HealthCheckConfig {
    HealthCheckConfig {
        enabled: true,
        interval_seconds: 60,
        timeout_seconds: 30,
        failure_threshold: 3,
        success_threshold: 2,
    }
}

fn default_health_check_status() -> HealthCheckStatus {
    HealthCheckStatus {
        last_check_at: None,
        last_success_at: None,
        last_failure_at: None,
        consecutive_failures: 0,
        consecutive_successes: 0,
        avg_response_time_ms: None,
        last_response_time_ms: None,
    }
}

fn default_circuit_breaker_config() -> CircuitBreakerConfig {
    CircuitBreakerConfig {
        enabled: true,
        failure_threshold: 5,
        recovery_timeout_seconds: 60,
        half_open_max_calls: 3,
    }
}

fn default_circuit_breaker_status() -> CircuitBreakerStatus {
    CircuitBreakerStatus {
        state: CircuitBreakerState::Closed,
        state_changed_at: chrono::Utc::now(),
        failure_count: 0,
        success_count_in_half_open: 0,
    }
}

fn default_failover_config() -> FailoverConfig {
    FailoverConfig {
        enabled: false,
        role: DataSourceRole::Primary,
        priority: 100,
        failover_to: None,
        auto_failback: true,
        failback_delay_seconds: 300,
    }
}

fn default_failover_status() -> FailoverStatus {
    FailoverStatus {
        is_active: false,
        failed_over_at: None,
        failed_over_from: None,
        failback_scheduled_at: None,
    }
}

fn default_data_quality_metrics() -> DataQualityMetrics {
    DataQualityMetrics {
        completeness_score: 1.0,
        accuracy_score: 1.0,
        timeliness_score: 1.0,
        consistency_score: 1.0,
        overall_score: 1.0,
        last_updated: chrono::Utc::now(),
    }
}

fn default_statistics() -> Statistics {
    Statistics {
        total_requests: 0,
        successful_requests: 0,
        failed_requests: 0,
        total_data_points: 0,
        total_bytes_received: 0,
        avg_response_time_ms: 0.0,
        min_response_time_ms: f64::MAX,
        max_response_time_ms: 0.0,
        request_rate_per_minute: 0.0,
        error_rate: 0.0,
        stats_started_at: chrono::Utc::now(),
        last_request_at: None,
    }
}

fn default_alert_config() -> AlertConfig {
    AlertConfig {
        enabled: true,
        on_connection_failure: true,
        on_data_quality_degradation: true,
        on_high_latency: true,
        latency_threshold_ms: 5000,
        data_quality_threshold: 0.7,
        notification_channels: vec![],
    }
}

#[tauri::command]
pub fn save_datasource(
    state: State<'_, Arc<AppState>>,
    request: SaveDataSourceRequest,
) -> Result<Uuid, String> {
    let id = request.id.unwrap_or_else(Uuid::new_v4);
    let now = Utc::now();
    
    let (source_type, created_at, health_config, health_status, 
         cb_config, cb_status, fo_config, fo_status,
         data_quality, stats, alert_config, rules) = 
        match state.datasources.get(&id) {
            Some(existing) => (
                existing.source_type.clone(),
                existing.created_at,
                request.health_check_config.unwrap_or_else(|| existing.health_check_config.clone()),
                existing.health_check_status.clone(),
                request.circuit_breaker_config.unwrap_or_else(|| existing.circuit_breaker_config.clone()),
                existing.circuit_breaker_status.clone(),
                request.failover_config.unwrap_or_else(|| existing.failover_config.clone()),
                existing.failover_status.clone(),
                existing.data_quality.clone(),
                existing.statistics.clone(),
                request.alert_config.unwrap_or_else(|| existing.alert_config.clone()),
                existing.validation_rules.clone(),
            ),
            None => (
                DataSourceType::Custom,
                now,
                request.health_check_config.unwrap_or_else(default_health_check_config),
                default_health_check_status(),
                request.circuit_breaker_config.unwrap_or_else(default_circuit_breaker_config),
                default_circuit_breaker_status(),
                request.failover_config.unwrap_or_else(default_failover_config),
                default_failover_status(),
                default_data_quality_metrics(),
                default_statistics(),
                request.alert_config.unwrap_or_else(default_alert_config),
                vec![],
            ),
        };
    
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
        health_check_config: health_config,
        health_check_status: health_status,
        circuit_breaker_config: cb_config,
        circuit_breaker_status: cb_status,
        failover_config: fo_config,
        failover_status: fo_status,
        data_quality,
        statistics: stats,
        alert_config,
        validation_rules: rules,
    };
    
    state.datasources.insert(id, datasource);
    
    Ok(id)
}

#[tauri::command]
pub fn update_health_check_config(
    state: State<'_, Arc<AppState>>,
    request: UpdateHealthCheckConfigRequest,
) -> Result<(), String> {
    let mut datasource = state
        .datasources
        .get_mut(&request.datasource_id)
        .ok_or_else(|| format!("DataSource not found: {}", request.datasource_id))?;
    
    datasource.health_check_config = request.config;
    datasource.updated_at = Utc::now();
    
    Ok(())
}

#[tauri::command]
pub fn update_circuit_breaker_config(
    state: State<'_, Arc<AppState>>,
    request: UpdateCircuitBreakerConfigRequest,
) -> Result<(), String> {
    let mut datasource = state
        .datasources
        .get_mut(&request.datasource_id)
        .ok_or_else(|| format!("DataSource not found: {}", request.datasource_id))?;
    
    datasource.circuit_breaker_config = request.config;
    datasource.updated_at = Utc::now();
    
    Ok(())
}

#[tauri::command]
pub fn update_failover_config(
    state: State<'_, Arc<AppState>>,
    request: UpdateFailoverConfigRequest,
) -> Result<(), String> {
    let mut datasource = state
        .datasources
        .get_mut(&request.datasource_id)
        .ok_or_else(|| format!("DataSource not found: {}", request.datasource_id))?;
    
    datasource.failover_config = request.config;
    datasource.updated_at = Utc::now();
    
    Ok(())
}

#[tauri::command]
pub fn update_alert_config(
    state: State<'_, Arc<AppState>>,
    request: UpdateAlertConfigRequest,
) -> Result<(), String> {
    let mut datasource = state
        .datasources
        .get_mut(&request.datasource_id)
        .ok_or_else(|| format!("DataSource not found: {}", request.datasource_id))?;
    
    datasource.alert_config = request.config;
    datasource.updated_at = Utc::now();
    
    Ok(())
}

#[tauri::command]
pub fn add_validation_rule(
    state: State<'_, Arc<AppState>>,
    request: AddValidationRuleRequest,
) -> Result<Uuid, String> {
    let mut datasource = state
        .datasources
        .get_mut(&request.datasource_id)
        .ok_or_else(|| format!("DataSource not found: {}", request.datasource_id))?;
    
    let rule_id = request.rule.id;
    datasource.validation_rules.push(request.rule);
    datasource.updated_at = Utc::now();
    
    Ok(rule_id)
}

#[tauri::command]
pub fn remove_validation_rule(
    state: State<'_, Arc<AppState>>,
    request: RemoveValidationRuleRequest,
) -> Result<(), String> {
    let mut datasource = state
        .datasources
        .get_mut(&request.datasource_id)
        .ok_or_else(|| format!("DataSource not found: {}", request.datasource_id))?;
    
    let initial_len = datasource.validation_rules.len();
    datasource.validation_rules.retain(|r| r.id != request.rule_id);
    
    if datasource.validation_rules.len() == initial_len {
        return Err(format!("Validation rule not found: {}", request.rule_id));
    }
    
    datasource.updated_at = Utc::now();
    
    Ok(())
}

#[tauri::command]
pub fn reset_circuit_breaker(
    state: State<'_, Arc<AppState>>,
    datasource_id: Uuid,
) -> Result<(), String> {
    let mut datasource = state
        .datasources
        .get_mut(&datasource_id)
        .ok_or_else(|| format!("DataSource not found: {}", datasource_id))?;
    
    datasource.circuit_breaker_status = CircuitBreakerStatus {
        state: CircuitBreakerState::Closed,
        state_changed_at: Utc::now(),
        failure_count: 0,
        success_count_in_half_open: 0,
    };
    datasource.health_check_status.consecutive_failures = 0;
    datasource.status = ConnectionStatus::Unknown;
    datasource.updated_at = Utc::now();
    
    Ok(())
}

#[tauri::command]
pub fn get_datasource_statistics(
    state: State<'_, Arc<AppState>>,
    datasource_id: Uuid,
) -> Result<Statistics, String> {
    let datasource = state
        .datasources
        .get(&datasource_id)
        .ok_or_else(|| format!("DataSource not found: {}", datasource_id))?;
    
    Ok(datasource.statistics.clone())
}

#[tauri::command]
pub fn reset_datasource_statistics(
    state: State<'_, Arc<AppState>>,
    datasource_id: Uuid,
) -> Result<(), String> {
    let mut datasource = state
        .datasources
        .get_mut(&datasource_id)
        .ok_or_else(|| format!("DataSource not found: {}", datasource_id))?;
    
    datasource.statistics = Statistics {
        total_requests: 0,
        successful_requests: 0,
        failed_requests: 0,
        total_data_points: 0,
        total_bytes_received: 0,
        avg_response_time_ms: 0.0,
        min_response_time_ms: f64::MAX,
        max_response_time_ms: 0.0,
        request_rate_per_minute: 0.0,
        error_rate: 0.0,
        stats_started_at: Utc::now(),
        last_request_at: None,
    };
    datasource.updated_at = Utc::now();
    
    Ok(())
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
    
    let start_time = std::time::Instant::now();
    let result = execute_python_script(&script_to_run).await;
    let elapsed_ms = start_time.elapsed().as_millis() as u64;
    
    let result_with_time = ConnectionTestResult {
        success: result.success,
        message: result.message,
        output: result.output,
        response_time_ms: elapsed_ms,
    };
    
    drop(datasource);
    
    if let Some(mut ds) = state.datasources.get_mut(&id) {
        ds.last_test_at = Some(Utc::now());
        ds.health_check_status.last_check_at = Some(Utc::now());
        ds.health_check_status.last_response_time_ms = Some(elapsed_ms as f64);
        
        if result_with_time.success {
            ds.status = ConnectionStatus::Connected;
            ds.last_error = None;
            ds.health_check_status.last_success_at = Some(Utc::now());
            ds.health_check_status.consecutive_successes += 1;
            ds.health_check_status.consecutive_failures = 0;
            
            if let Some(avg) = ds.health_check_status.avg_response_time_ms {
                ds.health_check_status.avg_response_time_ms = Some((avg + elapsed_ms as f64) / 2.0);
            } else {
                ds.health_check_status.avg_response_time_ms = Some(elapsed_ms as f64);
            }
            
            ds.statistics.successful_requests += 1;
            ds.statistics.total_requests += 1;
            
            if ds.circuit_breaker_status.state == CircuitBreakerState::HalfOpen {
                ds.circuit_breaker_status.success_count_in_half_open += 1;
                if ds.circuit_breaker_status.success_count_in_half_open >= ds.circuit_breaker_config.half_open_max_calls {
                    ds.circuit_breaker_status.state = CircuitBreakerState::Closed;
                    ds.circuit_breaker_status.failure_count = 0;
                    ds.circuit_breaker_status.success_count_in_half_open = 0;
                    ds.circuit_breaker_status.state_changed_at = Utc::now();
                }
            }
            
            update_statistics(&mut ds.statistics, elapsed_ms, true);
        } else {
            ds.status = ConnectionStatus::Error;
            ds.last_error = Some(result_with_time.message.clone());
            ds.health_check_status.last_failure_at = Some(Utc::now());
            ds.health_check_status.consecutive_failures += 1;
            ds.health_check_status.consecutive_successes = 0;
            ds.statistics.failed_requests += 1;
            ds.statistics.total_requests += 1;
            
            if ds.circuit_breaker_config.enabled {
                ds.circuit_breaker_status.failure_count += 1;
                if ds.circuit_breaker_status.failure_count >= ds.circuit_breaker_config.failure_threshold {
                    ds.circuit_breaker_status.state = CircuitBreakerState::Open;
                    ds.circuit_breaker_status.state_changed_at = Utc::now();
                }
            }
            
            update_statistics(&mut ds.statistics, elapsed_ms, false);
        }
        
        ds.updated_at = Utc::now();
    }
    
    Ok(result_with_time)
}

fn update_statistics(stats: &mut Statistics, response_time_ms: u64, success: bool) {
    let rt = response_time_ms as f64;
    
    if success {
        stats.min_response_time_ms = stats.min_response_time_ms.min(rt);
        stats.max_response_time_ms = stats.max_response_time_ms.max(rt);
        
        let total = stats.successful_requests as f64;
        if total > 0.0 {
            stats.avg_response_time_ms = ((stats.avg_response_time_ms * (total - 1.0)) + rt) / total;
        }
    }
    
    if stats.total_requests > 0 {
        stats.error_rate = stats.failed_requests as f64 / stats.total_requests as f64;
    }
    
    stats.last_request_at = Some(Utc::now());
}

async fn execute_python_script(script: &str) -> ConnectionTestResult {
    let temp_dir = match std::env::temp_dir().to_str() {
        Some(dir) => dir.to_string(),
        None => {
            return ConnectionTestResult {
                success: false,
                message: "Failed to get temp directory".to_string(),
                output: String::new(),
                response_time_ms: 0,
            };
        }
    };
    
    let script_path = format!("{}/datasource_test_{}.py", temp_dir, uuid::Uuid::new_v4());
    
    if let Err(e) = std::fs::write(&script_path, script) {
        return ConnectionTestResult {
            success: false,
            message: format!("Failed to write script: {}", e),
            output: String::new(),
            response_time_ms: 0,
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
                    response_time_ms: 0,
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
                    response_time_ms: 0,
                }
            }
        }
        Err(e) => {
            if e.kind() == std::io::ErrorKind::NotFound {
                ConnectionTestResult {
                    success: false,
                    message: "Python not found in PATH. Please install Python and add it to PATH.".to_string(),
                    output: format!("IO Error: {}", e),
                    response_time_ms: 0,
                }
            } else {
                ConnectionTestResult {
                    success: false,
                    message: format!("Failed to execute Python: {}", e),
                    output: format!("IO Error: {}", e),
                    response_time_ms: 0,
                }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadKlinesRequest {
    pub datasource: String,
    pub symbol: String,
    pub interval: String,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub count: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadKlinesResult {
    pub success: bool,
    pub message: String,
    pub symbol: Option<String>,
    pub interval: Option<String>,
    pub count: Option<usize>,
    pub columns: Option<Vec<String>>,
    pub data_sample: Option<Vec<serde_json::Value>>,
    pub raw_output: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredSymbolInfo {
    pub symbol: String,
    pub name: Option<String>,
    pub instrument_type: String,
    pub intervals: Vec<String>,
    pub earliest_date: Option<String>,
    pub latest_date: Option<String>,
    pub total_records: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KLineDataItem {
    pub timestamp: String,
    pub symbol: String,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: u64,
    pub turnover: Option<f64>,
}

fn find_downloader_script() -> Option<std::path::PathBuf> {
    let current_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    
    let candidates = vec![
        current_dir.join("data_downloader.py"),
        current_dir.parent().map(|p| p.join("data_downloader.py")).unwrap_or_else(|| PathBuf::from("")),
        current_dir.join("..").join("data_downloader.py"),
    ];
    
    for candidate in candidates {
        if candidate.exists() {
            return Some(candidate);
        }
    }
    
    None
}

#[tauri::command]
pub async fn download_klines(
    request: DownloadKlinesRequest,
) -> Result<DownloadKlinesResult, String> {
    let downloader_path = match find_downloader_script() {
        Some(path) => path,
        None => {
            return Ok(DownloadKlinesResult {
                success: false,
                message: "数据下载脚本不存在，请确保 data_downloader.py 在项目目录中".to_string(),
                symbol: None,
                interval: None,
                count: None,
                columns: None,
                data_sample: None,
                raw_output: None,
            });
        }
    };
    
    let mut args = vec![
        "download".to_string(),
        request.datasource.clone(),
        request.symbol.clone(),
        request.interval.clone(),
    ];
    
    if let Some(start) = &request.start_date {
        args.push(start.clone());
    } else {
        args.push("".to_string());
    }
    
    if let Some(end) = &request.end_date {
        args.push(end.clone());
    } else {
        args.push("".to_string());
    }
    
    if let Some(count) = request.count {
        args.push(count.to_string());
    }
    
    let output = tokio::process::Command::new("python")
        .arg(&downloader_path)
        .args(&args)
        .output()
        .await
        .map_err(|e| format!("执行Python脚本失败: {}", e))?;
    
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    
    if !output.status.success() {
        let error_msg = if !stderr.is_empty() { stderr } else { stdout.clone() };
        return Ok(DownloadKlinesResult {
            success: false,
            message: format!("下载失败: {}", error_msg),
            symbol: None,
            interval: None,
            count: None,
            columns: None,
            data_sample: None,
            raw_output: Some(stdout),
        });
    }
    
    match serde_json::from_str::<serde_json::Value>(&stdout) {
        Ok(json) => {
            let success = json.get("success").and_then(|v| v.as_bool()).unwrap_or(false);
            let message = json.get("message").and_then(|v| v.as_str()).unwrap_or("").to_string();
            
            if !success {
                return Ok(DownloadKlinesResult {
                    success: false,
                    message,
                    symbol: None,
                    interval: None,
                    count: None,
                    columns: None,
                    data_sample: None,
                    raw_output: Some(stdout),
                });
            }
            
            let symbol = json.get("symbol").and_then(|v| v.as_str()).map(|s| s.to_string());
            let interval = json.get("interval").and_then(|v| v.as_str()).map(|s| s.to_string());
            let count = json.get("count").and_then(|v| v.as_u64()).map(|c| c as usize);
            
            let columns = json.get("columns")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect());
            
            let data_sample = if let Some(sample) = json.get("data_sample").and_then(|v| v.as_array()) {
                Some(sample.clone())
            } else if let Some(data) = json.get("data").and_then(|v| v.as_array()) {
                Some(data.iter().take(10).cloned().collect())
            } else {
                None
            };
            
            Ok(DownloadKlinesResult {
                success: true,
                message,
                symbol,
                interval,
                count,
                columns,
                data_sample,
                raw_output: Some(stdout),
            })
        }
        Err(e) => {
            Ok(DownloadKlinesResult {
                success: false,
                message: format!("解析JSON结果失败: {}\n输出: {}", e, stdout),
                symbol: None,
                interval: None,
                count: None,
                columns: None,
                data_sample: None,
                raw_output: Some(stdout),
            })
        }
    }
}

fn delete_symbol_data(
    state: &State<'_, Arc<AppState>>,
    symbol: &str,
    interval: &str,
) -> Result<(), String> {
    let storage_symbol = format!("{}_{}", symbol, interval);
    let data_dir = state.data_dir.join("market_data").join(&storage_symbol);
    
    if data_dir.exists() {
        std::fs::remove_dir_all(&data_dir)
            .map_err(|e| format!("删除数据目录失败: {}", e))?;
    }
    
    Ok(())
}

#[tauri::command]
pub async fn download_and_store_klines(
    state: State<'_, Arc<AppState>>,
    request: DownloadKlinesRequest,
) -> Result<DownloadKlinesResult, String> {
    let symbol = request.symbol.clone();
    let interval = request.interval.clone();
    
    let integrity_check = check_existing_data_integrity(&symbol, &interval, &state);
    
    let download_result = download_klines(request.clone()).await?;
    
    if !download_result.success {
        return Ok(download_result);
    }
    
    let raw_output = download_result.raw_output.as_ref()
        .ok_or_else(|| "缺少原始输出数据".to_string())?;
    
    let json: serde_json::Value = serde_json::from_str(raw_output)
        .map_err(|e| format!("解析JSON失败: {}", e))?;
    
    let data = if let Some(data_arr) = json.get("data").and_then(|v| v.as_array()) {
        data_arr.clone()
    } else {
        return Ok(DownloadKlinesResult {
            success: false,
            message: "JSON中缺少data字段".to_string(),
            symbol: download_result.symbol,
            interval: download_result.interval,
            count: download_result.count,
            columns: download_result.columns,
            data_sample: download_result.data_sample,
            raw_output: download_result.raw_output,
        });
    };
    
    let mut klines: Vec<arrow_data::KLine> = Vec::new();
    let symbol = download_result.symbol.as_ref().unwrap_or(&request.symbol);
    let interval = download_result.interval.as_ref().unwrap_or(&request.interval);
    
    for item in data {
        let timestamp_str = item.get("timestamp")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        
        let timestamp = parse_timestamp(timestamp_str);
        
        let open = item.get("open").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let high = item.get("high").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let low = item.get("low").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let close = item.get("close").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let volume = item.get("volume").and_then(|v| v.as_u64()).unwrap_or(0);
        let turnover = item.get("turnover").and_then(|v| v.as_f64());
        
        let mut kline = arrow_data::KLine::new(
            timestamp,
            format!("{}_{}", symbol, interval),
            open,
            high,
            low,
            close,
            volume,
        );
        
        if let Some(t) = turnover {
            kline = kline.with_turnover(t);
        }
        
        klines.push(kline);
    }
    
    if klines.is_empty() {
        return Ok(DownloadKlinesResult {
            success: false,
            message: "没有数据可存储".to_string(),
            symbol: download_result.symbol,
            interval: download_result.interval,
            count: download_result.count,
            columns: download_result.columns,
            data_sample: download_result.data_sample,
            raw_output: download_result.raw_output,
        });
    }
    
    let action: String;
    let existing_count = integrity_check.record_count;
    
    if integrity_check.exists && integrity_check.is_valid {
        action = "跳过".to_string();
        return Ok(DownloadKlinesResult {
            success: true,
            message: format!("数据已存在且完整 ({} 条)，跳过下载", existing_count),
            symbol: download_result.symbol,
            interval: download_result.interval,
            count: Some(existing_count),
            columns: download_result.columns,
            data_sample: download_result.data_sample,
            raw_output: download_result.raw_output,
        });
    } else {
        action = if integrity_check.exists { "替换".to_string() } else { "插入".to_string() };
        
        if integrity_check.exists {
            if let Err(e) = delete_symbol_data(&state, symbol, interval) {
                return Ok(DownloadKlinesResult {
                    success: false,
                    message: format!("删除旧数据失败: {}", e),
                    symbol: download_result.symbol,
                    interval: download_result.interval,
                    count: download_result.count,
                    columns: download_result.columns,
                    data_sample: download_result.data_sample,
                    raw_output: download_result.raw_output,
                });
            }
        }
    }
    
    let storage_symbol = format!("{}_{}", symbol, interval);
    
    match state.storage.store_klines(&storage_symbol, &klines) {
        Ok(_) => {
            Ok(DownloadKlinesResult {
                success: true,
                message: format!("[{}] 成功下载并存储 {} 条数据到 {} (原有: {} 条)", 
                    action, klines.len(), storage_symbol, existing_count),
                symbol: download_result.symbol,
                interval: download_result.interval,
                count: Some(klines.len()),
                columns: download_result.columns,
                data_sample: download_result.data_sample,
                raw_output: download_result.raw_output,
            })
        }
        Err(e) => {
            Ok(DownloadKlinesResult {
                success: false,
                message: format!("存储数据失败: {}", e),
                symbol: download_result.symbol,
                interval: download_result.interval,
                count: download_result.count,
                columns: download_result.columns,
                data_sample: download_result.data_sample,
                raw_output: download_result.raw_output,
            })
        }
    }
}

fn parse_timestamp(ts: &str) -> chrono::DateTime<chrono::Utc> {
    let ts = ts.trim();
    
    if ts.contains(' ') {
        if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(ts, "%Y-%m-%d %H:%M:%S") {
            return chrono::DateTime::from_naive_utc_and_offset(dt, chrono::Utc);
        }
        if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(ts, "%Y-%m-%d %H:%M") {
            return chrono::DateTime::from_naive_utc_and_offset(dt, chrono::Utc);
        }
    }
    
    if let Ok(dt) = chrono::NaiveDate::parse_from_str(ts, "%Y-%m-%d") {
        let time = chrono::NaiveTime::from_hms_opt(0, 0, 0).unwrap();
        return chrono::DateTime::from_naive_utc_and_offset(chrono::NaiveDateTime::new(dt, time), chrono::Utc);
    }
    
    if let Ok(ts_ns) = ts.parse::<i64>() {
        if ts_ns > 1_000_000_000_000 {
            if let Some(dt) = chrono::DateTime::from_timestamp_nanos(ts_ns).into() {
                return dt;
            }
        } else if ts_ns > 1_000_000_000 {
            if let Some(dt) = chrono::DateTime::from_timestamp_micros(ts_ns) {
                return dt;
            }
        } else {
            if let Some(dt) = chrono::DateTime::from_timestamp(ts_ns, 0) {
                return dt;
            }
        }
    }
    
    chrono::Utc::now()
}

#[tauri::command]
pub fn get_stored_symbols(state: State<'_, Arc<AppState>>) -> Vec<StoredSymbolInfo> {
    let mut symbol_map: std::collections::HashMap<String, StoredSymbolInfo> = std::collections::HashMap::new();
    
    let symbol_names = load_symbol_names_from_downloaded_data();
    
    let data_dir = state.data_dir.join("market_data");
    
    if let Ok(entries) = std::fs::read_dir(&data_dir) {
        for entry in entries.flatten() {
            if let Ok(file_type) = entry.file_type() {
                if file_type.is_dir() {
                    let symbol_dir = entry.path();
                    let symbol_name = entry.file_name().to_string_lossy().to_string();
                    
                    let mut intervals = Vec::new();
                    let mut total_records = 0;
                    
                    if let Ok(year_entries) = std::fs::read_dir(&symbol_dir) {
                        for year_entry in year_entries.flatten() {
                            if let Ok(ft) = year_entry.file_type() {
                                if ft.is_dir() {
                                    if let Ok(month_entries) = std::fs::read_dir(year_entry.path()) {
                                        for month_entry in month_entries.flatten() {
                                            if let Ok(mft) = month_entry.file_type() {
                                                if mft.is_dir() {
                                                    let arrow_file = month_entry.path().join("data.arrow");
                                                    if arrow_file.exists() {
                                                        if let Some((sym, interval)) = parse_symbol_interval(&symbol_name) {
                                                            if !intervals.contains(&interval) {
                                                                intervals.push(interval);
                                                            }
                                                        }
                                                        total_records += estimate_record_count(&arrow_file);
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    
                    if !intervals.is_empty() {
                        let (base_symbol, _) = parse_symbol_interval(&symbol_name).unwrap_or((symbol_name.clone(), "unknown".to_string()));
                        
                        let instrument_type = if base_symbol.starts_with('6') || base_symbol.len() == 6 && base_symbol.starts_with('5') {
                            if base_symbol.starts_with('5') {
                                "Fund".to_string()
                            } else {
                                "Stock".to_string()
                            }
                        } else if base_symbol.starts_with("sh") || base_symbol.starts_with("sz") {
                            if base_symbol.contains("511") || base_symbol.contains("159") {
                                "Fund".to_string()
                            } else {
                                "Stock".to_string()
                            }
                        } else {
                            "Unknown".to_string()
                        };
                        
                        let name = symbol_names.get(&base_symbol).cloned();
                        
                        if let Some(existing) = symbol_map.get_mut(&base_symbol) {
                            for interval in &intervals {
                                if !existing.intervals.contains(interval) {
                                    existing.intervals.push(interval.clone());
                                }
                            }
                            existing.total_records += total_records;
                        } else {
                            symbol_map.insert(base_symbol.clone(), StoredSymbolInfo {
                                symbol: base_symbol,
                                name,
                                instrument_type,
                                intervals: intervals.iter().map(|s| s.to_string()).collect(),
                                earliest_date: None,
                                latest_date: None,
                                total_records,
                            });
                        }
                    }
                }
            }
        }
    }
    
    let mut symbols: Vec<StoredSymbolInfo> = symbol_map.into_values().collect();
    symbols.sort_by(|a, b| a.symbol.cmp(&b.symbol));
    
    symbols
}

fn parse_symbol_interval(name: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = name.rsplitn(2, '_').collect();
    if parts.len() == 2 {
        let interval = parts[0].to_string();
        let symbol = parts[1].to_string();
        Some((symbol, interval))
    } else {
        None
    }
}

fn estimate_record_count(path: &std::path::Path) -> usize {
    match arrow_data::MemoryMappedArrowFile::new(path) {
        Ok(mut mmap) => {
            match mmap.read_all_batches() {
                Ok(batches) => batches.iter().map(|b| b.num_rows()).sum(),
                Err(_) => {
                    if let Ok(metadata) = std::fs::metadata(path) {
                        let size = metadata.len();
                        (size / 100) as usize
                    } else {
                        0
                    }
                }
            }
        }
        Err(_) => {
            if let Ok(metadata) = std::fs::metadata(path) {
                let size = metadata.len();
                (size / 100) as usize
            } else {
                0
            }
        }
    }
}

fn load_symbol_names_from_downloaded_data() -> std::collections::HashMap<String, String> {
    let mut names = std::collections::HashMap::new();
    
    if let Some(data_dir) = find_downloaded_data_dir() {
        let summary_file = data_dir.join("download_summary.json");
        if summary_file.exists() {
            if let Ok(content) = std::fs::read_to_string(&summary_file) {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                    if let Some(results) = json.get("results").and_then(|v| v.as_array()) {
                        for result in results {
                            if let Some(symbol) = result.get("symbol").and_then(|v| v.as_str()) {
                                if let Some(name) = result.get("name").and_then(|v| v.as_str()) {
                                    names.insert(symbol.to_string(), name.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
        
        if let Ok(entries) = std::fs::read_dir(&data_dir) {
            for entry in entries.flatten() {
                if let Ok(file_type) = entry.file_type() {
                    if file_type.is_file() {
                        let file_name = entry.file_name().to_string_lossy().to_string();
                        if file_name.ends_with(".json") && file_name != "download_summary.json" {
                            if let Ok(content) = std::fs::read_to_string(entry.path()) {
                                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                                    if let Some(symbol) = json.get("symbol").and_then(|v| v.as_str()) {
                                        if let Some(name) = json.get("symbol_name").and_then(|v| v.as_str()) {
                                            if !names.contains_key(symbol) {
                                                names.insert(symbol.to_string(), name.to_string());
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    
    names
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteSymbolResult {
    pub success: bool,
    pub message: String,
    pub symbol: String,
    pub deleted_intervals: Vec<String>,
}

#[tauri::command]
pub fn delete_stored_symbol(
    state: State<'_, Arc<AppState>>,
    symbol: String,
) -> DeleteSymbolResult {
    let data_dir = state.data_dir.join("market_data");
    let mut deleted_intervals = Vec::new();
    
    if let Ok(entries) = std::fs::read_dir(&data_dir) {
        for entry in entries.flatten() {
            if let Ok(file_type) = entry.file_type() {
                if file_type.is_dir() {
                    let dir_name = entry.file_name().to_string_lossy().to_string();
                    
                    if let Some((s, interval)) = parse_symbol_interval(&dir_name) {
                        if s == symbol {
                            let dir_path = entry.path();
                            
                            match std::fs::remove_dir_all(&dir_path) {
                                Ok(_) => {
                                    deleted_intervals.push(interval);
                                }
                                Err(e) => {
                                    return DeleteSymbolResult {
                                        success: false,
                                        message: format!("删除数据失败: {}", e),
                                        symbol: symbol.clone(),
                                        deleted_intervals,
                                    };
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    
    if deleted_intervals.is_empty() {
        DeleteSymbolResult {
            success: false,
            message: format!("未找到标的 {} 的数据", symbol),
            symbol,
            deleted_intervals,
        }
    } else {
        DeleteSymbolResult {
            success: true,
            message: format!("成功删除标的 {} 的 {} 个周期数据", symbol, deleted_intervals.len()),
            symbol,
            deleted_intervals,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetKlinesRequest {
    pub symbol: String,
    pub interval: String,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetKlinesResult {
    pub success: bool,
    pub message: String,
    pub symbol: String,
    pub interval: String,
    pub count: usize,
    pub data: Vec<KLineDataItem>,
}

#[tauri::command]
pub fn get_klines_data(
    state: State<'_, Arc<AppState>>,
    request: GetKlinesRequest,
) -> GetKlinesResult {
    let storage_symbol = format!("{}_{}", request.symbol, request.interval);
    
    let data_dir = state.data_dir.join("market_data").join(&storage_symbol);
    
    if !data_dir.exists() {
        return GetKlinesResult {
            success: false,
            message: format!("未找到标的 {} (周期 {}) 的数据", request.symbol, request.interval),
            symbol: request.symbol,
            interval: request.interval,
            count: 0,
            data: vec![],
        };
    }
    
    let mut all_klines = Vec::new();
    
    if let Ok(year_entries) = std::fs::read_dir(&data_dir) {
        for year_entry in year_entries.flatten() {
            if let Ok(ft) = year_entry.file_type() {
                if ft.is_dir() {
                    if let Ok(month_entries) = std::fs::read_dir(year_entry.path()) {
                        for month_entry in month_entries.flatten() {
                            if let Ok(mft) = month_entry.file_type() {
                                if mft.is_dir() {
                                    let arrow_file = month_entry.path().join("data.arrow");
                                    if arrow_file.exists() {
                                        match read_klines_from_arrow(&arrow_file, &request.start_date, &request.end_date) {
                                            Ok(mut klines) => {
                                                all_klines.append(&mut klines);
                                            }
                                            Err(e) => {
                                                eprintln!("读取Arrow文件失败: {}", e);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    
    all_klines.sort_by(|a, b| a.timestamp.cmp(&b.timestamp));
    
    GetKlinesResult {
        success: true,
        message: format!("成功获取 {} 条数据", all_klines.len()),
        symbol: request.symbol,
        interval: request.interval,
        count: all_klines.len(),
        data: all_klines,
    }
}

use arrow::array::{Float64Array, Int64Array, StringArray, TimestampMicrosecondArray, TimestampNanosecondArray, TimestampSecondArray, UInt64Array};
use arrow::record_batch::RecordBatch;

fn read_klines_from_arrow(
    path: &std::path::Path,
    start_date: &Option<String>,
    end_date: &Option<String>,
) -> Result<Vec<KLineDataItem>, Box<dyn std::error::Error>> {
    let mut mmap = arrow_data::MemoryMappedArrowFile::new(path)?;
    let batches = mmap.read_all_batches()?;
    
    let mut klines = Vec::new();
    
    for batch in batches {
        if let Some(parsed) = parse_batch_to_klines(&batch, start_date, end_date) {
            klines.extend(parsed);
        }
    }
    
    Ok(klines)
}

fn parse_batch_to_klines(
    batch: &RecordBatch,
    start_date: &Option<String>,
    end_date: &Option<String>,
) -> Option<Vec<KLineDataItem>> {
    let mut results = Vec::new();
    
    let num_rows = batch.num_rows();
    if num_rows == 0 {
        return None;
    }
    
    let schema = batch.schema();
    
    let timestamp_idx = schema.index_of("timestamp").ok()?;
    let symbol_idx = schema.index_of("symbol").ok()?;
    let open_idx = schema.index_of("open").ok()?;
    let high_idx = schema.index_of("high").ok()?;
    let low_idx = schema.index_of("low").ok()?;
    let close_idx = schema.index_of("close").ok()?;
    let volume_idx = schema.index_of("volume").ok();
    let turnover_idx = schema.index_of("turnover").ok();
    
    let timestamp_col = batch.column(timestamp_idx);
    let symbol_col = batch.column(symbol_idx);
    let open_col = batch.column(open_idx);
    let high_col = batch.column(high_idx);
    let low_col = batch.column(low_idx);
    let close_col = batch.column(close_idx);
    let volume_col = volume_idx.map(|i| batch.column(i));
    let turnover_col = turnover_idx.map(|i| batch.column(i));
    
    for i in 0..num_rows {
        let timestamp_str = if let Some(ts_arr) = timestamp_col.as_any().downcast_ref::<TimestampNanosecondArray>() {
            let ts = ts_arr.value(i);
            if let Some(dt) = chrono::DateTime::from_timestamp_nanos(ts).into() {
                dt.format("%Y-%m-%d %H:%M:%S").to_string()
            } else {
                continue;
            }
        } else if let Some(ts_arr) = timestamp_col.as_any().downcast_ref::<TimestampMicrosecondArray>() {
            let ts = ts_arr.value(i);
            if let Some(dt) = chrono::DateTime::from_timestamp_micros(ts) {
                dt.format("%Y-%m-%d %H:%M:%S").to_string()
            } else {
                continue;
            }
        } else if let Some(ts_arr) = timestamp_col.as_any().downcast_ref::<TimestampSecondArray>() {
            let ts = ts_arr.value(i);
            if let Some(dt) = chrono::DateTime::from_timestamp(ts, 0) {
                dt.format("%Y-%m-%d %H:%M:%S").to_string()
            } else {
                continue;
            }
        } else if let Some(str_arr) = timestamp_col.as_any().downcast_ref::<StringArray>() {
            str_arr.value(i).to_string()
        } else {
            continue;
        };
        
        if let Some(start) = start_date {
            if timestamp_str.as_str() < start.as_str() {
                continue;
            }
        }
        if let Some(end) = end_date {
            if timestamp_str.as_str() > end.as_str() {
                continue;
            }
        }
        
        let symbol = if let Some(str_arr) = symbol_col.as_any().downcast_ref::<StringArray>() {
            str_arr.value(i).to_string()
        } else {
            continue;
        };
        
        let open = if let Some(float_arr) = open_col.as_any().downcast_ref::<Float64Array>() {
            float_arr.value(i)
        } else {
            continue;
        };
        
        let high = if let Some(float_arr) = high_col.as_any().downcast_ref::<Float64Array>() {
            float_arr.value(i)
        } else {
            continue;
        };
        
        let low = if let Some(float_arr) = low_col.as_any().downcast_ref::<Float64Array>() {
            float_arr.value(i)
        } else {
            continue;
        };
        
        let close = if let Some(float_arr) = close_col.as_any().downcast_ref::<Float64Array>() {
            float_arr.value(i)
        } else {
            continue;
        };
        
        let volume = volume_col.and_then(|col| {
            if let Some(int_arr) = col.as_any().downcast_ref::<Int64Array>() {
                Some(int_arr.value(i) as u64)
            } else if let Some(int_arr) = col.as_any().downcast_ref::<UInt64Array>() {
                Some(int_arr.value(i))
            } else {
                None
            }
        }).unwrap_or(0);
        
        let turnover = turnover_col.and_then(|col| {
            if let Some(float_arr) = col.as_any().downcast_ref::<Float64Array>() {
                Some(float_arr.value(i))
            } else {
                None
            }
        });
        
        results.push(KLineDataItem {
            timestamp: timestamp_str,
            symbol,
            open,
            high,
            low,
            close,
            volume,
            turnover,
        });
    }
    
    if results.is_empty() {
        None
    } else {
        Some(results)
    }
}

fn check_existing_data_integrity(
    symbol: &str,
    interval: &str,
    state: &State<'_, Arc<AppState>>,
) -> DataIntegrityCheck {
    let storage_symbol = format!("{}_{}", symbol, interval);
    let data_dir = state.data_dir.join("market_data").join(&storage_symbol);
    
    if !data_dir.exists() {
        return DataIntegrityCheck {
            exists: false,
            is_valid: false,
            record_count: 0,
            message: "数据不存在".to_string(),
        };
    }
    
    let mut total_records = 0;
    let mut has_error = false;
    
    if let Ok(year_entries) = std::fs::read_dir(&data_dir) {
        for year_entry in year_entries.flatten() {
            if let Ok(ft) = year_entry.file_type() {
                if ft.is_dir() {
                    if let Ok(month_entries) = std::fs::read_dir(year_entry.path()) {
                        for month_entry in month_entries.flatten() {
                            if let Ok(mft) = month_entry.file_type() {
                                if mft.is_dir() {
                                    let arrow_file = month_entry.path().join("data.arrow");
                                    if arrow_file.exists() {
                                        match check_arrow_file_integrity(&arrow_file) {
                                            Ok((valid, count)) => {
                                                total_records += count;
                                                if !valid {
                                                    has_error = true;
                                                }
                                            }
                                            Err(_) => {
                                                has_error = true;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    
    DataIntegrityCheck {
        exists: true,
        is_valid: !has_error && total_records > 0,
        record_count: total_records,
        message: if has_error {
            "数据存在异常".to_string()
        } else if total_records == 0 {
            "数据为空".to_string()
        } else {
            "数据完整".to_string()
        },
    }
}

fn check_arrow_file_integrity(
    path: &std::path::Path,
) -> Result<(bool, usize), Box<dyn std::error::Error>> {
    let mut mmap = arrow_data::MemoryMappedArrowFile::new(path)?;
    let batches = mmap.read_all_batches()?;
    
    let mut total_records = 0;
    let mut is_valid = true;
    
    for batch in &batches {
        total_records += batch.num_rows();
        
        let schema = batch.schema();
        
        if schema.index_of("timestamp").is_err() 
            || schema.index_of("symbol").is_err()
            || schema.index_of("open").is_err()
            || schema.index_of("high").is_err()
            || schema.index_of("low").is_err()
            || schema.index_of("close").is_err() {
            is_valid = false;
            break;
        }
    }
    
    Ok((is_valid, total_records))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DataIntegrityCheck {
    exists: bool,
    is_valid: bool,
    record_count: usize,
    message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IncrementalDownloadResult {
    pub success: bool,
    pub message: String,
    pub symbol: String,
    pub interval: String,
    pub action: String,
    pub record_count: usize,
    pub existing_count: usize,
}

const DATASOURCE_PRIORITY: &[&str] = &["baostock", "akshare", "ashare"];

fn should_try_next_datasource(message: &str) -> bool {
    let lower_msg = message.to_lowercase();
    
    if lower_msg.contains("connection") 
        || lower_msg.contains("remote disconnected")
        || lower_msg.contains("网络")
        || lower_msg.contains("超时")
        || lower_msg.contains("timeout")
        || lower_msg.contains("未获取到数据")
        || lower_msg.contains("no data")
        || lower_msg.contains("请求数据类型不正确")
        || lower_msg.contains("不支持")
        || lower_msg.contains("failed")
        || lower_msg.contains("error") {
        return true;
    }
    
    false
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadKlinesWithFallbackRequest {
    pub symbol: String,
    pub interval: String,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub count: Option<u32>,
    pub datasource_priority: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadKlinesWithFallbackResult {
    pub success: bool,
    pub message: String,
    pub symbol: Option<String>,
    pub interval: Option<String>,
    pub count: Option<usize>,
    pub datasource_used: Option<String>,
    pub fallback_attempts: usize,
    pub columns: Option<Vec<String>>,
    pub data_sample: Option<Vec<serde_json::Value>>,
    pub raw_output: Option<String>,
    pub errors: Vec<String>,
}

#[tauri::command]
pub async fn download_klines_with_fallback(
    request: DownloadKlinesWithFallbackRequest,
) -> Result<DownloadKlinesWithFallbackResult, String> {
    let priority = request.datasource_priority
        .unwrap_or_else(|| DATASOURCE_PRIORITY.iter().map(|s| s.to_string()).collect());
    
    let mut errors: Vec<String> = Vec::new();
    let mut fallback_attempts = 0;
    
    for datasource in &priority {
        fallback_attempts += 1;
        
        let download_request = DownloadKlinesRequest {
            datasource: datasource.clone(),
            symbol: request.symbol.clone(),
            interval: request.interval.clone(),
            start_date: request.start_date.clone(),
            end_date: request.end_date.clone(),
            count: request.count,
        };
        
        let result = download_klines(download_request).await?;
        
        if result.success {
            return Ok(DownloadKlinesWithFallbackResult {
                success: true,
                message: format!("使用 {} 成功下载数据", datasource),
                symbol: result.symbol,
                interval: result.interval,
                count: result.count,
                datasource_used: Some(datasource.clone()),
                fallback_attempts,
                columns: result.columns,
                data_sample: result.data_sample,
                raw_output: result.raw_output,
                errors,
            });
        }
        
        let error_msg = result.message.clone();
        errors.push(format!("[{}] {}", datasource, error_msg));
        
        if !should_try_next_datasource(&error_msg) {
            return Ok(DownloadKlinesWithFallbackResult {
                success: false,
                message: format!("数据源 {} 失败且不尝试回退: {}", datasource, error_msg),
                symbol: None,
                interval: None,
                count: None,
                datasource_used: None,
                fallback_attempts,
                columns: None,
                data_sample: None,
                raw_output: None,
                errors,
            });
        }
    }
    
    Ok(DownloadKlinesWithFallbackResult {
        success: false,
        message: format!("所有 {} 个数据源都无法获取 {} 的 {} 数据", 
            priority.len(), request.symbol, request.interval),
        symbol: None,
        interval: None,
        count: None,
        datasource_used: None,
        fallback_attempts,
        columns: None,
        data_sample: None,
        raw_output: None,
        errors,
    })
}

#[tauri::command]
pub async fn download_and_store_klines_with_fallback(
    state: State<'_, Arc<AppState>>,
    request: DownloadKlinesWithFallbackRequest,
) -> Result<DownloadKlinesWithFallbackResult, String> {
    let symbol = request.symbol.clone();
    let interval = request.interval.clone();
    
    let integrity_check = check_existing_data_integrity(&symbol, &interval, &state);
    
    let download_result = download_klines_with_fallback(request.clone()).await?;
    
    if !download_result.success {
        return Ok(download_result);
    }
    
    let raw_output = download_result.raw_output.as_ref()
        .ok_or_else(|| "缺少原始输出数据".to_string())?;
    
    let json: serde_json::Value = serde_json::from_str(raw_output)
        .map_err(|e| format!("解析JSON失败: {}", e))?;
    
    let data = if let Some(data_arr) = json.get("data").and_then(|v| v.as_array()) {
        data_arr.clone()
    } else {
        return Ok(DownloadKlinesWithFallbackResult {
            success: false,
            message: "JSON中缺少data字段".to_string(),
            symbol: download_result.symbol,
            interval: download_result.interval,
            count: download_result.count,
            datasource_used: download_result.datasource_used,
            fallback_attempts: download_result.fallback_attempts,
            columns: download_result.columns,
            data_sample: download_result.data_sample,
            raw_output: download_result.raw_output,
            errors: download_result.errors,
        });
    };
    
    let mut klines: Vec<arrow_data::KLine> = Vec::new();
    let symbol = download_result.symbol.as_ref().unwrap_or(&request.symbol);
    let interval = download_result.interval.as_ref().unwrap_or(&request.interval);
    
    for item in data {
        let timestamp_str = item.get("timestamp")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        
        let timestamp = parse_timestamp(timestamp_str);
        
        let open = item.get("open").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let high = item.get("high").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let low = item.get("low").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let close = item.get("close").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let volume = item.get("volume").and_then(|v| v.as_u64()).unwrap_or(0);
        let turnover = item.get("turnover").and_then(|v| v.as_f64());
        
        let mut kline = arrow_data::KLine::new(
            timestamp,
            format!("{}_{}", symbol, interval),
            open,
            high,
            low,
            close,
            volume,
        );
        
        if let Some(t) = turnover {
            kline = kline.with_turnover(t);
        }
        
        klines.push(kline);
    }
    
    if klines.is_empty() {
        return Ok(DownloadKlinesWithFallbackResult {
            success: false,
            message: "没有数据可存储".to_string(),
            symbol: download_result.symbol,
            interval: download_result.interval,
            count: download_result.count,
            datasource_used: download_result.datasource_used,
            fallback_attempts: download_result.fallback_attempts,
            columns: download_result.columns,
            data_sample: download_result.data_sample,
            raw_output: download_result.raw_output,
            errors: download_result.errors,
        });
    }
    
    let existing_count = integrity_check.record_count;
    
    if integrity_check.exists && integrity_check.is_valid {
        return Ok(DownloadKlinesWithFallbackResult {
            success: true,
            message: format!("数据已存在且完整 ({} 条)，跳过下载", existing_count),
            symbol: download_result.symbol,
            interval: download_result.interval,
            count: Some(existing_count),
            datasource_used: download_result.datasource_used,
            fallback_attempts: download_result.fallback_attempts,
            columns: download_result.columns,
            data_sample: download_result.data_sample,
            raw_output: download_result.raw_output,
            errors: download_result.errors,
        });
    }
    
    let action = if integrity_check.exists { "替换" } else { "插入" };
    
    if integrity_check.exists {
        if let Err(e) = delete_symbol_data(&state, symbol, interval) {
            return Ok(DownloadKlinesWithFallbackResult {
                success: false,
                message: format!("删除旧数据失败: {}", e),
                symbol: download_result.symbol,
                interval: download_result.interval,
                count: download_result.count,
                datasource_used: download_result.datasource_used,
                fallback_attempts: download_result.fallback_attempts,
                columns: download_result.columns,
                data_sample: download_result.data_sample,
                raw_output: download_result.raw_output,
                errors: download_result.errors,
            });
        }
    }
    
    let storage_symbol = format!("{}_{}", symbol, interval);
    
    match state.storage.store_klines(&storage_symbol, &klines) {
        Ok(_) => {
            Ok(DownloadKlinesWithFallbackResult {
                success: true,
                message: format!("[{}] 成功下载并存储 {} 条数据到 {} (数据源: {}, 原有: {} 条)", 
                    action, klines.len(), storage_symbol, 
                    download_result.datasource_used.as_ref().unwrap_or(&"unknown".to_string()),
                    existing_count),
                symbol: download_result.symbol,
                interval: download_result.interval,
                count: Some(klines.len()),
                datasource_used: download_result.datasource_used,
                fallback_attempts: download_result.fallback_attempts,
                columns: download_result.columns,
                data_sample: download_result.data_sample,
                raw_output: download_result.raw_output,
                errors: download_result.errors,
            })
        }
        Err(e) => {
            Ok(DownloadKlinesWithFallbackResult {
                success: false,
                message: format!("存储数据失败: {}", e),
                symbol: download_result.symbol,
                interval: download_result.interval,
                count: download_result.count,
                datasource_used: download_result.datasource_used,
                fallback_attempts: download_result.fallback_attempts,
                columns: download_result.columns,
                data_sample: download_result.data_sample,
                raw_output: download_result.raw_output,
                errors: download_result.errors,
            })
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchDownloadRequest {
    pub symbols: Vec<BatchSymbolInfo>,
    pub intervals: Vec<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub count: Option<u32>,
    pub datasource_priority: Option<Vec<String>>,
    pub store_to_database: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchSymbolInfo {
    pub symbol: String,
    pub name: Option<String>,
    pub instrument_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchDownloadResult {
    pub total_requested: usize,
    pub total_success: usize,
    pub total_failed: usize,
    pub results: Vec<BatchDownloadItemResult>,
    pub started_at: String,
    pub completed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchDownloadItemResult {
    pub symbol: String,
    pub name: Option<String>,
    pub interval: String,
    pub success: bool,
    pub count: Option<usize>,
    pub datasource_used: Option<String>,
    pub message: String,
}

#[tauri::command]
pub async fn batch_download_and_store(
    state: State<'_, Arc<AppState>>,
    request: BatchDownloadRequest,
) -> Result<BatchDownloadResult, String> {
    let started_at = chrono::Utc::now().to_rfc3339();
    let mut results: Vec<BatchDownloadItemResult> = Vec::new();
    let mut total_success = 0;
    let mut total_failed = 0;
    
    let total_requested = request.symbols.len() * request.intervals.len();
    
    for symbol_info in &request.symbols {
        for interval in &request.intervals {
            let item_request = DownloadKlinesWithFallbackRequest {
                symbol: symbol_info.symbol.clone(),
                interval: interval.clone(),
                start_date: request.start_date.clone(),
                end_date: request.end_date.clone(),
                count: request.count,
                datasource_priority: request.datasource_priority.clone(),
            };
            
            let result = if request.store_to_database {
                download_and_store_klines_with_fallback(
                    state.clone(),
                    item_request
                ).await
            } else {
                download_klines_with_fallback(item_request).await
            };
            
            match result {
                Ok(r) => {
                    if r.success {
                        total_success += 1;
                    } else {
                        total_failed += 1;
                    }
                    
                    results.push(BatchDownloadItemResult {
                        symbol: symbol_info.symbol.clone(),
                        name: symbol_info.name.clone(),
                        interval: interval.clone(),
                        success: r.success,
                        count: r.count,
                        datasource_used: r.datasource_used,
                        message: r.message,
                    });
                }
                Err(e) => {
                    total_failed += 1;
                    results.push(BatchDownloadItemResult {
                        symbol: symbol_info.symbol.clone(),
                        name: symbol_info.name.clone(),
                        interval: interval.clone(),
                        success: false,
                        count: None,
                        datasource_used: None,
                        message: e,
                    });
                }
            }
        }
    }
    
    let completed_at = chrono::Utc::now().to_rfc3339();
    
    Ok(BatchDownloadResult {
        total_requested,
        total_success,
        total_failed,
        results,
        started_at,
        completed_at,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportJsonDataResult {
    pub success: bool,
    pub message: String,
    pub total_files: usize,
    pub imported_files: usize,
    pub failed_files: usize,
    pub total_records: usize,
    pub results: Vec<ImportFileResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportFileResult {
    pub file_name: String,
    pub symbol: String,
    pub interval: String,
    pub success: bool,
    pub count: Option<usize>,
    pub message: String,
}

fn find_downloaded_data_dir() -> Option<std::path::PathBuf> {
    let current_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    
    let candidates = vec![
        current_dir.join("downloaded_data"),
        current_dir.parent().map(|p| p.join("downloaded_data")).unwrap_or_else(|| PathBuf::from("")),
        current_dir.join("..").join("downloaded_data"),
    ];
    
    for candidate in candidates {
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    
    None
}

#[tauri::command]
pub async fn import_json_data(
    state: State<'_, Arc<AppState>>,
) -> Result<ImportJsonDataResult, String> {
    let data_dir = match find_downloaded_data_dir() {
        Some(dir) => dir,
        None => {
            return Ok(ImportJsonDataResult {
                success: false,
                message: "未找到 downloaded_data 目录".to_string(),
                total_files: 0,
                imported_files: 0,
                failed_files: 0,
                total_records: 0,
                results: Vec::new(),
            });
        }
    };
    
    let mut results: Vec<ImportFileResult> = Vec::new();
    let mut total_files = 0;
    let mut imported_files = 0;
    let mut failed_files = 0;
    let mut total_records = 0;
    
    if let Ok(entries) = std::fs::read_dir(&data_dir) {
        for entry in entries.flatten() {
            if let Ok(file_type) = entry.file_type() {
                if file_type.is_file() {
                    let file_path = entry.path();
                    let file_name = entry.file_name().to_string_lossy().to_string();
                    
                    if file_name.ends_with(".json") && !file_name.eq("download_summary.json") {
                        total_files += 1;
                        
                        let result = import_single_json_file(&state, &file_path, &file_name).await;
                        
                        if result.success {
                            imported_files += 1;
                            total_records += result.count.unwrap_or(0);
                        } else {
                            failed_files += 1;
                        }
                        
                        results.push(result);
                    }
                }
            }
        }
    }
    
    let success = total_files > 0 && failed_files == 0;
    let message = if success {
        format!("成功导入 {} 个文件，共 {} 条记录", imported_files, total_records)
    } else if imported_files > 0 {
        format!("部分导入成功：{} 个成功，{} 个失败", imported_files, failed_files)
    } else {
        "没有找到可导入的 JSON 文件".to_string()
    };
    
    Ok(ImportJsonDataResult {
        success,
        message,
        total_files,
        imported_files,
        failed_files,
        total_records,
        results,
    })
}

async fn import_single_json_file(
    state: &State<'_, Arc<AppState>>,
    file_path: &std::path::Path,
    file_name: &str,
) -> ImportFileResult {
    let content = match std::fs::read_to_string(file_path) {
        Ok(c) => c,
        Err(e) => {
            return ImportFileResult {
                file_name: file_name.to_string(),
                symbol: "".to_string(),
                interval: "".to_string(),
                success: false,
                count: None,
                message: format!("读取文件失败: {}", e),
            };
        }
    };
    
    let json: serde_json::Value = match serde_json::from_str(&content) {
        Ok(j) => j,
        Err(e) => {
            return ImportFileResult {
                file_name: file_name.to_string(),
                symbol: "".to_string(),
                interval: "".to_string(),
                success: false,
                count: None,
                message: format!("解析 JSON 失败: {}", e),
            };
        }
    };
    
    let symbol = json.get("symbol")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    
    let interval = json.get("interval")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    
    let data = match json.get("data").and_then(|v| v.as_array()) {
        Some(d) => d,
        None => {
            return ImportFileResult {
                file_name: file_name.to_string(),
                symbol,
                interval,
                success: false,
                count: None,
                message: "JSON 中缺少 data 字段".to_string(),
            };
        }
    };
    
    if data.is_empty() {
        return ImportFileResult {
            file_name: file_name.to_string(),
            symbol,
            interval,
            success: true,
            count: Some(0),
            message: "文件中没有数据".to_string(),
        };
    }
    
    let mut klines: Vec<arrow_data::KLine> = Vec::new();
    
    for item in data {
        let timestamp_str = item.get("timestamp")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        
        let timestamp = parse_timestamp(timestamp_str);
        
        let open = item.get("open").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let high = item.get("high").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let low = item.get("low").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let close = item.get("close").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let volume = item.get("volume").and_then(|v| v.as_u64()).unwrap_or(0);
        let turnover = item.get("turnover").and_then(|v| v.as_f64());
        
        let mut kline = arrow_data::KLine::new(
            timestamp,
            format!("{}_{}", symbol, interval),
            open,
            high,
            low,
            close,
            volume,
        );
        
        if let Some(t) = turnover {
            kline = kline.with_turnover(t);
        }
        
        klines.push(kline);
    }
    
    let storage_symbol = format!("{}_{}", symbol, interval);
    
    match state.storage.store_klines(&storage_symbol, &klines) {
        Ok(_) => {
            ImportFileResult {
                file_name: file_name.to_string(),
                symbol,
                interval,
                success: true,
                count: Some(klines.len()),
                message: format!("成功导入 {} 条记录", klines.len()),
            }
        }
        Err(e) => {
            ImportFileResult {
                file_name: file_name.to_string(),
                symbol,
                interval,
                success: false,
                count: None,
                message: format!("存储数据失败: {}", e),
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvironmentCheckResult {
    pub success: bool,
    pub message: String,
    pub current_dir: String,
    pub script_found: bool,
    pub script_path: Option<String>,
    pub python_available: bool,
    pub python_version: Option<String>,
    pub python_path: Option<String>,
    pub required_packages: Vec<PackageCheckResult>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageCheckResult {
    pub name: String,
    pub available: bool,
    pub version: Option<String>,
    pub error: Option<String>,
}

#[tauri::command]
pub async fn check_download_environment() -> EnvironmentCheckResult {
    let mut errors: Vec<String> = Vec::new();
    let mut required_packages: Vec<PackageCheckResult> = Vec::new();
    
    let current_dir = match std::env::current_dir() {
        Ok(dir) => dir.to_string_lossy().to_string(),
        Err(e) => {
            errors.push(format!("无法获取当前目录: {}", e));
            "未知".to_string()
        }
    };
    
    let script_path = find_downloader_script();
    let script_found = script_path.is_some();
    let script_path_str = script_path.map(|p| p.to_string_lossy().to_string());
    
    let mut python_available = false;
    let mut python_version: Option<String> = None;
    let mut python_path: Option<String> = None;
    
    let python_commands = vec!["python", "python3", "py"];
    
    for cmd in &python_commands {
        match tokio::process::Command::new(cmd)
            .arg("--version")
            .output()
            .await
        {
            Ok(output) => {
                if output.status.success() {
                    python_available = true;
                    python_path = Some(cmd.to_string());
                    let version_str = String::from_utf8_lossy(&output.stdout);
                    let version_str = if version_str.is_empty() {
                        String::from_utf8_lossy(&output.stderr).to_string()
                    } else {
                        version_str.to_string()
                    };
                    python_version = Some(version_str.trim().to_string());
                    break;
                }
            }
            Err(e) => {
                errors.push(format!("检查 {} 失败: {}", cmd, e));
            }
        }
    }
    
    if python_available {
        let packages_to_check = vec![
            ("pandas", "pandas"),
            ("requests", "requests"),
            ("akshare", "akshare"),
            ("baostock", "baostock"),
        ];
        
        for (import_name, package_name) in packages_to_check {
            let check_script = format!(
                "import {}; print({}.__version__ if hasattr({}, '__version__') else 'installed')",
                import_name, import_name, import_name
            );
            
            let python_cmd = python_path.as_deref().unwrap_or("python");
            
            match tokio::process::Command::new(python_cmd)
                .arg("-c")
                .arg(&check_script)
                .output()
                .await
            {
                Ok(output) => {
                    if output.status.success() {
                        let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        required_packages.push(PackageCheckResult {
                            name: package_name.to_string(),
                            available: true,
                            version: Some(version),
                            error: None,
                        });
                    } else {
                        let error = String::from_utf8_lossy(&output.stderr).trim().to_string();
                        required_packages.push(PackageCheckResult {
                            name: package_name.to_string(),
                            available: false,
                            version: None,
                            error: Some(if error.is_empty() { "安装失败".to_string() } else { error }),
                        });
                    }
                }
                Err(e) => {
                    required_packages.push(PackageCheckResult {
                        name: package_name.to_string(),
                        available: false,
                        version: None,
                        error: Some(format!("执行检查失败: {}", e)),
                    });
                }
            }
        }
    }
    
    let all_packages_ok = required_packages.iter().all(|p| p.available);
    let success = script_found && python_available && all_packages_ok;
    
    let message = if success {
        "环境检查通过，可以正常下载数据".to_string()
    } else {
        let mut issues = Vec::new();
        if !script_found {
            issues.push("找不到 data_downloader.py 脚本");
        }
        if !python_available {
            issues.push("Python 不可用");
        }
        if !all_packages_ok {
            issues.push("缺少必要的 Python 包");
        }
        format!("环境检查失败: {}", issues.join(", "))
    };
    
    EnvironmentCheckResult {
        success,
        message,
        current_dir,
        script_found,
        script_path: script_path_str,
        python_available,
        python_version,
        python_path,
        required_packages,
        errors,
    }
}
