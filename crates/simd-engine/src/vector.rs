use crate::error::{Result, SimdEngineError};
use arrow::array::{Array, Float64Array};
use packed_simd::f64x8;
use rayon::prelude::*;

const SIMD_WIDTH: usize = 8;

pub struct SimdVector {
    data: Vec<f64>,
    simd_chunks: Vec<f64x8>,
    remainder: Vec<f64>,
}

impl SimdVector {
    pub fn new(data: Vec<f64>) -> Self {
        let len = data.len();
        let simd_len = (len / SIMD_WIDTH) * SIMD_WIDTH;
        
        let simd_chunks: Vec<f64x8> = (0..simd_len)
            .step_by(SIMD_WIDTH)
            .map(|i| {
                f64x8::from_slice_unaligned(&data[i..i + SIMD_WIDTH])
            })
            .collect();
        
        let remainder = data[simd_len..].to_vec();
        
        Self {
            data,
            simd_chunks,
            remainder,
        }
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
        
        let mut result = Vec::with_capacity(self.len());
        
        for (a, b) in self.simd_chunks.iter().zip(other.simd_chunks.iter()) {
            let sum = *a + *b;
            result.extend_from_slice(&sum.to_array());
        }
        
        for (a, b) in self.remainder.iter().zip(other.remainder.iter()) {
            result.push(a + b);
        }
        
        Ok(SimdVector::new(result))
    }
    
    pub fn sub(&self, other: &SimdVector) -> Result<SimdVector> {
        if self.len() != other.len() {
            return Err(SimdEngineError::InvalidLength {
                expected: self.len(),
                actual: other.len(),
            });
        }
        
        let mut result = Vec::with_capacity(self.len());
        
        for (a, b) in self.simd_chunks.iter().zip(other.simd_chunks.iter()) {
            let diff = *a - *b;
            result.extend_from_slice(&diff.to_array());
        }
        
        for (a, b) in self.remainder.iter().zip(other.remainder.iter()) {
            result.push(a - b);
        }
        
        Ok(SimdVector::new(result))
    }
    
    pub fn mul(&self, other: &SimdVector) -> Result<SimdVector> {
        if self.len() != other.len() {
            return Err(SimdEngineError::InvalidLength {
                expected: self.len(),
                actual: other.len(),
            });
        }
        
        let mut result = Vec::with_capacity(self.len());
        
        for (a, b) in self.simd_chunks.iter().zip(other.simd_chunks.iter()) {
            let product = *a * *b;
            result.extend_from_slice(&product.to_array());
        }
        
        for (a, b) in self.remainder.iter().zip(other.remainder.iter()) {
            result.push(a * b);
        }
        
        Ok(SimdVector::new(result))
    }
    
    pub fn div(&self, other: &SimdVector) -> Result<SimdVector> {
        if self.len() != other.len() {
            return Err(SimdEngineError::InvalidLength {
                expected: self.len(),
                actual: other.len(),
            });
        }
        
        let mut result = Vec::with_capacity(self.len());
        
        for (a, b) in self.simd_chunks.iter().zip(other.simd_chunks.iter()) {
            let quotient = *a / *b;
            result.extend_from_slice(&quotient.to_array());
        }
        
        for (a, b) in self.remainder.iter().zip(other.remainder.iter()) {
            if *b == 0.0 {
                result.push(f64::NAN);
            } else {
                result.push(a / b);
            }
        }
        
        Ok(SimdVector::new(result))
    }
    
    pub fn add_scalar(&self, scalar: f64) -> SimdVector {
        let simd_scalar = f64x8::splat(scalar);
        
        let mut result = Vec::with_capacity(self.len());
        
        for chunk in &self.simd_chunks {
            let sum = *chunk + simd_scalar;
            result.extend_from_slice(&sum.to_array());
        }
        
        for &val in &self.remainder {
            result.push(val + scalar);
        }
        
        SimdVector::new(result)
    }
    
    pub fn mul_scalar(&self, scalar: f64) -> SimdVector {
        let simd_scalar = f64x8::splat(scalar);
        
        let mut result = Vec::with_capacity(self.len());
        
        for chunk in &self.simd_chunks {
            let product = *chunk * simd_scalar;
            result.extend_from_slice(&product.to_array());
        }
        
        for &val in &self.remainder {
            result.push(val * scalar);
        }
        
        SimdVector::new(result)
    }
}

pub fn simd_sum(data: &[f64]) -> f64 {
    let simd_len = (data.len() / SIMD_WIDTH) * SIMD_WIDTH;
    let mut sum = f64x8::splat(0.0);
    
    for i in (0..simd_len).step_by(SIMD_WIDTH) {
        let chunk = f64x8::from_slice_unaligned(&data[i..i + SIMD_WIDTH]);
        sum += chunk;
    }
    
    let mut result = sum.sum();
    for &val in &data[simd_len..] {
        result += val;
    }
    
    result
}

pub fn simd_mean(data: &[f64]) -> f64 {
    if data.is_empty() {
        return f64::NAN;
    }
    simd_sum(data) / data.len() as f64
}
