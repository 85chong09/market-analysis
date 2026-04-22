use crate::error::{ArrowDataError, Result};
use crate::mmap::MemoryMappedArrowFile;
use arrow::record_batch::RecordBatch;
use dashmap::DashMap;
use std::path::PathBuf;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct DataHandle {
    id: Uuid,
    path: PathBuf,
    loaded: bool,
}

pub struct LazyDataLoader {
    handles: DashMap<Uuid, DataHandle>,
    loaded_data: DashMap<Uuid, Arc<Vec<RecordBatch>>>,
}

impl LazyDataLoader {
    pub fn new() -> Self {
        Self {
            handles: DashMap::new(),
            loaded_data: DashMap::new(),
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
        self.handles.get(id).map(|h| h.loaded).unwrap_or(false)
    }
    
    pub fn load(&self, id: &Uuid) -> Result<Arc<Vec<RecordBatch>>> {
        if let Some(data) = self.loaded_data.get(id) {
            return Ok(data.clone());
        }
        
        let handle = self.handles.get(id)
            .ok_or_else(|| ArrowDataError::DataNotLoaded(format!("Handle not found: {}", id)))?;
        
        let mut mmap_file = MemoryMappedArrowFile::new(&handle.path)?;
        let batches = mmap_file.read_all_batches()?;
        let data = Arc::new(batches);
        
        self.loaded_data.insert(*id, data.clone());
        
        if let Some(mut handle) = self.handles.get_mut(id) {
            handle.loaded = true;
        }
        
        Ok(data)
    }
    
    pub fn unload(&self, id: &Uuid) {
        self.loaded_data.remove(id);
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
}

impl Default for LazyDataLoader {
    fn default() -> Self {
        Self::new()
    }
}
