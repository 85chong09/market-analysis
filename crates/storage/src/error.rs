use thiserror::Error;

#[derive(Error, Debug)]
pub enum StorageError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Arrow error: {0}")]
    Arrow(#[from] arrow::error::ArrowError),
    
    #[error("Parquet error: {0}")]
    Parquet(#[from] parquet::errors::ParquetError),
    
    #[error("Tier not found: {0}")]
    TierNotFound(String),
    
    #[error("Data not found: {0}")]
    DataNotFound(String),
    
    #[error("Tier is full")]
    TierFull,
    
    #[error("Invalid tier configuration: {0}")]
    InvalidConfig(String),
    
    #[error("Cache miss: {0}")]
    CacheMiss(String),
    
    #[error("Eviction error: {0}")]
    EvictionError(String),
    
    #[error("Serialization error: {0}")]
    Serialization(#[from] bincode::Error),
    
    #[error("Other error: {0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, StorageError>;
