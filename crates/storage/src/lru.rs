use dashmap::DashMap;
use parking_lot::RwLock;
use std::collections::VecDeque;
use std::hash::Hash;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

pub struct LruCache<K, V>
where
    K: Clone + Eq + Hash + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    capacity: usize,
    max_bytes: Option<u64>,
    current_bytes: AtomicU64,
    map: DashMap<K, Arc<V>>,
    order: RwLock<VecDeque<K>>,
    size_calculator: Option<Box<dyn Fn(&V) -> u64 + Send + Sync>>,
}

impl<K, V> LruCache<K, V>
where
    K: Clone + Eq + Hash + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            max_bytes: None,
            current_bytes: AtomicU64::new(0),
            map: DashMap::new(),
            order: RwLock::new(VecDeque::new()),
            size_calculator: None,
        }
    }

    pub fn with_max_bytes(capacity: usize, max_bytes: u64) -> Self {
        Self {
            capacity,
            max_bytes: Some(max_bytes),
            current_bytes: AtomicU64::new(0),
            map: DashMap::new(),
            order: RwLock::new(VecDeque::new()),
            size_calculator: None,
        }
    }

    pub fn with_size_calculator<F>(capacity: usize, max_bytes: u64, calculator: F) -> Self
    where
        F: Fn(&V) -> u64 + Send + Sync + 'static,
    {
        Self {
            capacity,
            max_bytes: Some(max_bytes),
            current_bytes: AtomicU64::new(0),
            map: DashMap::new(),
            order: RwLock::new(VecDeque::new()),
            size_calculator: Some(Box::new(calculator)),
        }
    }

    pub fn get(&self, key: &K) -> Option<Arc<V>> {
        let result = self.map.get(key).map(|v| v.clone());
        
        if result.is_some() {
            self.move_to_front(key.clone());
        }
        
        result
    }

    pub fn put(&self, key: K, value: V) -> Option<Arc<V>> {
        let value_size = self.calculate_size(&value);
        let value = Arc::new(value);
        
        if let Some(existing) = self.map.get(&key) {
            let old_size = self.calculate_size(&existing);
            self.current_bytes.fetch_sub(old_size, Ordering::Relaxed);
            self.current_bytes.fetch_add(value_size, Ordering::Relaxed);
            
            let result = Some(existing.clone());
            drop(existing);
            
            self.map.insert(key.clone(), value.clone());
            self.move_to_front(key);
            self.evict_if_needed();
            
            return result;
        }

        self.map.insert(key.clone(), value);
        self.current_bytes.fetch_add(value_size, Ordering::Relaxed);
        
        {
            let mut order = self.order.write();
            order.push_front(key);
        }
        
        self.evict_if_needed();
        
        None
    }

    pub fn remove(&self, key: &K) -> Option<Arc<V>> {
        let result = self.map.remove(key).map(|(_, v)| v);
        
        if let Some(ref v) = result {
            let size = self.calculate_size(v);
            self.current_bytes.fetch_sub(size, Ordering::Relaxed);
        }
        
        {
            let mut order = self.order.write();
            if let Some(pos) = order.iter().position(|k| k == key) {
                order.remove(pos);
            }
        }
        
        result
    }

    pub fn contains(&self, key: &K) -> bool {
        self.map.contains_key(key)
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn current_bytes(&self) -> u64 {
        self.current_bytes.load(Ordering::Relaxed)
    }

    pub fn max_bytes(&self) -> Option<u64> {
        self.max_bytes
    }

    pub fn clear(&self) {
        self.map.clear();
        self.current_bytes.store(0, Ordering::Relaxed);
        {
            let mut order = self.order.write();
            order.clear();
        }
    }

    fn move_to_front(&self, key: K) {
        let mut order = self.order.write();
        if let Some(pos) = order.iter().position(|k| k == &key) {
            order.remove(pos);
        }
        order.push_front(key);
    }

    fn calculate_size(&self, value: &V) -> u64 {
        if let Some(ref calculator) = self.size_calculator {
            calculator(value)
        } else {
            std::mem::size_of::<V>() as u64
        }
    }

    fn evict_if_needed(&self) {
        loop {
            let len = self.map.len();
            let current_bytes = self.current_bytes.load(Ordering::Relaxed);
            
            let need_evict = if let Some(max_bytes) = self.max_bytes {
                len > self.capacity || current_bytes > max_bytes
            } else {
                len > self.capacity
            };
            
            if !need_evict {
                break;
            }
            
            let key_to_evict = {
                let mut order = self.order.write();
                order.pop_back()
            };
            
            if let Some(key) = key_to_evict {
                if let Some((_, value)) = self.map.remove(&key) {
                    let size = self.calculate_size(&value);
                    self.current_bytes.fetch_sub(size, Ordering::Relaxed);
                }
            } else {
                break;
            }
        }
    }
}

impl<K, V> Clone for LruCache<K, V>
where
    K: Clone + Eq + Hash + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    fn clone(&self) -> Self {
        Self {
            capacity: self.capacity,
            max_bytes: self.max_bytes,
            current_bytes: AtomicU64::new(self.current_bytes.load(Ordering::Relaxed)),
            map: DashMap::new(),
            order: RwLock::new(VecDeque::new()),
            size_calculator: None,
        }
    }
}

pub struct TtlCache<K, V>
where
    K: Clone + Eq + Hash + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    inner: LruCache<K, (V, u64)>,
    ttl_ms: u64,
}

impl<K, V> TtlCache<K, V>
where
    K: Clone + Eq + Hash + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    pub fn new(capacity: usize, ttl_ms: u64) -> Self {
        Self {
            inner: LruCache::new(capacity),
            ttl_ms,
        }
    }

    pub fn with_max_bytes(capacity: usize, max_bytes: u64, ttl_ms: u64) -> Self {
        Self {
            inner: LruCache::with_max_bytes(capacity, max_bytes),
            ttl_ms,
        }
    }

    pub fn get(&self, key: &K) -> Option<Arc<V>> {
        let now = Self::now_ms();
        
        if let Some(entry) = self.inner.get(key) {
            if now - entry.1 > self.ttl_ms {
                self.inner.remove(key);
                return None;
            }
            return Some(Arc::new(entry.0.clone()));
        }
        
        None
    }

    pub fn put(&self, key: K, value: V) {
        let now = Self::now_ms();
        self.inner.put(key, (value, now));
    }

    pub fn remove(&self, key: &K) -> Option<Arc<V>> {
        self.inner.remove(key).map(|entry| Arc::new(entry.0.clone()))
    }

    pub fn contains(&self, key: &K) -> bool {
        self.get(key).is_some()
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    pub fn clear(&self) {
        self.inner.clear()
    }

    fn now_ms() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
    }
}
