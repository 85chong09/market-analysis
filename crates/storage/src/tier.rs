use crate::error::{Result, StorageError};
use crate::lru::LruCache;
use arrow::record_batch::RecordBatch;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum StorageTier {
    L1Cache = 0,
    L2Cache = 1,
    Memory = 2,
    SSD = 3,
    HDD = 4,
    Remote = 5,
}

impl StorageTier {
    pub fn is_volatile(&self) -> bool {
        matches!(self, StorageTier::L1Cache | StorageTier::L2Cache | StorageTier::Memory)
    }
    
    pub fn is_persistent(&self) -> bool {
        !self.is_volatile()
    }
    
    pub fn latency_ms(&self) -> u64 {
        match self {
            StorageTier::L1Cache => 1,
            StorageTier::L2Cache => 5,
            StorageTier::Memory => 100,
            StorageTier::SSD => 10_000,
            StorageTier::HDD => 100_000,
            StorageTier::Remote => 500_000,
        }
    }
    
    pub fn cost_per_gb(&self) -> f64 {
        match self {
            StorageTier::L1Cache => 1000.0,
            StorageTier::L2Cache => 500.0,
            StorageTier::Memory => 50.0,
            StorageTier::SSD => 0.1,
            StorageTier::HDD => 0.03,
            StorageTier::Remote => 0.02,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TierStats {
    pub tier: StorageTier,
    pub total_bytes: u64,
    pub used_bytes: AtomicU64,
    pub object_count: AtomicUsize,
    pub hit_count: AtomicU64,
    pub miss_count: AtomicU64,
}

impl TierStats {
    pub fn new(tier: StorageTier, total_bytes: u64) -> Self {
        Self {
            tier,
            total_bytes,
            used_bytes: AtomicU64::new(0),
            object_count: AtomicUsize::new(0),
            hit_count: AtomicU64::new(0),
            miss_count: AtomicU64::new(0),
        }
    }
    
    pub fn hit_rate(&self) -> f64 {
        let hits = self.hit_count.load(Ordering::Relaxed);
        let misses = self.miss_count.load(Ordering::Relaxed);
        let total = hits + misses;
        if total == 0 {
            0.0
        } else {
            hits as f64 / total as f64
        }
    }
    
    pub fn usage_percent(&self) -> f64 {
        let used = self.used_bytes.load(Ordering::Relaxed);
        if self.total_bytes == 0 {
            0.0
        } else {
            used as f64 / self.total_bytes as f64 * 100.0
        }
    }
}

pub trait StorageBackend: Send + Sync + 'static {
    fn tier(&self) -> StorageTier;
    
    fn get(&self, key: &str) -> Result<Option<RecordBatch>>;
    
    fn put(&self, key: &str, batch: &RecordBatch) -> Result<()>;
    
    fn delete(&self, key: &str) -> Result<()>;
    
    fn exists(&self, key: &str) -> Result<bool>;
    
    fn stats(&self) -> &TierStats;
    
    fn capacity(&self) -> u64;
    
    fn available(&self) -> Result<u64>;
}

pub struct MemoryBackend {
    data: LruCache<String, RecordBatch>,
    stats: TierStats,
}

impl MemoryBackend {
    pub fn new(capacity_bytes: u64) -> Self {
        let max_objects = (capacity_bytes / 1024) as usize;
        let data = LruCache::with_size_calculator(
            max_objects.max(100),
            capacity_bytes,
            |batch: &RecordBatch| batch.get_array_memory_size() as u64,
        );
        
        Self {
            data,
            stats: TierStats::new(StorageTier::Memory, capacity_bytes),
        }
    }
    
    pub fn with_limits(capacity_bytes: u64, max_objects: usize) -> Self {
        let data = LruCache::with_size_calculator(
            max_objects.max(100),
            capacity_bytes,
            |batch: &RecordBatch| batch.get_array_memory_size() as u64,
        );
        
        Self {
            data,
            stats: TierStats::new(StorageTier::Memory, capacity_bytes),
        }
    }
}

impl StorageBackend for MemoryBackend {
    fn tier(&self) -> StorageTier {
        StorageTier::Memory
    }
    
    fn get(&self, key: &str) -> Result<Option<RecordBatch>> {
        match self.data.get(&key.to_string()) {
            Some(batch_arc) => {
                self.stats.hit_count.fetch_add(1, Ordering::Relaxed);
                Ok(Some((*batch_arc).clone()))
            }
            None => {
                self.stats.miss_count.fetch_add(1, Ordering::Relaxed);
                Ok(None)
            }
        }
    }
    
    fn put(&self, key: &str, batch: &RecordBatch) -> Result<()> {
        let size = batch.get_array_memory_size() as u64;
        
        if let Some(evicted) = self.data.put(key.to_string(), batch.clone()) {
            let evicted_size = evicted.get_array_memory_size() as u64;
            self.stats.used_bytes.fetch_sub(evicted_size, Ordering::Relaxed);
            self.stats.object_count.fetch_sub(1, Ordering::Relaxed);
        }
        
        self.stats.used_bytes.fetch_add(size, Ordering::Relaxed);
        self.stats.object_count.fetch_add(1, Ordering::Relaxed);
        
        Ok(())
    }
    
    fn delete(&self, key: &str) -> Result<()> {
        if let Some(batch_arc) = self.data.remove(&key.to_string()) {
            let size = batch_arc.get_array_memory_size() as u64;
            self.stats.used_bytes.fetch_sub(size, Ordering::Relaxed);
            self.stats.object_count.fetch_sub(1, Ordering::Relaxed);
        }
        Ok(())
    }
    
    fn exists(&self, key: &str) -> Result<bool> {
        Ok(self.data.contains(&key.to_string()))
    }
    
    fn stats(&self) -> &TierStats {
        &self.stats
    }
    
    fn capacity(&self) -> u64 {
        self.stats.total_bytes
    }
    
    fn available(&self) -> Result<u64> {
        Ok(self.capacity().saturating_sub(self.stats.used_bytes.load(Ordering::Relaxed)))
    }
}
