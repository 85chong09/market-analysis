use crate::error::{MvccError, Result};
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum TransactionState {
    Active,
    Committed,
    RolledBack,
}

#[derive(Clone, Debug)]
pub struct Transaction {
    pub id: Uuid,
    pub begin_ts: u64,
    pub commit_ts: Option<u64>,
    pub state: TransactionState,
    pub writes: DashMap<String, Vec<u8>>,
    pub reads: DashMap<String, u64>,
}

impl Transaction {
    pub fn new(begin_ts: u64) -> Self {
        Self {
            id: Uuid::new_v4(),
            begin_ts,
            commit_ts: None,
            state: TransactionState::Active,
            writes: DashMap::new(),
            reads: DashMap::new(),
        }
    }
    
    pub fn read<T: for<'de> Deserialize<'de> + Clone + 'static>(&self, key: &str) -> Result<Option<T>> {
        if self.state != TransactionState::Active {
            return Err(MvccError::InvalidState);
        }
        
        if let Some(write) = self.writes.get(key) {
            let value: T = bincode::deserialize(write.value())?;
            return Ok(Some(value));
        }
        
        self.reads.insert(key.to_string(), self.begin_ts);
        Ok(None)
    }
    
    pub fn write<T: Serialize + Send + Sync + 'static>(&mut self, key: &str, value: T) -> Result<()> {
        if self.state != TransactionState::Active {
            return Err(MvccError::InvalidState);
        }
        
        let serialized = bincode::serialize(&value)?;
        self.writes.insert(key.to_string(), serialized);
        Ok(())
    }
    
    pub fn delete(&mut self, key: &str) -> Result<()> {
        if self.state != TransactionState::Active {
            return Err(MvccError::InvalidState);
        }
        
        self.writes.remove(key);
        Ok(())
    }
    
    pub fn commit(&mut self, commit_ts: u64) -> Result<()> {
        if self.state != TransactionState::Active {
            return Err(MvccError::AlreadyCommitted);
        }
        
        self.commit_ts = Some(commit_ts);
        self.state = TransactionState::Committed;
        Ok(())
    }
    
    pub fn rollback(&mut self) -> Result<()> {
        if self.state != TransactionState::Active {
            return Err(MvccError::AlreadyRolledBack);
        }
        
        self.state = TransactionState::RolledBack;
        self.writes.clear();
        self.reads.clear();
        Ok(())
    }
}

pub struct TransactionManager {
    next_ts: AtomicU64,
    active_transactions: DashMap<Uuid, Transaction>,
    committed_transactions: DashMap<Uuid, Transaction>,
    max_committed: usize,
    enable_vacuum: bool,
}

impl TransactionManager {
    pub fn new() -> Self {
        Self::with_config(1000, true)
    }
    
    pub fn with_config(max_committed: usize, enable_vacuum: bool) -> Self {
        Self {
            next_ts: AtomicU64::new(1),
            active_transactions: DashMap::new(),
            committed_transactions: DashMap::new(),
            max_committed,
            enable_vacuum,
        }
    }
    
    pub fn begin(&self) -> Transaction {
        let ts = self.next_ts.fetch_add(1, Ordering::SeqCst);
        let txn = Transaction::new(ts);
        self.active_transactions.insert(txn.id, txn.clone());
        txn
    }
    
    pub fn commit(&self, mut txn: Transaction) -> Result<()> {
        let commit_ts = self.next_ts.fetch_add(1, Ordering::SeqCst);
        txn.commit(commit_ts)?;
        
        self.active_transactions.remove(&txn.id);
        self.committed_transactions.insert(txn.id, txn);
        
        if self.enable_vacuum {
            self.vacuum_committed();
        }
        
        Ok(())
    }
    
    fn vacuum_committed(&self) {
        let committed = self.committed_transactions.len();
        if committed > self.max_committed {
            let to_remove = committed - self.max_committed;
            
            let mut ids: Vec<(Uuid, u64)> = self.committed_transactions
                .iter()
                .map(|entry| (entry.id, entry.value().commit_ts.unwrap_or(0)))
                .collect();
            
            ids.sort_by_key(|&(_, ts)| ts);
            
            for (id, _) in ids.iter().take(to_remove) {
                self.committed_transactions.remove(id);
            }
        }
    }
    
    pub fn rollback(&self, mut txn: Transaction) -> Result<()> {
        txn.rollback()?;
        self.active_transactions.remove(&txn.id);
        Ok(())
    }
    
    pub fn get_active_count(&self) -> usize {
        self.active_transactions.len()
    }
    
    pub fn get_committed_count(&self) -> usize {
        self.committed_transactions.len()
    }
    
    pub fn current_ts(&self) -> u64 {
        self.next_ts.load(Ordering::Relaxed)
    }
}

impl Default for TransactionManager {
    fn default() -> Self {
        Self::new()
    }
}
