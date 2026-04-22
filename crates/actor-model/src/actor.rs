use crate::error::{ActorError, Result};
use crate::message::{ActorId, Envelope, Message};
use async_trait::async_trait;
use crossbeam_channel::{bounded, Receiver, Sender};
use dashmap::DashMap;
use parking_lot::RwLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use uuid::Uuid;

#[async_trait]
pub trait Actor: Send + Sync + 'static {
    fn id(&self) -> &ActorId;
    
    async fn receive(&mut self, envelope: Envelope) -> Result<()>;
    
    async fn pre_start(&mut self) -> Result<()> {
        Ok(())
    }
    
    async fn post_stop(&mut self) -> Result<()> {
        Ok(())
    }
}

pub struct ActorCell {
    pub id: ActorId,
    pub mailbox: (Sender<Envelope>, Receiver<Envelope>),
    pub running: AtomicBool,
    pub message_count: AtomicUsize,
    pub actor: RwLock<Option<Box<dyn Actor>>>,
}

impl ActorCell {
    pub fn new(id: ActorId, mailbox_size: usize) -> Self {
        let mailbox = bounded(mailbox_size);
        
        Self {
            id,
            mailbox,
            running: AtomicBool::new(false),
            message_count: AtomicUsize::new(0),
            actor: RwLock::new(None),
        }
    }
    
    pub fn with_actor(id: ActorId, actor: Box<dyn Actor>, mailbox_size: usize) -> Self {
        let cell = Self::new(id, mailbox_size);
        *cell.actor.write() = Some(actor);
        cell
    }
    
    pub fn send(&self, envelope: Envelope) -> Result<()> {
        if !self.running.load(Ordering::Relaxed) {
            return Err(ActorError::ActorStopped(self.id.to_string()));
        }
        
        self.mailbox
            .0
            .try_send(envelope)
            .map_err(|_| ActorError::MailboxFull(self.id.to_string()))?;
        
        self.message_count.fetch_add(1, Ordering::Relaxed);
        
        Ok(())
    }
    
    pub fn try_receive(&self) -> Option<Envelope> {
        self.mailbox.1.try_recv().ok()
    }
    
    pub fn receive_blocking(&self) -> Option<Envelope> {
        self.mailbox.1.recv().ok()
    }
    
    pub fn start(&self) {
        self.running.store(true, Ordering::Release);
    }
    
    pub fn stop(&self) {
        self.running.store(false, Ordering::Release);
    }
    
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }
    
    pub fn message_count(&self) -> usize {
        self.message_count.load(Ordering::Relaxed)
    }
}

pub struct ActorRegistry {
    actors: DashMap<ActorId, Arc<ActorCell>>,
    path_index: DashMap<String, ActorId>,
}

impl ActorRegistry {
    pub fn new() -> Self {
        Self {
            actors: DashMap::new(),
            path_index: DashMap::new(),
        }
    }
    
    pub fn register(&self, cell: Arc<ActorCell>) -> Result<()> {
        let id = cell.id.clone();
        let path = cell.id.path.clone();
        
        if self.actors.contains_key(&id) {
            return Err(ActorError::ActorAlreadyExists(id.to_string()));
        }
        
        self.path_index.insert(path, id.clone());
        self.actors.insert(id, cell);
        
        Ok(())
    }
    
    pub fn unregister(&self, id: &ActorId) -> Option<Arc<ActorCell>> {
        self.path_index.remove(&id.path);
        self.actors.remove(id).map(|(_, cell)| cell)
    }
    
    pub fn get(&self, id: &ActorId) -> Option<Arc<ActorCell>> {
        self.actors.get(id).map(|cell| cell.clone())
    }
    
    pub fn get_by_path(&self, path: &str) -> Option<Arc<ActorCell>> {
        self.path_index
            .get(path)
            .and_then(|id| self.actors.get(&*id).map(|cell| cell.clone()))
    }
    
    pub fn contains(&self, id: &ActorId) -> bool {
        self.actors.contains_key(id)
    }
    
    pub fn len(&self) -> usize {
        self.actors.len()
    }
    
    pub fn is_empty(&self) -> bool {
        self.actors.is_empty()
    }
    
    pub fn all_actors(&self) -> Vec<Arc<ActorCell>> {
        self.actors.iter().map(|entry| entry.value().clone()).collect()
    }
}

impl Default for ActorRegistry {
    fn default() -> Self {
        Self::new()
    }
}
