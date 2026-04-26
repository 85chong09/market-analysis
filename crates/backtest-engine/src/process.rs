use crate::error::{BacktestError, Result};
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use tokio::process::Command;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProcessConfig {
    pub id: Uuid,
    pub name: String,
    pub executable: PathBuf,
    pub args: Vec<String>,
    pub env: std::collections::HashMap<String, String>,
    pub shared_memory_size: usize,
    pub shared_memory_name: String,
    pub working_directory: Option<PathBuf>,
}

pub struct BacktestProcess {
    pub id: Uuid,
    pub config: ProcessConfig,
    pub status: ProcessStatus,
    pub start_time: Option<u64>,
    pub end_time: Option<u64>,
    pub is_running: Arc<AtomicBool>,
    pub progress: Arc<AtomicU64>,
    pub child: Option<tokio::process::Child>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ProcessStatus {
    Pending,
    Running,
    Paused,
    Completed,
    Error,
    Killed,
}

pub struct ProcessManager {
    pub processes: dashmap::DashMap<Uuid, BacktestProcess>,
    pub max_concurrent: usize,
    pub shared_memory_base_name: String,
}

impl ProcessManager {
    pub fn new(max_concurrent: usize) -> Self {
        Self {
            processes: dashmap::DashMap::new(),
            max_concurrent,
            shared_memory_base_name: "backtest_shm_".to_string(),
        }
    }
    
    pub async fn spawn_process(
        &self,
        config: &mut ProcessConfig,
    ) -> Result<Uuid> {
        let id = Uuid::new_v4();
        config.id = id;
        config.shared_memory_name = format!("{}{}", self.shared_memory_base_name, id);
        
        let mut command = Command::new(&config.executable);
        
        command.args(&config.args);
        
        for (key, value) in &config.env {
            command.env(key, value);
        }
        
        if let Some(wd) = &config.working_directory {
            command.current_dir(wd);
        }
        
        let child = command
            .spawn()
            .map_err(|e| BacktestError::ProcessError(format!("Failed to spawn process: {}", e)))?;
        
        let process = BacktestProcess {
            id,
            config: config.clone(),
            status: ProcessStatus::Running,
            start_time: Some(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs(),
            ),
            end_time: None,
            is_running: Arc::new(AtomicBool::new(true)),
            progress: Arc::new(AtomicU64::new(0)),
            child: Some(child),
        };
        
        self.processes.insert(id, process);
        
        Ok(id)
    }
    
    pub fn get_process(&self, id: &Uuid) -> Option<dashmap::mapref::one::Ref<'_, Uuid, BacktestProcess>> {
        self.processes.get(id)
    }
    
    pub async fn kill_process(&self, id: &Uuid) -> Result<()> {
        let mut process = self.processes
            .get_mut(id)
            .ok_or_else(|| BacktestError::ProcessError(format!("Process not found: {}", id)))?;
        
        if let Some(ref mut child) = process.child {
            child
                .kill()
                .await
                .map_err(|e| BacktestError::ProcessError(format!("Failed to kill process: {}", e)))?;
        }
        
        process.status = ProcessStatus::Killed;
        process.is_running.store(false, Ordering::Release);
        process.end_time = Some(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        );
        
        Ok(())
    }
    
    pub async fn wait_process(&self, id: &Uuid) -> Result<()> {
        let mut process = self.processes
            .get_mut(id)
            .ok_or_else(|| BacktestError::ProcessError(format!("Process not found: {}", id)))?;
        
        if let Some(ref mut child) = process.child {
            let status = child
                .wait()
                .await
                .map_err(|e| BacktestError::ProcessError(format!("Failed to wait for process: {}", e)))?;
            
            process.status = if status.success() {
                ProcessStatus::Completed
            } else {
                ProcessStatus::Error
            };
            
            process.is_running.store(false, Ordering::Release);
            process.end_time = Some(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs(),
            );
        }
        
        Ok(())
    }
    
    pub fn running_count(&self) -> usize {
        self.processes
            .iter()
            .filter(|p| p.is_running.load(Ordering::Relaxed))
            .count()
    }
    
    pub fn can_spawn(&self) -> bool {
        self.running_count() < self.max_concurrent
    }
    
    pub fn all_processes(&self) -> Vec<(Uuid, ProcessStatus)> {
        self.processes
            .iter()
            .map(|entry| (*entry.key(), entry.status.clone()))
            .collect()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProcessMessage {
    pub process_id: Uuid,
    pub message_type: ProcessMessageType,
    pub timestamp: u64,
    pub payload: Vec<u8>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ProcessMessageType {
    Start,
    Pause,
    Resume,
    Stop,
    Status,
    Progress,
    Result,
    Error,
    Log,
}
