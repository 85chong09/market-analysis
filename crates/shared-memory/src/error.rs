use thiserror::Error;

#[derive(Error, Debug)]
pub enum SharedMemoryError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Shared memory error: {0}")]
    SharedMemory(String),
    
    #[error("Memory mapping error: {0}")]
    Mmap(String),
    
    #[error("Segment not found: {0}")]
    SegmentNotFound(String),
    
    #[error("Segment already exists: {0}")]
    SegmentAlreadyExists(String),
    
    #[error("Invalid segment size: requested {requested}, maximum {max}")]
    InvalidSize { requested: usize, max: usize },
    
    #[error("Segment is full")]
    SegmentFull,
    
    #[error("Invalid offset: {0}")]
    InvalidOffset(usize),
    
    #[error("Serialization error: {0}")]
    Serialization(#[from] bincode::Error),
    
    #[error("Timeout: {0}")]
    Timeout(String),
    
    #[error("Other error: {0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, SharedMemoryError>;
