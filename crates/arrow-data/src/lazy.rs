use crate::error::{ArrowDataError, Result};
use crate::mmap::MemoryMappedArrowFile;
use arrow::record_batch::RecordBatch;
use dashmap::DashMap;
use parking_lot::RwLock;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct DataHandle {
    id: Uuid,
    path: PathBuf,
    loaded: bool,
}

struct CacheEntry {
    data: Arc<Vec<RecordBatch>>,
    size_bytes: u64,
    last_accessed: AtomicU64,
}

pub struct LazyDataLoader {
    handles: DashMap<Uuid, DataHandle>,
    loaded_data: DashMap<Uuid, CacheEntry>,
    lru_order: RwLock<VecDeque<Uuid>>,
    max_memory_bytes: u64,
    current_memory_bytes: AtomicU64,
    max_entries: usize,
}

impl LazyDataLoader {
    pub fn new() -> Self {
        Self::with_limits(1024 * 1024 * 1024, 1000)
    }
    
    pub fn with_limits(max_memory_bytes: u64, max_entries: usize) -> Self {
        Self {
            handles: DashMap::new(),
            loaded_data: DashMap::new(),
            lru_order: RwLock::new(VecDeque::new()),
            max_memory_bytes,
            current_memory_bytes: AtomicU64::new(0),
            max_entries,
        }
    }
    
    pub fn register(&self, path: PathBuf) -> Uuid {
        let id = Uuid::new_v4();
        let handle = DataHandle {
            id,
            path,
            loaded: false,
        };
        self.handles.insert(id, handle);
        id
    }
    
    pub fn is_loaded(&self, id: &Uuid) -> bool {
        self.loaded_data.contains_key(id)
    }
    
    pub fn load(&self, id: &Uuid) -> Result<Arc<Vec<RecordBatch>>> {
        if let Some(entry) = self.loaded_data.get(id) {
            entry.last_accessed.store(Self::now_ms(), Ordering::Relaxed);
            self.touch_lru(*id);
            return Ok(entry.data.clone());
        }
        
        let handle = self.handles.get(id)
            .ok_or_else(|| ArrowDataError::DataNotLoaded(format!("Handle not found: {}", id)))?;
        
        let mut mmap_file = MemoryMappedArrowFile::new(&handle.path)?;
        let batches = mmap_file.read_all_batches()?;
        
        let size_bytes = Self::calculate_batches_size(&batches);
        let data = Arc::new(batches);
        
        let entry = CacheEntry {
            data: data.clone(),
            size_bytes,
            last_accessed: AtomicU64::new(Self::now_ms()),
        };
        
        self.evict_if_needed(size_bytes);
        
        self.loaded_data.insert(*id, entry);
        self.current_memory_bytes.fetch_add(size_bytes, Ordering::Relaxed);
        
        {
            let mut order = self.lru_order.write();
            order.push_front(*id);
        }
        
        if let Some(mut handle) = self.handles.get_mut(id) {
            handle.loaded = true;
        }
        
        Ok(data)
    }
    
    pub fn unload(&self, id: &Uuid) {
        if let Some((_, entry)) = self.loaded_data.remove(id) {
            self.current_memory_bytes.fetch_sub(entry.size_bytes, Ordering::Relaxed);
        }
        
        {
            let mut order = self.lru_order.write();
            if let Some(pos) = order.iter().position(|&x| x == *id) {
                order.remove(pos);
            }
        }
        
        if let Some(mut handle) = self.handles.get_mut(id) {
            handle.loaded = false;
        }
    }
    
    pub fn prefetch(&self, ids: &[Uuid]) {
        for id in ids {
            let _ = self.load(id);
        }
    }
    
    pub fn loaded_count(&self) -> usize {
        self.loaded_data.len()
    }
    
    pub fn registered_count(&self) -> usize {
        self.handles.len()
    }
    
    pub fn current_memory_usage(&self) -> u64 {
        self.current_memory_bytes.load(Ordering::Relaxed)
    }
    
    pub fn max_memory_limit(&self) -> u64 {
        self.max_memory_bytes
    }
    
    pub fn clear(&self) {
        self.loaded_data.clear();
        self.current_memory_bytes.store(0, Ordering::Relaxed);
        {
            let mut order = self.lru_order.write();
            order.clear();
        }
        
        for mut handle in self.handles.iter_mut() {
            handle.loaded = false;
        }
    }
    
    pub fn evict_lru(&self, count: usize) -> usize {
        let mut evicted = 0;
        let mut ids_to_evict = Vec::new();
        
        {
            let order = self.lru_order.read();
            for id in order.iter().rev().take(count) {
                ids_to_evict.push(*id);
            }
        }
        
        for id in ids_to_evict {
            self.unload(&id);
            evicted += 1;
        }
        
        evicted
    }
    
    fn touch_lru(&self, id: Uuid) {
        let mut order = self.lru_order.write();
        if let Some(pos) = order.iter().position(|&x| x == id) {
            order.remove(pos);
        }
        order.push_front(id);
    }
    
    fn evict_if_needed(&self, new_size: u64) {
        loop {
            let current_memory = self.current_memory_bytes.load(Ordering::Relaxed);
            let current_count = self.loaded_data.len();
            
            let needs_eviction = (current_memory + new_size > self.max_memory_bytes) || 
                                  (current_count >= self.max_entries);
            
            if !needs_eviction {
                break;
            }
            
            let id_to_evict = {
                let mut order = self.lru_order.write();
                order.pop_back()
            };
            
            if let Some(id) = id_to_evict {
                if let Some((_, entry)) = self.loaded_data.remove(&id) {
                    self.current_memory_bytes.fetch_sub(entry.size_bytes, Ordering::Relaxed);
                }
                
                if let Some(mut handle) = self.handles.get_mut(&id) {
                    handle.loaded = false;
                }
            } else {
                break;
            }
        }
    }
    
    fn calculate_batches_size(batches: &[RecordBatch]) -> u64 {
        batches.iter()
            .map(|batch| batch.get_array_memory_size() as u64)
            .sum()
    }
    
    fn now_ms() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
    }
}

impl Default for LazyDataLoader {
    fn default() -> Self {
        Self::new()
    }
}
