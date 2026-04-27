use thiserror::Error;

#[derive(Error, Debug)]
pub enum SimdEngineError {
    #[error("Arrow error: {0}")]
    Arrow(#[from] arrow::error::ArrowError),
    
    #[error("Invalid data length: expected {expected}, got {actual}")]
    InvalidLength { expected: usize, actual: usize },
    
    #[error("Invalid window size: {size}, must be positive and less than data length")]
    InvalidWindowSize { size: usize },
    
    #[error("Division by zero")]
    DivisionByZero,
    
    #[error("Not enough data points: required {required}, available {available}")]
    NotEnoughData { required: usize, available: usize },
    
    #[error("Invalid parameter: {0}")]
    InvalidParameter(String),
    
    #[error("Type mismatch: expected {expected}, got {actual}")]
    TypeMismatch { expected: String, actual: String },
    
    #[error("Other error: {0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, SimdEngineError>;
