use thiserror::Error;

#[derive(Error, Debug)]
pub enum ArrowDataError {
    #[error("Arrow error: {0}")]
    Arrow(#[from] arrow::error::ArrowError),
    
    #[error("Parquet error: {0}")]
    Parquet(#[from] parquet::errors::ParquetError),
    
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Memory mapping error: {0}")]
    Mmap(String),
    
    #[error("Schema mismatch: expected {expected}, got {actual}")]
    SchemaMismatch { expected: String, actual: String },
    
    #[error("Invalid data type: {0}")]
    InvalidDataType(String),
    
    #[error("Index out of bounds: index {index}, length {length}")]
    IndexOutOfBounds { index: usize, length: usize },
    
    #[error("Data not loaded: {0}")]
    DataNotLoaded(String),
    
    #[error("Serialization error: {0}")]
    Serialization(#[from] bincode::Error),
    
    #[error("Other error: {0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, ArrowDataError>;
