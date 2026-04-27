use thiserror::Error;

#[derive(Error, Debug)]
pub enum GpuError {
    #[error("GPU request device error: {0}")]
    RequestDeviceError(#[from] wgpu::RequestDeviceError),
    
    #[error("GPU surface error: {0}")]
    SurfaceError(#[from] wgpu::SurfaceError),
    
    #[error("GPU buffer creation error")]
    BufferCreationError,
    
    #[error("GPU buffer mapping error")]
    BufferMappingError,
    
    #[error("GPU shader compilation error: {0}")]
    ShaderCompilationError(String),
    
    #[error("GPU pipeline creation error")]
    PipelineCreationError,
    
    #[error("GPU command encoding error")]
    CommandEncodingError,
    
    #[error("GPU execution error: {0}")]
    ExecutionError(String),
    
    #[error("GPU out of memory")]
    OutOfMemory,
    
    #[error("GPU not available")]
    NotAvailable,
    
    #[error("Invalid GPU buffer size: requested {requested}, maximum {max}")]
    InvalidBufferSize { requested: usize, max: usize },
    
    #[error("Arrow error: {0}")]
    Arrow(#[from] arrow::error::ArrowError),
    
    #[error("Other error: {0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, GpuError>;
