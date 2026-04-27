use crate::error::{Result, SimdEngineError};
use crate::vector::SimdVector;
use arrow::array::{Array, Float64Array};
use rayon::prelude::*;

pub fn array_add(a: &Float64Array, b: &Float64Array) -> Result<Float64Array> {
    if a.len() != b.len() {
        return Err(SimdEngineError::InvalidLength {
            expected: a.len(),
            actual: b.len(),
        });
    }
    
    let vec_a = SimdVector::from_float64_array(a)?;
    let vec_b = SimdVector::from_float64_array(b)?;
    
    let result = vec_a.add(&vec_b)?;
    Ok(Float64Array::from(result.to_vec()))
}

pub fn array_sub(a: &Float64Array, b: &Float64Array) -> Result<Float64Array> {
    if a.len() != b.len() {
        return Err(SimdEngineError::InvalidLength {
            expected: a.len(),
            actual: b.len(),
        });
    }
    
    let vec_a = SimdVector::from_float64_array(a)?;
    let vec_b = SimdVector::from_float64_array(b)?;
    
    let result = vec_a.sub(&vec_b)?;
    Ok(Float64Array::from(result.to_vec()))
}

pub fn array_mul(a: &Float64Array, b: &Float64Array) -> Result<Float64Array> {
    if a.len() != b.len() {
        return Err(SimdEngineError::InvalidLength {
            expected: a.len(),
            actual: b.len(),
        });
    }
    
    let vec_a = SimdVector::from_float64_array(a)?;
    let vec_b = SimdVector::from_float64_array(b)?;
    
    let result = vec_a.mul(&vec_b)?;
    Ok(Float64Array::from(result.to_vec()))
}

pub fn array_div(a: &Float64Array, b: &Float64Array) -> Result<Float64Array> {
    if a.len() != b.len() {
        return Err(SimdEngineError::InvalidLength {
            expected: a.len(),
            actual: b.len(),
        });
    }
    
    let vec_a = SimdVector::from_float64_array(a)?;
    let vec_b = SimdVector::from_float64_array(b)?;
    
    let result = vec_a.div(&vec_b)?;
    Ok(Float64Array::from(result.to_vec()))
}

pub fn rolling_sum(data: &[f64], window: usize) -> Result<Vec<f64>> {
    if window == 0 {
        return Err(SimdEngineError::InvalidWindowSize { size: window });
    }
    if data.len() < window {
        return Err(SimdEngineError::NotEnoughData {
            required: window,
            available: data.len(),
        });
    }
    
    let mut result = vec![f64::NAN; data.len()];
    
    let mut current_sum: f64 = data[0..window].iter().sum();
    result[window - 1] = current_sum;
    
    for i in window..data.len() {
        current_sum = current_sum - data[i - window] + data[i];
        result[i] = current_sum;
    }
    
    Ok(result)
}

pub fn rolling_mean(data: &[f64], window: usize) -> Result<Vec<f64>> {
    let sums = rolling_sum(data, window)?;
    let result: Vec<f64> = sums
        .iter()
        .map(|&s| if s.is_finite() { s / window as f64 } else { s })
        .collect();
    Ok(result)
}

pub fn percentage_change(data: &[f64]) -> Vec<f64> {
    if data.len() < 2 {
        return vec![f64::NAN; data.len()];
    }
    
    let mut result = vec![f64::NAN; data.len()];
    
    for i in 1..data.len() {
        if data[i - 1] != 0.0 {
            result[i] = (data[i] - data[i - 1]) / data[i - 1];
        } else {
            result[i] = f64::INFINITY;
        }
    }
    
    result
}

pub fn log_returns(data: &[f64]) -> Vec<f64> {
    if data.len() < 2 {
        return vec![f64::NAN; data.len()];
    }
    
    let mut result = vec![f64::NAN; data.len()];
    
    for i in 1..data.len() {
        if data[i] > 0.0 && data[i - 1] > 0.0 {
            result[i] = (data[i] / data[i - 1]).ln();
        } else {
            result[i] = f64::NAN;
        }
    }
    
    result
}

pub fn shift(data: &[f64], periods: usize) -> Vec<f64> {
    if periods >= data.len() {
        return vec![f64::NAN; data.len()];
    }
    
    let mut result = vec![f64::NAN; data.len()];
    result[periods..].copy_from_slice(&data[..data.len() - periods]);
    result
}

pub fn rolling_std(data: &[f64], window: usize) -> Result<Vec<f64>> {
    if window == 0 {
        return Err(SimdEngineError::InvalidWindowSize { size: window });
    }
    if data.len() < window {
        return Err(SimdEngineError::NotEnoughData {
            required: window,
            available: data.len(),
        });
    }
    
    let mut result = vec![f64::NAN; data.len()];
    
    for i in window - 1..data.len() {
        let start = i + 1 - window;
        let end = i + 1;
        let slice = &data[start..end];
        
        let mean = slice.iter().sum::<f64>() / window as f64;
        let variance: f64 = slice.iter().map(|&x| (x - mean).powi(2)).sum::<f64>() / window as f64;
        
        result[i] = variance.sqrt();
    }
    
    Ok(result)
}

pub fn rolling_min(data: &[f64], window: usize) -> Result<Vec<f64>> {
    if window == 0 {
        return Err(SimdEngineError::InvalidWindowSize { size: window });
    }
    if data.len() < window {
        return Err(SimdEngineError::NotEnoughData {
            required: window,
            available: data.len(),
        });
    }
    
    let mut result = vec![f64::NAN; data.len()];
    
    for i in window - 1..data.len() {
        let start = i + 1 - window;
        let end = i + 1;
        result[i] = data[start..end]
            .iter()
            .cloned()
            .fold(f64::INFINITY, f64::min);
    }
    
    Ok(result)
}

pub fn rolling_max(data: &[f64], window: usize) -> Result<Vec<f64>> {
    if window == 0 {
        return Err(SimdEngineError::InvalidWindowSize { size: window });
    }
    if data.len() < window {
        return Err(SimdEngineError::NotEnoughData {
            required: window,
            available: data.len(),
        });
    }
    
    let mut result = vec![f64::NAN; data.len()];
    
    for i in window - 1..data.len() {
        let start = i + 1 - window;
        let end = i + 1;
        result[i] = data[start..end]
            .iter()
            .cloned()
            .fold(f64::NEG_INFINITY, f64::max);
    }
    
    Ok(result)
}
