use crate::error::{MvccError, Result};
use crate::transaction::{Transaction, TransactionManager};
use crate::version::{Version, VersionedValue};
use dashmap::DashMap;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MvccConfig {
    pub max_versions_per_key: usize,
    pub max_committed_transactions: usize,
    pub enable_automatic_vacuum: bool,
    pub vacuum_threshold: usize,
}

impl Default for MvccConfig {
    fn default() -> Self {
        Self {
            max_versions_per_key: 100,
            max_committed_transactions: 1000,
            enable_automatic_vacuum: true,
            vacuum_threshold: 100,
        }
    }
}

impl MvccConfig {
    pub fn conservative() -> Self {
        Self {
            max_versions_per_key: 10,
            max_committed_transactions: 100,
            enable_automatic_vacuum: true,
            vacuum_threshold: 10,
        }
    }
    
    pub fn aggressive() -> Self {
        Self {
            max_versions_per_key: 1000,
            max_committed_transactions: 10000,
            enable_automatic_vacuum: false,
            vacuum_threshold: 1000,
        }
    }
}

pub struct MvccStore<K, V>
where
    K: Clone + std::hash::Hash + Eq + Send + Sync + 'static,
    V: Clone + Serialize + DeserializeOwned + Send + Sync + 'static,
{
    data: DashMap<K, VersionedValue<V>>,
    txn_manager: Arc<TransactionManager>,
    config: MvccConfig,
    operation_count: AtomicU64,
}

impl<K, V> MvccStore<K, V>
where
    K: Clone + std::hash::Hash + Eq + Send + Sync + 'static,
    V: Clone + Serialize + DeserializeOwned + Send + Sync + 'static,
{
    pub fn new() -> Self {
        Self::with_config(MvccConfig::default())
    }
    
    pub fn with_config(config: MvccConfig) -> Self {
        Self {
            data: DashMap::new(),
            txn_manager: Arc::new(TransactionManager::with_config(
                config.max_committed_transactions,
                config.enable_automatic_vacuum,
            )),
            config,
            operation_count: AtomicU64::new(0),
        }
    }
    
    pub fn with_txn_manager(txn_manager: Arc<TransactionManager>) -> Self {
        Self {
            data: DashMap::new(),
            txn_manager,
            config: MvccConfig::default(),
            operation_count: AtomicU64::new(0),
        }
    }
    
    pub fn config(&self) -> &MvccConfig {
        &self.config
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
                
                self.trim_versions(existing);
            })
            .or_insert(new_versioned);
        
        self.increment_operation_count();
        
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
            
            self.trim_versions(&mut versioned);
        }
        
        self.increment_operation_count();
        
        Ok(())
    }
    
    fn trim_versions(&self, versioned: &mut VersionedValue<V>) {
        let max_versions = self.config.max_versions_per_key;
        let mut count = 1;
        let mut current = versioned;
        
        while count < max_versions {
            if current.next.is_none() {
                return;
            }
            count += 1;
            current = current.next.as_mut().unwrap();
        }
        
        current.next = None;
    }
    
    fn increment_operation_count(&self) {
        let count = self.operation_count.fetch_add(1, Ordering::Relaxed);
        
        if self.config.enable_automatic_vacuum && 
           (count + 1) % self.config.vacuum_threshold as u64 == 0 {
            self.vacuum();
        }
    }
    
    pub fn vacuum(&self) -> usize {
        let mut cleaned = 0;
        
        for mut entry in self.data.iter_mut() {
            let (key, versioned) = entry.pair_mut();
            
            let version_count = self.count_versions(versioned);
            if version_count > self.config.max_versions_per_key {
                self.trim_versions(versioned);
                cleaned += version_count - self.config.max_versions_per_key;
            }
        }
        
        cleaned
    }
    
    fn count_versions(&self, versioned: &VersionedValue<V>) -> usize {
        let mut count = 1;
        let mut current = versioned;
        while let Some(next) = current.next.as_ref() {
            count += 1;
            current = next;
        }
        count
    }
    
    pub fn vacuum_older_than(&self, oldest_visible_ts: u64) -> usize {
        let mut cleaned = 0;
        
        for mut entry in self.data.iter_mut() {
            let (key, versioned) = entry.pair_mut();
            
            cleaned += self.cleanup_old_versions(versioned, oldest_visible_ts);
        }
        
        cleaned
    }
    
    fn cleanup_old_versions(&self, versioned: &mut VersionedValue<V>, oldest_visible_ts: u64) -> usize {
        let mut cleaned = 0;
        let mut current = versioned;
        
        loop {
            let should_remove = {
                let next = current.next.as_mut();
                if next.is_none() {
                    break;
                }
                let next = next.unwrap();
                next.version.commit_ts < oldest_visible_ts && next.version.is_visible(oldest_visible_ts)
            };
            
            if should_remove {
                if current.next.as_ref().unwrap().next.is_some() {
                    let next_next = current.next.as_mut().unwrap().next.take();
                    current.next = next_next;
                    cleaned += 1;
                } else {
                    break;
                }
            } else {
                let next_ref = current.next.as_mut().unwrap();
                current = next_ref;
            }
        }
        
        cleaned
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
    
    pub fn clear(&self) {
        self.data.clear();
        self.operation_count.store(0, Ordering::Relaxed);
    }
    
    pub fn total_versions(&self) -> usize {
        self.data.iter()
            .map(|entry| self.count_versions(&entry.value()))
            .sum()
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
