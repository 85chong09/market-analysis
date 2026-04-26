use thiserror::Error;

#[derive(Error, Debug)]
pub enum ActorError {
    #[error("Actor not found: {0}")]
    ActorNotFound(String),
    
    #[error("Actor already exists: {0}")]
    ActorAlreadyExists(String),
    
    #[error("Mailbox full for actor: {0}")]
    MailboxFull(String),
    
    #[error("Actor is stopped: {0}")]
    ActorStopped(String),
    
    #[error("Message send failed: {0}")]
    SendFailed(String),
    
    #[error("Message receive failed: {0}")]
    ReceiveFailed(String),
    
    #[error("Timeout: {0}")]
    Timeout(String),
    
    #[error("Invalid message type")]
    InvalidMessageType,
    
    #[error("Serialization error: {0}")]
    Serialization(#[from] bincode::Error),
    
    #[error("Other error: {0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, ActorError>;
