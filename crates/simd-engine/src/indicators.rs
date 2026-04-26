use crate::error::{Result, SimdEngineError};
use crate::vector::{simd_mean, simd_sum, SimdVector};
use rayon::prelude::*;

pub trait TechnicalIndicator {
    fn calculate(&self, data: &[f64]) -> Result<Vec<f64>>;
}

pub struct SimpleMovingAverage {
    pub window: usize,
}

impl SimpleMovingAverage {
    pub fn new(window: usize) -> Result<Self> {
        if window == 0 {
            return Err(SimdEngineError::InvalidWindowSize { size: window });
        }
        Ok(Self { window })
    }
}

impl TechnicalIndicator for SimpleMovingAverage {
    fn calculate(&self, data: &[f64]) -> Result<Vec<f64>> {
        if data.len() < self.window {
            return Err(SimdEngineError::NotEnoughData {
                required: self.window,
                available: data.len(),
            });
        }
        
        let mut result = vec![f64::NAN; data.len()];
        
        result[self.window - 1..]
            .par_iter_mut()
            .enumerate()
            .for_each(|(i, val)| {
                let start = i;
                let end = start + self.window;
                *val = simd_mean(&data[start..end]);
            });
        
        Ok(result)
    }
}

pub struct ExponentialMovingAverage {
    pub window: usize,
    pub alpha: Option<f64>,
}

impl ExponentialMovingAverage {
    pub fn new(window: usize) -> Result<Self> {
        if window == 0 {
            return Err(SimdEngineError::InvalidWindowSize { size: window });
        }
        Ok(Self {
            window,
            alpha: None,
        })
    }
    
    pub fn with_alpha(window: usize, alpha: f64) -> Result<Self> {
        if window == 0 {
            return Err(SimdEngineError::InvalidWindowSize { size: window });
        }
        if alpha <= 0.0 || alpha > 1.0 {
            return Err(SimdEngineError::InvalidParameter(format!(
                "Alpha must be in (0, 1], got {}",
                alpha
            )));
        }
        Ok(Self {
            window,
            alpha: Some(alpha),
        })
    }
}

impl TechnicalIndicator for ExponentialMovingAverage {
    fn calculate(&self, data: &[f64]) -> Result<Vec<f64>> {
        if data.len() < self.window {
            return Err(SimdEngineError::NotEnoughData {
                required: self.window,
                available: data.len(),
            });
        }
        
        let alpha = self.alpha.unwrap_or(2.0 / (self.window as f64 + 1.0));
        let mut result = vec![f64::NAN; data.len()];
        
        result[self.window - 1] = simd_mean(&data[0..self.window]);
        
        for i in self.window..data.len() {
            result[i] = alpha * data[i] + (1.0 - alpha) * result[i - 1];
        }
        
        Ok(result)
    }
}

pub struct RelativeStrengthIndex {
    pub window: usize,
}

impl RelativeStrengthIndex {
    pub fn new(window: usize) -> Result<Self> {
        if window == 0 {
            return Err(SimdEngineError::InvalidWindowSize { size: window });
        }
        Ok(Self { window })
    }
}

impl TechnicalIndicator for RelativeStrengthIndex {
    fn calculate(&self, data: &[f64]) -> Result<Vec<f64>> {
        if data.len() < self.window + 1 {
            return Err(SimdEngineError::NotEnoughData {
                required: self.window + 1,
                available: data.len(),
            });
        }
        
        let mut result = vec![f64::NAN; data.len()];
        let mut gains = vec![0.0; data.len() - 1];
        let mut losses = vec![0.0; data.len() - 1];
        
        for i in 1..data.len() {
            let diff = data[i] - data[i - 1];
            if diff > 0.0 {
                gains[i - 1] = diff;
            } else {
                losses[i - 1] = -diff;
            }
        }
        
        let mut avg_gain = simd_mean(&gains[0..self.window]);
        let mut avg_loss = simd_mean(&losses[0..self.window]);
        
        if avg_loss == 0.0 {
            result[self.window] = 100.0;
        } else {
            let rs = avg_gain / avg_loss;
            result[self.window] = 100.0 - (100.0 / (1.0 + rs));
        }
        
        let alpha = 1.0 / self.window as f64;
        for i in self.window..gains.len() {
            avg_gain = (1.0 - alpha) * avg_gain + alpha * gains[i];
            avg_loss = (1.0 - alpha) * avg_loss + alpha * losses[i];
            
            if avg_loss == 0.0 {
                result[i + 1] = 100.0;
            } else {
                let rs = avg_gain / avg_loss;
                result[i + 1] = 100.0 - (100.0 / (1.0 + rs));
            }
        }
        
        Ok(result)
    }
}

