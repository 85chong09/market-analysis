pub mod commands;

pub use commands::*;

use arrow_data::StorageEngine;
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Serialize)]
pub struct AppState {
    pub data_dir: PathBuf,
    #[serde(skip)]
    pub storage: Arc<StorageEngine>,
    #[serde(skip)]
    pub backtests: DashMap<Uuid, BacktestState>,
    #[serde(skip)]
    pub strategies: DashMap<Uuid, StrategyInfo>,
    #[serde(skip)]
    pub symbols: DashMap<String, SymbolInfo>,
    #[serde(skip)]
    pub datasources: DashMap<Uuid, DataSource>,
    #[serde(skip)]
    pub event_counter: AtomicU64,
}

impl AppState {
    pub fn new() -> Arc<Self> {
        let data_dir = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("market-analysis");
        
        let storage_dir = data_dir.join("market_data");
        let storage = Arc::new(StorageEngine::new(storage_dir).expect("Failed to create storage engine"));
        
        let state = Arc::new(Self {
            data_dir: data_dir.clone(),
            storage: Arc::clone(&storage),
            backtests: DashMap::new(),
            strategies: DashMap::new(),
            symbols: DashMap::new(),
            datasources: DashMap::new(),
            event_counter: AtomicU64::new(0),
        });
        
        let _ = initialize_default_datasources(&state);
        
        state
    }
    
