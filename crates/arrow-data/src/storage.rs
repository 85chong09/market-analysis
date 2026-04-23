use crate::error::{ArrowDataError, Result};
use crate::market_data::{generate_simulated_data, klines_to_record_batch, KLine};
use crate::mmap::{write_arrow_file, MemoryMappedArrowFile};
use arrow::record_batch::RecordBatch;
use chrono::{DateTime, Datelike, Utc};
use dashmap::DashMap;
use std::path::PathBuf;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone)]
pub struct PartitionKey {
    pub symbol: String,
    pub year: i32,
    pub month: u32,
}

impl std::hash::Hash for PartitionKey {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.symbol.hash(state);
        self.year.hash(state);
        self.month.hash(state);
    }
}

impl PartialEq for PartitionKey {
    fn eq(&self, other: &Self) -> bool {
        self.symbol == other.symbol && self.year == other.year && self.month == other.month
    }
}

impl Eq for PartitionKey {}

pub struct StorageEngine {
    base_path: PathBuf,
    partitions: DashMap<PartitionKey, PathBuf>,
    index: DashMap<String, Vec<PartitionKey>>,
}

impl StorageEngine {
    pub fn new(base_path: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&base_path)?;
        
        Ok(Self {
            base_path,
            partitions: DashMap::new(),
            index: DashMap::new(),
        })
    }
    
    pub fn store_klines(&self, symbol: &str, klines: &[KLine]) -> Result<()> {
        if klines.is_empty() {
            return Ok(());
        }
        
        let grouped = self.group_by_partition(klines);
        
        for (key, batch_klines) in grouped {
            let path = self.get_partition_path(&key);
            
            let existing_data = if path.exists() {
                let mut mmap = MemoryMappedArrowFile::new(&path)?;
                mmap.read_all_batches()?
            } else {
                Vec::new()
            };
            
            let new_batch = klines_to_record_batch(&batch_klines)?;
            
            let mut all_batches = existing_data;
            all_batches.push(new_batch);
            
            std::fs::create_dir_all(path.parent().unwrap())?;
            write_arrow_file(&all_batches, &path)?;
            
            self.partitions.insert(key.clone(), path);
            self.index
                .entry(symbol.to_string())
                .or_default()
                .push(key);
        }
        
        Ok(())
    }
    
    fn group_by_partition(&self, klines: &[KLine]) -> Vec<(PartitionKey, Vec<KLine>)> {
        let mut groups: std::collections::HashMap<PartitionKey, Vec<KLine>> = std::collections::HashMap::new();
        
        for kline in klines {
            let key = PartitionKey {
                symbol: kline.symbol.clone(),
                year: kline.timestamp.year(),
                month: kline.timestamp.month(),
            };
            groups.entry(key).or_default().push(kline.clone());
        }
        
        groups.into_iter().collect()
    }
    
    fn get_partition_path(&self, key: &PartitionKey) -> PathBuf {
        self.base_path
            .join(&key.symbol)
            .join(format!("{}", key.year))
            .join(format!("{:02}", key.month))
            .join("data.arrow")
    }
    
    pub fn query(
        &self,
        symbol: &str,
        start_time: Option<DateTime<Utc>>,
        end_time: Option<DateTime<Utc>>,
    ) -> Result<Vec<RecordBatch>> {
        let partition_keys = self.index.get(symbol)
            .ok_or_else(|| ArrowDataError::DataNotLoaded(format!("No data for symbol: {}", symbol)))?;
        
        let mut results = Vec::new();
        
        for key in partition_keys.iter() {
            if self.should_include_partition(key, start_time, end_time) {
                if let Some(path) = self.partitions.get(key) {
                    let mut mmap = MemoryMappedArrowFile::new(&path)?;
                    let batches = mmap.read_all_batches()?;
                    results.extend(batches);
                }
            }
        }
        
        Ok(results)
    }
    
    fn should_include_partition(
        &self,
        key: &PartitionKey,
        start_time: Option<DateTime<Utc>>,
        end_time: Option<DateTime<Utc>>,
    ) -> bool {
        if start_time.is_none() && end_time.is_none() {
            return true;
        }
        
        let partition_start = chrono::DateTime::<Utc>::from_naive_utc_and_offset(
            chrono::NaiveDate::from_ymd_opt(key.year, key.month, 1)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap(),
            Utc,
        );
        
        let next_month = if key.month == 12 {
            chrono::NaiveDate::from_ymd_opt(key.year + 1, 1, 1)
        } else {
            chrono::NaiveDate::from_ymd_opt(key.year, key.month + 1, 1)
        };
        
        let partition_end = chrono::DateTime::<Utc>::from_naive_utc_and_offset(
            next_month
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap(),
            Utc,
        );
        
        if let Some(start) = start_time {
            if partition_end <= start {
                return false;
            }
        }
        
        if let Some(end) = end_time {
            if partition_start >= end {
                return false;
            }
        }
        
        true
    }
}