pub struct BollingerBands {
    pub window: usize,
    pub num_std: f64,
}

impl BollingerBands {
    pub fn new(window: usize, num_std: f64) -> Result<Self> {
        if window == 0 {
            return Err(SimdEngineError::InvalidWindowSize { size: window });
        }
        if num_std <= 0.0 {
            return Err(SimdEngineError::InvalidParameter(format!(
                "Number of standard deviations must be positive, got {}",
                num_std
            )));
        }
        Ok(Self { window, num_std })
    }
}

pub struct BollingerBandsResult {
    pub upper: Vec<f64>,
    pub middle: Vec<f64>,
    pub lower: Vec<f64>,
}

impl BollingerBands {
    pub fn calculate_full(&self, data: &[f64]) -> Result<BollingerBandsResult> {
        if data.len() < self.window {
            return Err(SimdEngineError::NotEnoughData {
                required: self.window,
                available: data.len(),
            });
        }
        
        let sma = SimpleMovingAverage::new(self.window)?.calculate(data)?;
        let mut upper = vec![f64::NAN; data.len()];
        let mut lower = vec![f64::NAN; data.len()];
        
        for i in self.window - 1..data.len() {
            let start = i + 1 - self.window;
            let end = i + 1;
            
            let mean = sma[i];
            let mut sum_sq = 0.0;
            for &val in &data[start..end] {
                let diff = val - mean;
                sum_sq += diff * diff;
            }
            
            let std = (sum_sq / self.window as f64).sqrt();
            upper[i] = mean + self.num_std * std;
            lower[i] = mean - self.num_std * std;
        }
        
        Ok(BollingerBandsResult {
            upper,
            middle: sma,
            lower,
        })
    }
}

impl TechnicalIndicator for BollingerBands {
    fn calculate(&self, data: &[f64]) -> Result<Vec<f64>> {
        let result = self.calculate_full(data)?;
        Ok(result.middle)
    }
}

pub struct MACD {
    pub fast_period: usize,
    pub slow_period: usize,
    pub signal_period: usize,
}

impl MACD {
    pub fn new(fast_period: usize, slow_period: usize, signal_period: usize) -> Result<Self> {
        if fast_period == 0 || slow_period == 0 || signal_period == 0 {
            return Err(SimdEngineError::InvalidParameter(
                "All periods must be positive".to_string(),
            ));
        }
        if fast_period >= slow_period {
            return Err(SimdEngineError::InvalidParameter(
                "Fast period must be less than slow period".to_string(),
            ));
        }
        Ok(Self {
            fast_period,
            slow_period,
            signal_period,
        })
    }
}

pub struct MACDResult {
    pub macd: Vec<f64>,
    pub signal: Vec<f64>,
    pub histogram: Vec<f64>,
}

impl MACD {
    pub fn calculate_full(&self, data: &[f64]) -> Result<MACDResult> {
        let ema_fast = ExponentialMovingAverage::new(self.fast_period)?.calculate(data)?;
        let ema_slow = ExponentialMovingAverage::new(self.slow_period)?.calculate(data)?;
        
        let mut macd = vec![f64::NAN; data.len()];
        for i in 0..data.len() {
            if ema_fast[i].is_finite() && ema_slow[i].is_finite() {
                macd[i] = ema_fast[i] - ema_slow[i];
            }
        }
        
        let signal_start = self.slow_period - 1 + self.signal_period - 1;
        let mut signal = vec![f64::NAN; data.len()];
        
        if signal_start < data.len() {
            let valid_macd: Vec<f64> = macd[self.slow_period - 1..]
                .iter()
                .filter(|&&x| x.is_finite())
                .cloned()
                .collect();
            
            if valid_macd.len() >= self.signal_period {
                let ema_signal = ExponentialMovingAverage::new(self.signal_period)?
                    .calculate(&valid_macd)?;
                
                for (i, &val) in ema_signal.iter().enumerate() {
                    if val.is_finite() {
                        let idx = self.slow_period - 1 + i + self.signal_period - 1;
                        if idx < data.len() {
                            signal[idx] = val;
                        }
                    }
                }
            }
        }
        
        let mut histogram = vec![f64::NAN; data.len()];
        for i in 0..data.len() {
            if macd[i].is_finite() && signal[i].is_finite() {
                histogram[i] = macd[i] - signal[i];
            }
        }
        
        Ok(MACDResult {
            macd,
            signal,
            histogram,
        })
    }
}

impl TechnicalIndicator for MACD {
    fn calculate(&self, data: &[f64]) -> Result<Vec<f64>> {
        let result = self.calculate_full(data)?;
        Ok(result.macd)
    }
}
