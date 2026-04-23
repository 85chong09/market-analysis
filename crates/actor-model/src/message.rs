use serde::{Deserialize, Serialize};
use std::any::Any;
use std::fmt::Debug;
use uuid::Uuid;

pub trait Message: Clone + Debug + Send + Sync + 'static {
    fn type_name(&self) -> &'static str;
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Envelope {
    pub id: Uuid,
    pub sender: Option<ActorId>,
    pub recipient: ActorId,
    pub timestamp: u64,
    pub payload_type: String,
    #[serde(with = "serde_bytes")]
    pub payload: Vec<u8>,
}

impl Envelope {
    pub fn new<M: Message + Serialize>(
        sender: Option<ActorId>,
        recipient: ActorId,
        message: &M,
    ) -> Self {
        let payload = bincode::serialize(message).unwrap_or_default();
        
        Self {
            id: Uuid::new_v4(),
            sender,
            recipient,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos() as u64,
            payload_type: message.type_name().to_string(),
            payload,
        }
    }
    
    pub fn deserialize<M: for<'de> Deserialize<'de>>(&self) -> Option<M> {
        bincode::deserialize(&self.payload).ok()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ActorId {
    pub id: Uuid,
    pub path: String,
}

impl ActorId {
    pub fn new(path: &str) -> Self {
        Self {
            id: Uuid::new_v4(),
            path: path.to_string(),
        }
    }
    
    pub fn with_id(id: Uuid, path: &str) -> Self {
        Self {
            id,
            path: path.to_string(),
        }
    }
}

impl std::fmt::Display for ActorId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}@{}", self.path, self.id)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SystemMessage {
    pub message_type: SystemMessageType,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum SystemMessageType {
    Start,
    Stop,
    Restart,
    PoisonPill,
    Heartbeat,
}

impl Message for SystemMessage {
    fn type_name(&self) -> &'static str {
        "SystemMessage"
    }
}
