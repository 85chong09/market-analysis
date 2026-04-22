use crate::error::{MvccError, Result};
use crate::transaction::{Transaction, TransactionManager};
use crate::version::{Version, VersionedValue};
use dashmap::DashMap;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use uuid::Uuid;

pub struct MvccStore<K, V>
where
    K: Clone + std::hash::Hash + Eq + Send + Sync + 'static,
    V: Clone + Serialize + DeserializeOwned + Send + Sync + 'static,
{
    data: DashMap<K, VersionedValue<V>>,
    txn_manager: Arc<TransactionManager>,
}

impl<K, V> MvccStore<K, V>
where
    K: Clone + std::hash::Hash + Eq + Send + Sync + 'static,
    V: Clone + Serialize + DeserializeOwned + Send + Sync + 'static,
{
    pub fn new() -> Self {
        Self {
            data: DashMap::new(),
            txn_manager: Arc::new(TransactionManager::new()),
        }
    }
    
    pub fn with_txn_manager(txn_manager: Arc<TransactionManager>) -> Self {
        Self {
            data: DashMap::new(),
            txn_manager,
        }
    }
    
    pub fn get(&self, key: &K, read_ts: u64) -> Option<V> {
        self.data.get(key).and_then(|versioned| {
            versioned
                .find_visible(read_ts)
                .map(|v| v.value.clone())
        })
    }
    
    pub fn put(&self, key: K, value: V, txn: &Transaction) -> Result<()> {
        if txn.state != crate::transaction::TransactionState::Active {
            return Err(MvccError::InvalidState);
        }
        
        let version = Version::new(txn.begin_ts);
        
        let new_versioned = VersionedValue::new(value, version);
        
        self.data
            .entry(key)
            .and_modify(|existing| {
                let mut current = Box::new(existing.clone());
                let mut new_node = new_versioned.clone();
                new_node.next = Some(current);
                *existing = new_node;
            })
            .or_insert(new_versioned);
        
        Ok(())
    }
    
    pub fn delete(&self, key: &K, txn: &Transaction) -> Result<()> {
        if txn.state != crate::transaction::TransactionState::Active {
            return Err(MvccError::InvalidState);
        }
        
        if let Some(mut versioned) = self.data.get_mut(key) {
            let version = Version::new(txn.begin_ts);
            let tombstone = VersionedValue::new(versioned.value.clone(), version);
            versioned.next = Some(Box::new(tombstone));
        }
        
        Ok(())
    }
    
    pub fn begin_txn(&self) -> Transaction {
        self.txn_manager.begin()
    }
    
    pub fn commit_txn(&self, txn: Transaction) -> Result<()> {
        self.txn_manager.commit(txn)
    }
    
    pub fn rollback_txn(&self, txn: Transaction) -> Result<()> {
        self.txn_manager.rollback(txn)
    }
    
    pub fn len(&self) -> usize {
        self.data.len()
    }
    
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
    
    pub fn contains_key(&self, key: &K) -> bool {
        self.data.contains_key(key)
    }
}

impl<K, V> Default for MvccStore<K, V>
where
    K: Clone + std::hash::Hash + Eq + Send + Sync + 'static,
    V: Clone + Serialize + DeserializeOwned + Send + Sync + 'static,
{
    fn default() -> Self {
        Self::new()
    }
}
