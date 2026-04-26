use thiserror::Error;

#[derive(Error, Debug)]
pub enum BacktestError {
    #[error("Arrow error: {0}")]
    Arrow(#[from] arrow::error::ArrowError),
    
    #[error("Invalid parameter: {0}")]
    InvalidParameter(String),
    
    #[error("Data not found: {0}")]
    DataNotFound(String),
    
    #[error("Type mismatch")]
    TypeMismatch,
    
    #[error("Strategy error: {0}")]
    StrategyError(String),
    
    #[error("Order error: {0}")]
    OrderError(String),
    
    #[error("Portfolio error: {0}")]
    PortfolioError(String),
    
    #[error("Execution error: {0}")]
    ExecutionError(String),
    
    #[error("Insufficient funds: required {required}, available {available}")]
    InsufficientFunds { required: f64, available: f64 },
    
    #[error("Insufficient shares: symbol {symbol}, required {required}, available {available}")]
    InsufficientShares {
        symbol: String,
        required: f64,
        available: f64,
    },
    
    #[error("Market closed at timestamp: {0}")]
    MarketClosed(u64),
    
    #[error("Invalid order type: {0}")]
    InvalidOrderType(String),
    
    #[error("Order not found: {0}")]
    OrderNotFound(uuid::Uuid),
    
    #[error("Position not found: {0}")]
    PositionNotFound(String),
    
    #[error("Backtest not started")]
    BacktestNotStarted,
    
    #[error("Backtest already running")]
    BacktestAlreadyRunning,
    
    #[error("Backtest already completed")]
    BacktestAlreadyCompleted,
    
    #[error("Process error: {0}")]
    ProcessError(String),
    
    #[error("Shared memory error: {0}")]
    SharedMemoryError(String),
    
    #[error("Serialization error: {0}")]
    Serialization(#[from] bincode::Error),
    
    #[error("Other error: {0}")]
    Other(String),
}

impl From<arrow_data::error::ArrowDataError> for BacktestError {
    fn from(e: arrow_data::error::ArrowDataError) -> Self {
        BacktestError::Other(e.to_string())
    }
}

impl From<simd_engine::error::SimdEngineError> for BacktestError {
    fn from(e: simd_engine::error::SimdEngineError) -> Self {
        BacktestError::Other(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, BacktestError>;
