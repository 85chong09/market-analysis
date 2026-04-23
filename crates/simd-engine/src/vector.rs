use crate::error::{Result, SimdEngineError};
use arrow::array::{Array, Float64Array};
use rayon::prelude::*;

const SIMD_WIDTH: usize = 8;

pub struct SimdVector {
    data: Vec<f64>,
}

impl SimdVector {
    pub fn new(data: Vec<f64>) -> Self {
        Self { data }
    }
    
    pub fn from_float64_array(array: &Float64Array) -> Result<Self> {
        let data: Vec<f64> = array
            .iter()
            .map(|v| v.unwrap_or(f64::NAN))
            .collect();
        Ok(Self::new(data))
    }
    
    pub fn len(&self) -> usize {
        self.data.len()
    }
    
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
    
    pub fn as_slice(&self) -> &[f64] {
        &self.data
    }
    
    pub fn to_vec(&self) -> Vec<f64> {
        self.data.clone()
    }
    
    pub fn add(&self, other: &SimdVector) -> Result<SimdVector> {
        if self.len() != other.len() {
            return Err(SimdEngineError::InvalidLength {
                expected: self.len(),
                actual: other.len(),
            });
        }
        
        let result: Vec<f64> = self.data
            .par_iter()
            .zip(other.data.par_iter())
            .map(|(a, b)| a + b)
            .collect();
        
        Ok(SimdVector::new(result))
    }
    
    pub fn sub(&self, other: &SimdVector) -> Result<SimdVector> {
        if self.len() != other.len() {
            return Err(SimdEngineError::InvalidLength {
                expected: self.len(),
                actual: other.len(),
            });
        }
        
        let result: Vec<f64> = self.data
            .par_iter()
            .zip(other.data.par_iter())
            .map(|(a, b)| a - b)
            .collect();
        
        Ok(SimdVector::new(result))
    }
    
    pub fn mul(&self, other: &SimdVector) -> Result<SimdVector> {
        if self.len() != other.len() {
            return Err(SimdEngineError::InvalidLength {
                expected: self.len(),
                actual: other.len(),
            });
        }
        
        let result: Vec<f64> = self.data
            .par_iter()
            .zip(other.data.par_iter())
            .map(|(a, b)| a * b)
            .collect();
        
        Ok(SimdVector::new(result))
    }
    
    pub fn div(&self, other: &SimdVector) -> Result<SimdVector> {
        if self.len() != other.len() {
            return Err(SimdEngineError::InvalidLength {
                expected: self.len(),
                actual: other.len(),
            });
        }
        
        let result: Vec<f64> = self.data
            .par_iter()
            .zip(other.data.par_iter())
            .map(|(a, b)| {
                if *b == 0.0 {
                    f64::NAN
                } else {
                    a / b
                }
            })
            .collect();
        
        Ok(SimdVector::new(result))
    }
    
    pub fn add_scalar(&self, scalar: f64) -> SimdVector {
        let result: Vec<f64> = self.data
            .par_iter()
            .map(|&val| val + scalar)
            .collect();
        
        SimdVector::new(result)
    }
    
    pub fn mul_scalar(&self, scalar: f64) -> SimdVector {
        let result: Vec<f64> = self.data
            .par_iter()
            .map(|&val| val * scalar)
            .collect();
        
        SimdVector::new(result)
    }
}

pub fn simd_sum(data: &[f64]) -> f64 {
    data.par_iter().sum()
}

pub fn simd_mean(data: &[f64]) -> f64 {
    if data.is_empty() {
        return f64::NAN;
    }
    simd_sum(data) / data.len() as f64
}
