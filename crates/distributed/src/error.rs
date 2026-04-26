use thiserror::Error;

#[derive(Error, Debug)]
pub enum DistributedError {
    #[error("Node not found: {0}")]
    NodeNotFound(String),
    
    #[error("Node already exists: {0}")]
    NodeAlreadyExists(String),
    
    #[error("Node is unreachable: {0}")]
    NodeUnreachable(String),
    
    #[error("Cluster not initialized")]
    ClusterNotInitialized,
    
    #[error("Cluster already exists: {0}")]
    ClusterAlreadyExists(String),
    
    #[error("RPC error: {0}")]
    Rpc(String),
    
    #[error("Raft error: {0}")]
    Raft(String),
    
    #[error("Timeout: {0}")]
    Timeout(String),
    
    #[error("Leader election failed")]
    LeaderElectionFailed,
    
    #[error("Not the leader")]
    NotLeader,
    
    #[error("Quorum not reached")]
    QuorumNotReached,
    
    #[error("Serialization error: {0}")]
    Serialization(#[from] bincode::Error),
    
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Other error: {0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, DistributedError>;
