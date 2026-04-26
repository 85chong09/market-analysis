pub mod commands;

pub use commands::*;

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
        
        let state = Arc::new(Self {
            data_dir: data_dir.clone(),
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
        script: r#"try:
    import akshare as ak
    df = ak.stock_zh_a_spot_em()
    if len(df) > 0:
        print('SUCCESS')
    else:
        print('FAILED: No data returned')
except ImportError as e:
    print(f'FAILED: AkShare not installed - {str(e)}')
except Exception as e:
    print(f'FAILED: {str(e)}')
"#.to_string(),
        status: ConnectionStatus::Unknown,
        last_test_at: None,
        last_error: None,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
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
        script: r#"try:
    import baostock as bs
    lg = bs.login()
    if lg.error_code == '0':
        rs = bs.query_history_k_data_plus("sh.000001", "date,code,open", start_date='2024-01-01', end_date='2024-01-31', frequency="d", adjustflag="3")
        if rs.error_code == '0':
            print('SUCCESS')
        else:
            print(f'FAILED: {rs.error_msg}')
        bs.logout()
    else:
        print(f'FAILED: Login failed - {lg.error_msg}')
except ImportError as e:
    print(f'FAILED: Baostock not installed - {str(e)}')
except Exception as e:
    print(f'FAILED: {str(e)}')
"#.to_string(),
        status: ConnectionStatus::Unknown,
        last_test_at: None,
        last_error: None,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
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
        script: r#"try:
    import tushare as ts
    df = ts.get_realtime_quotes('000001')
    if len(df) > 0:
        print('SUCCESS')
    else:
        print('FAILED: No data returned')
except ImportError as e:
    try:
        import akshare as ak
        df = ak.stock_zh_a_spot_em()
        if len(df) > 0:
            print('SUCCESS')
        else:
            print('FAILED: No data returned')
    except ImportError:
        print(f'FAILED: No data library installed - {str(e)}')
except Exception as e:
    print(f'FAILED: {str(e)}')
"#.to_string(),
        status: ConnectionStatus::Unknown,
        last_test_at: None,
        last_error: None,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionTestResult {
    pub success: bool,
    pub message: String,
    pub output: String,
}
