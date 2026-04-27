use thiserror::Error;

#[derive(Error, Debug)]
pub enum MvccError {
    #[error("Transaction aborted: {0}")]
    TransactionAborted(String),
    
    #[error("Write conflict: key {key} has been modified by another transaction")]
    WriteConflict { key: String },
    
    #[error("Read conflict: version {version} no longer visible")]
    ReadConflict { version: u64 },
    
    #[error("Key not found: {0}")]
    KeyNotFound(String),
    
    #[error("Transaction already committed")]
    AlreadyCommitted,
    
    #[error("Transaction already rolled back")]
    AlreadyRolledBack,
    
    #[error("Invalid transaction state")]
    InvalidState,
    
    #[error("Serialization error: {0}")]
    Serialization(#[from] bincode::Error),
    
    #[error("Other error: {0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, MvccError>;
