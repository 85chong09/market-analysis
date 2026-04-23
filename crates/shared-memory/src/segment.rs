use crate::error::{Result, SharedMemoryError};
use memmap2::{Mmap, MmapMut};
use serde::{de::DeserializeOwned, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use uuid::Uuid;

const SEGMENT_HEADER_SIZE: usize = 128;
const MAX_SEGMENT_SIZE: usize = 1024 * 1024 * 1024;

#[repr(C)]
pub struct SegmentHeader {
    pub magic: u64,
    pub version: u32,
    pub segment_id: Uuid,
    pub size: usize,
    pub used: AtomicUsize,
    pub reference_count: AtomicUsize,
    pub created_at: u64,
    pub modified_at: AtomicU64,
}

pub struct SharedMemorySegment {
    pub id: Uuid,
    pub name: String,
    pub size: usize,
    header: *mut SegmentHeader,
    data: *mut u8,
    mmap: MmapMut,
    _owner: bool,
}

unsafe impl Send for SharedMemorySegment {}
unsafe impl Sync for SharedMemorySegment {}

impl SharedMemorySegment {
    pub fn create(name: &str, size: usize) -> Result<Self> {
        if size > MAX_SEGMENT_SIZE {
            return Err(SharedMemoryError::InvalidSize {
                requested: size,
                max: MAX_SEGMENT_SIZE,
            });
        }
        
        let actual_size = size + SEGMENT_HEADER_SIZE;
        
        let shmem = shared_memory::SharedMemory::create(
            name,
            true,
            true,
            actual_size,
        )
        .map_err(|e| SharedMemoryError::SharedMemory(e.to_string()))?;
        
        let mmap = unsafe {
            MmapMut::map_mut(&shmem)
                .map_err(|e| SharedMemoryError::Mmap(e.to_string()))?
        };
        
        let id = Uuid::new_v4();
        let header_ptr = mmap.as_ptr() as *mut SegmentHeader;
        
        unsafe {
            let header = &mut *header_ptr;
            header.magic = 0x53484d5f534547u64;
            header.version = 1;
            header.segment_id = id;
            header.size = actual_size;
            header.used = AtomicUsize::new(SEGMENT_HEADER_SIZE);
            header.reference_count = AtomicUsize::new(1);
            header.created_at = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs();
            header.modified_at = AtomicU64::new(header.created_at);
        }
        
        let data_ptr = unsafe { mmap.as_ptr().add(SEGMENT_HEADER_SIZE) as *mut u8 };
        
        Ok(Self {
            id,
            name: name.to_string(),
            size: actual_size,
            header: header_ptr,
            data: data_ptr,
            mmap,
            _owner: true,
        })
    }
    
    pub fn open(name: &str) -> Result<Self> {
        let shmem = shared_memory::SharedMemory::open(
            name,
            true,
            true,
        )
        .map_err(|e| SharedMemoryError::SharedMemory(e.to_string()))?;
        
        let size = shmem.len();
        let mmap = unsafe {
            MmapMut::map_mut(&shmem)
                .map_err(|e| SharedMemoryError::Mmap(e.to_string()))?
        };
        
        let header_ptr = mmap.as_ptr() as *mut SegmentHeader;
        let id = unsafe { (*header_ptr).segment_id };
        
        let data_ptr = unsafe { mmap.as_ptr().add(SEGMENT_HEADER_SIZE) as *mut u8 };
        
        unsafe {
            (*header_ptr).reference_count.fetch_add(1, Ordering::SeqCst);
        }
        
        Ok(Self {
            id,
            name: name.to_string(),
            size,
            header: header_ptr,
            data: data_ptr,
            mmap,
            _owner: false,
        })
    }
    
    pub fn used(&self) -> usize {
        unsafe { (*self.header).used.load(Ordering::Relaxed) }
    }
    
    pub fn available(&self) -> usize {
        self.size - self.used()
    }
    
    pub fn allocate(&mut self, size: usize) -> Result<usize> {
        let current_used = unsafe { (*self.header).used.load(Ordering::Acquire) };
        let new_used = current_used + size;
        
        if new_used > self.size {
            return Err(SharedMemoryError::SegmentFull);
        }
        
        unsafe {
            (*self.header)
                .used
                .compare_exchange(current_used, new_used, Ordering::Release, Ordering::Relaxed)
                .map_err(|_| SharedMemoryError::SegmentFull)?;
            
            (*self.header)
                .modified_at
                .store(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs(),
                    Ordering::Relaxed,
                );
        }
        
        Ok(current_used - SEGMENT_HEADER_SIZE)
    }
    
    pub fn write<T: Serialize>(&mut self, offset: usize, data: &T) -> Result<()> {
        let bytes = bincode::serialize(data)?;
        
        if offset + bytes.len() > self.size - SEGMENT_HEADER_SIZE {
            return Err(SharedMemoryError::InvalidOffset(offset));
        }
        
        unsafe {
            std::ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                self.data.add(offset),
                bytes.len(),
            );
        }
        
        Ok(())
    }
    
    pub fn read<T: DeserializeOwned>(&self, offset: usize, size: usize) -> Result<T> {
        if offset + size > self.size - SEGMENT_HEADER_SIZE {
            return Err(SharedMemoryError::InvalidOffset(offset));
        }
        
        let bytes = unsafe {
            std::slice::from_raw_parts(self.data.add(offset), size)
        };
        
        let data = bincode::deserialize(bytes)?;
        Ok(data)
    }
    
    pub fn as_slice(&self) -> &[u8] {
        unsafe {
            std::slice::from_raw_parts(self.data, self.size - SEGMENT_HEADER_SIZE)
        }
    }
    
    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        unsafe {
            std::slice::from_raw_parts_mut(self.data, self.size - SEGMENT_HEADER_SIZE)
        }
    }
    
    pub fn reference_count(&self) -> usize {
        unsafe { (*self.header).reference_count.load(Ordering::Relaxed) }
    }
}

impl Drop for SharedMemorySegment {
    fn drop(&mut self) {
        unsafe {
            let count = (*self.header).reference_count.fetch_sub(1, Ordering::SeqCst);
            if count == 1 && self._owner {
                let _ = shared_memory::SharedMemory::delete(&self.name);
            }
        }
    }
}