    pub fn next_event_id(&self) -> u64 {
        self.event_counter.fetch_add(1, Ordering::SeqCst)
    }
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

fn initialize_default_datasources(state: &Arc<AppState>) -> Result<(), Box<dyn std::error::Error>> {
    let akshare = DataSource {
        id: Uuid::new_v4(),
        name: "AkShare".to_string(),
        description: "开源财经数据接口库".to_string(),
        source_type: DataSourceType::Builtin,
        usage_type: DataSourceUsage::Backtest,
        config: serde_json::json!({
            "timeout": 30,
            "retry_times": 3
        }),
        script: r#"import sys
import subprocess

def check_and_install(package_name, install_name=None):
    install_name = install_name or package_name
    try:
        __import__(package_name)
        return True
    except ImportError:
        print(f'FAILED: {package_name} 未安装')
        print(f'提示: 请运行以下命令安装: pip install {install_name}')
        return False

if not check_and_install('akshare'):
    sys.exit(1)

try:
    import akshare as ak
    
    print('正在测试 AkShare 连接...')
    print('获取 A 股实时行情数据...')
    
    df = ak.stock_zh_a_spot_em()
    
    if df is not None and len(df) > 0:
        print(f'成功获取 {len(df)} 条数据')
        print('SUCCESS')
    else:
        print('FAILED: 未获取到数据')
except Exception as e:
    print(f'FAILED: {str(e)}')
"#.to_string(),
        status: ConnectionStatus::Unknown,
        last_test_at: None,
        last_error: None,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
        health_check_config: default_health_check_config(),
        health_check_status: default_health_check_status(),
        circuit_breaker_config: default_circuit_breaker_config(),
        circuit_breaker_status: default_circuit_breaker_status(),
        failover_config: FailoverConfig {
            enabled: true,
            role: DataSourceRole::Primary,
            priority: 100,
            failover_to: None,
            auto_failback: true,
            failback_delay_seconds: 300,
        },
        failover_status: default_failover_status(),
        data_quality: default_data_quality_metrics(),
        statistics: default_statistics(),
        alert_config: default_alert_config(),
        validation_rules: vec![],
    };
    
    let baostock = DataSource {
        id: Uuid::new_v4(),
        name: "Baostock".to_string(),
        description: "证券宝股票数据接口".to_string(),
        source_type: DataSourceType::Builtin,
        usage_type: DataSourceUsage::Backtest,
        config: serde_json::json!({
            "timeout": 30
        }),
        script: r#"import sys
import subprocess

def check_and_install(package_name, install_name=None):
    install_name = install_name or package_name
    try:
        __import__(package_name)
        return True
    except ImportError:
        print(f'FAILED: {package_name} 未安装')
        print(f'提示: 请运行以下命令安装: pip install {install_name}')
        return False

if not check_and_install('baostock'):
    sys.exit(1)

try:
    import baostock as bs
    
    print('正在测试 Baostock 连接...')
    print('登录 Baostock 服务器...')
    
    lg = bs.login()
    
    if lg.error_code == '0':
        print('登录成功')
        print('获取上证指数历史数据...')
        
        rs = bs.query_history_k_data_plus(
            "sh.000001", 
            "date,code,open,high,low,close,volume", 
            start_date='2024-01-01', 
            end_date='2024-01-31', 
            frequency="d", 
            adjustflag="3"
        )
        
        if rs.error_code == '0':
            data_list = []
            while (rs.error_code == '0') & rs.next():
                data_list.append(rs.get_row_data())
            
            if len(data_list) > 0:
                print(f'成功获取 {len(data_list)} 条数据')
                print('SUCCESS')
            else:
                print('FAILED: 未获取到数据')
        else:
            print(f'FAILED: 查询失败 - {rs.error_msg}')
        
        bs.logout()
        print('已登出')
    else:
        print(f'FAILED: 登录失败 - {lg.error_msg}')
except Exception as e:
    print(f'FAILED: {str(e)}')
"#.to_string(),
        status: ConnectionStatus::Unknown,
        last_test_at: None,
        last_error: None,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
        health_check_config: default_health_check_config(),
        health_check_status: default_health_check_status(),
        circuit_breaker_config: default_circuit_breaker_config(),
        circuit_breaker_status: default_circuit_breaker_status(),
        failover_config: FailoverConfig {
            enabled: true,
            role: DataSourceRole::Secondary,
            priority: 90,
            failover_to: None,
            auto_failback: true,
            failback_delay_seconds: 300,
        },
        failover_status: default_failover_status(),
        data_quality: default_data_quality_metrics(),
        statistics: default_statistics(),
        alert_config: default_alert_config(),
        validation_rules: vec![],
    };
    
    let ashare = DataSource {
        id: Uuid::new_v4(),
        name: "Ashare-stockAnalysis".to_string(),
        description: "Ashare 股票数据分析库".to_string(),
        source_type: DataSourceType::Builtin,
        usage_type: DataSourceUsage::Backtest,
        config: serde_json::json!({
            "cache_enabled": true,
            "cache_ttl": 3600
        }),
        script: r#"import sys
import subprocess

def check_and_install(package_name, install_name=None):
    install_name = install_name or package_name
    try:
        __import__(package_name)
        return True
    except ImportError:
        return False

print('正在检测可用的数据源库...')

has_tushare = check_and_install('tushare')
has_akshare = check_and_install('akshare')

if not has_tushare and not has_akshare:
    print('FAILED: 未安装任何数据源库')
    print('提示: 请运行以下命令之一安装:')
    print('  pip install akshare  (推荐)')
    print('  pip install tushare')
    sys.exit(1)

print(f'可用库: tushare={has_tushare}, akshare={has_akshare}')

if has_akshare:
    try:
        import akshare as ak
        
        print('使用 AkShare 测试连接...')
        print('获取 A 股实时行情数据...')
        
        df = ak.stock_zh_a_spot_em()
        
        if df is not None and len(df) > 0:
            print(f'成功获取 {len(df)} 条数据')
            print('SUCCESS')
        else:
            print('FAILED: 未获取到数据')
    except Exception as e:
        print(f'AkShare 测试失败: {str(e)}')
        if has_tushare:
            print('尝试使用 Tushare...')
        else:
            print(f'FAILED: {str(e)}')

if has_tushare and not has_akshare:
    try:
        import tushare as ts
        
        print('使用 Tushare 测试连接...')
        print('获取股票实时行情数据...')
        print('注意: Tushare 部分功能需要 token 配置')
        
        df = ts.get_realtime_quotes('000001')
        
        if df is not None and len(df) > 0:
            print(f'成功获取 {len(df)} 条数据')
            print('SUCCESS')
        else:
            print('FAILED: 未获取到数据')
            print('提示: 某些 Tushare 接口可能需要设置 token')
            print('  示例: ts.set_token("your_token")')
    except Exception as e:
        print(f'FAILED: {str(e)}')
"#.to_string(),
        status: ConnectionStatus::Unknown,
        last_test_at: None,
        last_error: None,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
        health_check_config: default_health_check_config(),
        health_check_status: default_health_check_status(),
        circuit_breaker_config: default_circuit_breaker_config(),
        circuit_breaker_status: default_circuit_breaker_status(),
        failover_config: FailoverConfig {
            enabled: true,
            role: DataSourceRole::Fallback,
            priority: 80,
            failover_to: None,
            auto_failback: true,
            failback_delay_seconds: 300,
        },
        failover_status: default_failover_status(),
        data_quality: default_data_quality_metrics(),
        statistics: default_statistics(),
        alert_config: default_alert_config(),
        validation_rules: vec![],
    };
    
    state.datasources.insert(akshare.id, akshare);
    state.datasources.insert(baostock.id, baostock);
    state.datasources.insert(ashare.id, ashare);
    
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestState {
    pub id: Uuid,
    pub name: String,
    pub status: BacktestStatus,
    pub config: Option<BacktestConfig>,
    pub result: Option<BacktestResult>,
    pub progress: f64,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub started_at: Option<chrono::DateTime<chrono::Utc>>,
    pub completed_at: Option<chrono::DateTime<chrono::Utc>>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum BacktestStatus {
    Pending,
    Running,
    Paused,
    Completed,
    Error,
    Stopped,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestConfig {
    pub name: String,
    pub symbols: Vec<String>,
    pub start_date: String,
    pub end_date: String,
    pub initial_capital: f64,
    pub commission_rate: f64,
    pub slippage_rate: f64,
    pub strategy_id: Uuid,
    pub enable_short_selling: bool,
    pub max_leverage: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestResult {
    pub total_return: f64,
    pub annualized_return: f64,
    pub sharpe_ratio: f64,
    pub sortino_ratio: f64,
    pub max_drawdown: f64,
    pub max_drawdown_duration: i64,
    pub win_rate: f64,
    pub profit_factor: f64,
    pub total_trades: usize,
    pub winning_trades: usize,
    pub losing_trades: usize,
    pub avg_win: f64,
    pub avg_loss: f64,
    pub avg_holding_period: i64,
    pub final_equity: f64,
    pub equity_curve: Vec<EquityPoint>,
    pub trade_history: Vec<TradeRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EquityPoint {
    pub timestamp: String,
    pub equity: f64,
    pub cash: f64,
    pub position_value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeRecord {
    pub id: String,
    pub symbol: String,
    pub side: String,
    pub entry_time: String,
    pub entry_price: f64,
    pub entry_quantity: f64,
    pub exit_time: String,
    pub exit_price: f64,
    pub exit_quantity: f64,
    pub realized_pnl: f64,
    pub realized_pnl_pct: f64,
    pub commission: f64,
    pub slippage: f64,
    pub holding_period: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyInfo {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub code: String,
    pub language: StrategyLanguage,
    pub parameters: Vec<StrategyParameter>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum StrategyLanguage {
    Rust,
    Python,
    JavaScript,
    PineScript,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyParameter {
    pub name: String,
    pub param_type: ParameterType,
    pub default_value: String,
    pub min_value: Option<String>,
    pub max_value: Option<String>,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ParameterType {
    Integer,
    Float,
    String,
    Boolean,
    Date,
    DateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolInfo {
    pub symbol: String,
    pub name: String,
    pub market: String,
    pub instrument_type: InstrumentType,
    pub available_from: String,
    pub available_to: String,
    pub resolution: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum InstrumentType {
    Stock,
    ETF,
    Future,
    Option,
    Forex,
    Crypto,
    Index,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemStats {
    pub total_backtests: usize,
    pub running_backtests: usize,
    pub total_strategies: usize,
    pub total_symbols: usize,
    pub memory_usage_bytes: u64,
    pub storage_usage_bytes: u64,
    pub storage_available_bytes: u64,
    pub cpu_usage_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageInfo {
    pub total_size_bytes: u64,
    pub used_size_bytes: u64,
    pub available_size_bytes: u64,
    pub tier_info: Vec<TierInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TierInfo {
    pub tier_name: String,
    pub total_size_bytes: u64,
    pub used_size_bytes: u64,
    pub object_count: usize,
    pub hit_rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum DataSourceUsage {
    Backtest,
    Live,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum DataSourceType {
    Builtin,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ConnectionStatus {
    Connected,
    Disconnected,
    Unknown,
    Error,
    Degraded,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum CircuitBreakerState {
    Closed,
    Open,
    HalfOpen,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum DataSourceRole {
    Primary,
    Secondary,
    Fallback,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum AlertSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataQualityMetrics {
    pub completeness_score: f64,
    pub accuracy_score: f64,
    pub timeliness_score: f64,
    pub consistency_score: f64,
    pub overall_score: f64,
    pub last_updated: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheckConfig {
    pub enabled: bool,
    pub interval_seconds: u64,
    pub timeout_seconds: u64,
    pub failure_threshold: u32,
    pub success_threshold: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheckStatus {
    pub last_check_at: Option<chrono::DateTime<chrono::Utc>>,
    pub last_success_at: Option<chrono::DateTime<chrono::Utc>>,
    pub last_failure_at: Option<chrono::DateTime<chrono::Utc>>,
    pub consecutive_failures: u32,
    pub consecutive_successes: u32,
    pub avg_response_time_ms: Option<f64>,
    pub last_response_time_ms: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CircuitBreakerConfig {
    pub enabled: bool,
    pub failure_threshold: u32,
    pub recovery_timeout_seconds: u64,
    pub half_open_max_calls: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CircuitBreakerStatus {
    pub state: CircuitBreakerState,
    pub state_changed_at: chrono::DateTime<chrono::Utc>,
    pub failure_count: u32,
    pub success_count_in_half_open: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailoverConfig {
    pub enabled: bool,
    pub role: DataSourceRole,
    pub priority: u32,
    pub failover_to: Option<uuid::Uuid>,
    pub auto_failback: bool,
    pub failback_delay_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailoverStatus {
    pub is_active: bool,
    pub failed_over_at: Option<chrono::DateTime<chrono::Utc>>,
    pub failed_over_from: Option<uuid::Uuid>,
    pub failback_scheduled_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Statistics {
    pub total_requests: u64,
    pub successful_requests: u64,
    pub failed_requests: u64,
    pub total_data_points: u64,
    pub total_bytes_received: u64,
    pub avg_response_time_ms: f64,
    pub min_response_time_ms: f64,
    pub max_response_time_ms: f64,
    pub request_rate_per_minute: f64,
    pub error_rate: f64,
    pub stats_started_at: chrono::DateTime<chrono::Utc>,
    pub last_request_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertConfig {
    pub enabled: bool,
    pub on_connection_failure: bool,
    pub on_data_quality_degradation: bool,
    pub on_high_latency: bool,
    pub latency_threshold_ms: u64,
    pub data_quality_threshold: f64,
    pub notification_channels: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertRecord {
    pub id: uuid::Uuid,
    pub datasource_id: uuid::Uuid,
    pub severity: AlertSeverity,
    pub message: String,
    pub details: serde_json::Value,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub acknowledged_at: Option<chrono::DateTime<chrono::Utc>>,
    pub resolved_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataValidationRule {
    pub id: uuid::Uuid,
    pub name: String,
    pub rule_type: String,
    pub config: serde_json::Value,
    pub enabled: bool,
    pub severity: AlertSeverity,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataValidationResult {
    pub rule_id: uuid::Uuid,
    pub passed: bool,
    pub message: String,
    pub details: serde_json::Value,
    pub validated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataSource {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub source_type: DataSourceType,
    pub usage_type: DataSourceUsage,
    pub config: serde_json::Value,
    pub script: String,
    pub status: ConnectionStatus,
    pub last_test_at: Option<chrono::DateTime<chrono::Utc>>,
    pub last_error: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub health_check_config: HealthCheckConfig,
    pub health_check_status: HealthCheckStatus,
    pub circuit_breaker_config: CircuitBreakerConfig,
    pub circuit_breaker_status: CircuitBreakerStatus,
    pub failover_config: FailoverConfig,
    pub failover_status: FailoverStatus,
    pub data_quality: DataQualityMetrics,
    pub statistics: Statistics,
    pub alert_config: AlertConfig,
    pub validation_rules: Vec<DataValidationRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataSourceListItem {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub source_type: DataSourceType,
    pub usage_type: DataSourceUsage,
    pub status: ConnectionStatus,
    pub last_test_at: Option<String>,
    pub last_error: Option<String>,
    pub created_at: String,
    pub health_status: String,
    pub data_quality_score: Option<f64>,
    pub error_rate: f64,
    pub role: DataSourceRole,
    pub priority: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionTestResult {
    pub success: bool,
    pub message: String,
    pub output: String,
    pub response_time_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataSourceStatusEvent {
    pub datasource_id: Uuid,
    pub old_status: ConnectionStatus,
    pub new_status: ConnectionStatus,
    pub message: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheckEvent {
    pub datasource_id: Uuid,
    pub success: bool,
    pub response_time_ms: u64,
    pub message: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CircuitBreakerEvent {
    pub datasource_id: Uuid,
    pub old_state: CircuitBreakerState,
    pub new_state: CircuitBreakerState,
    pub reason: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailoverEvent {
    pub datasource_id: Uuid,
    pub event_type: String,
    pub from_datasource: Option<Uuid>,
    pub to_datasource: Option<Uuid>,
    pub message: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataQualityEvent {
    pub datasource_id: Uuid,
    pub metric_type: String,
    pub old_score: f64,
    pub new_score: f64,
    pub threshold: f64,
    pub message: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertEvent {
    pub alert_id: Uuid,
    pub datasource_id: Uuid,
    pub severity: AlertSeverity,
    pub message: String,
    pub details: serde_json::Value,
    pub timestamp: String,
}
