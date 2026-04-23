use crate::error::{ArrowDataError, Result};
use arrow::ipc::reader::FileReader;
use arrow::ipc::writer::FileWriter;
use arrow::record_batch::RecordBatch;
use memmap2::Mmap;
use std::fs::File;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

pub struct MemoryMappedArrowFile {
    path: String,
    data: Vec<u8>,
}

impl MemoryMappedArrowFile {
    pub fn new(path: &Path) -> Result<Self> {
        let file = File::open(path)?;
        let mmap = unsafe { Mmap::map(&file)? };
        let data: Vec<u8> = mmap.as_ref().to_vec();
        
        Ok(Self {
            path: path.to_string_lossy().into_owned(),
            data,
        })
    }
    
    pub fn from_bytes(data: Vec<u8>) -> Result<Self> {
        Ok(Self {
            path: String::from("memory"),
            data,
        })
    }
    
    pub fn read_all_batches(&mut self) -> Result<Vec<RecordBatch>> {
        let cursor = Cursor::new(&self.data);
        let mut reader = FileReader::try_new(cursor, None)?;
        
        let batches: Result<Vec<RecordBatch>> = reader
            .map(|batch| batch.map_err(ArrowDataError::Arrow))
            .collect();
        
        batches
    }
    
    pub fn schema(&self) -> Result<Arc<arrow::datatypes::Schema>> {
        let cursor = Cursor::new(&self.data);
        let reader = FileReader::try_new(cursor, None)?;
        Ok(reader.schema())
    }
    
    pub fn len(&self) -> usize {
        self.data.len()
    }
    
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
    
    pub fn path(&self) -> &str {
        &self.path
    }
}

pub fn write_arrow_file(batches: &[RecordBatch], path: &Path) -> Result<()> {
    if batches.is_empty() {
        return Err(ArrowDataError::Other("No record batches to write".into()));
    }
    
    let schema = batches[0].schema();
    let file = File::create(path)?;
    let mut writer = FileWriter::try_new(file, &schema)?;
    
    for batch in batches {
        writer.write(batch)?;
    }
    
    writer.finish()?;
    
    Ok(())
}

pub fn create_mmap_from_batches(batches: &[RecordBatch]) -> Result<Vec<u8>> {
    let temp_dir = tempfile::tempdir()?;
    let temp_path = temp_dir.path().join("temp.arrow");
    
    write_arrow_file(batches, &temp_path)?;
    
    let file = File::open(&temp_path)?;
    let mmap = unsafe { Mmap::map(&file)? };
    let data: Vec<u8> = mmap.as_ref().to_vec();
    
    Ok(data)
}
