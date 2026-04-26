pub mod commands;
pub mod state;

pub use commands::*;
pub use state::*;

use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppState {
    pub data_dir: PathBuf,
    pub backtests: DashMap<Uuid, BacktestState>,
    pub strategies: DashMap<Uuid, StrategyInfo>,
    pub symbols: DashMap<String, SymbolInfo>,
    pub event_counter: AtomicU64,
}

impl AppState {
    pub fn new() -> Self {
        let data_dir = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("market-analysis");
        
        Self {
            data_dir,
            backtests: DashMap::new(),
            strategies: DashMap::new(),
            symbols: DashMap::new(),
            event_counter: AtomicU64::new(0),
        }
    }
    
    pub fn next_event_id(&self) -> u64 {
        self.event_counter.fetch_add(1, Ordering::SeqCst)
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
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
