use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Version {
    pub id: Uuid,
    pub commit_ts: u64,
    pub begin_ts: u64,
    pub is_committed: bool,
    pub is_rollbacked: bool,
}

impl Version {
    pub fn new(begin_ts: u64) -> Self {
        Self {
            id: Uuid::new_v4(),
            commit_ts: 0,
            begin_ts,
            is_committed: false,
            is_rollbacked: false,
        }
    }
    
    pub fn commit(&mut self, commit_ts: u64) {
        self.commit_ts = commit_ts;
        self.is_committed = true;
    }
    
    pub fn rollback(&mut self) {
        self.is_rollbacked = true;
    }
    
    pub fn is_visible(&self, read_ts: u64) -> bool {
        if !self.is_committed {
            return false;
        }
        if self.is_rollbacked {
            return false;
        }
        self.commit_ts <= read_ts
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.commit_ts.cmp(&other.commit_ts)
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VersionedValue<T> {
    pub value: T,
    pub version: Version,
    pub next: Option<Box<VersionedValue<T>>>,
}

impl<T: Clone> VersionedValue<T> {
    pub fn new(value: T, version: Version) -> Self {
        Self {
            value,
            version,
            next: None,
        }
    }
    
    pub fn find_visible(&self, read_ts: u64) -> Option<&Self> {
        let mut current = Some(self);
        while let Some(v) = current {
            if v.version.is_visible(read_ts) {
                return Some(v);
            }
            current = v.next.as_ref().map(|x| x.as_ref());
        }
        None
    }
    
    pub fn find_latest(&self) -> &Self {
        let mut current = self;
        while let Some(next) = current.next.as_ref() {
            current = next.as_ref();
        }
        current
    }
}

#[derive(Clone, Debug)]
pub struct VersionVector {
    versions: Vec<u64>,
}

impl VersionVector {
    pub fn new() -> Self {
        Self { versions: Vec::new() }
    }
    
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            versions: Vec::with_capacity(capacity),
        }
    }
    
    pub fn update(&mut self, node_id: usize, ts: u64) {
        if node_id >= self.versions.len() {
            self.versions.resize(node_id + 1, 0);
        }
        if ts > self.versions[node_id] {
            self.versions[node_id] = ts;
        }
    }
    
    pub fn get(&self, node_id: usize) -> u64 {
        self.versions.get(node_id).copied().unwrap_or(0)
    }
    
    pub fn merge(&mut self, other: &VersionVector) {
        for (i, &ts) in other.versions.iter().enumerate() {
            self.update(i, ts);
        }
    }
    
    pub fn happens_before(&self, other: &VersionVector) -> bool {
        let len = self.versions.len().max(other.versions.len());
        let mut has_less = false;
        
        for i in 0..len {
            let a = self.versions.get(i).copied().unwrap_or(0);
            let b = other.versions.get(i).copied().unwrap_or(0);
            
            if a > b {
                return false;
            }
            if a < b {
                has_less = true;
            }
        }
        
        has_less
    }
}

impl Default for VersionVector {
    fn default() -> Self {
        Self::new()
    }
}
