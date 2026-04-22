use crate::error::{ArrowDataError, Result};
use crate::schema::create_market_data_schema;
use arrow::array::{Float64Array, StringArray, TimestampNanosecondArray, UInt64Array};
use arrow::record_batch::RecordBatch;
use chrono::{DateTime, NaiveDateTime, Utc};
use rand::Rng;
use std::sync::Arc;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct KLine {
    pub timestamp: DateTime<Utc>,
    pub symbol: String,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: u64,
    pub turnover: Option<f64>,
    pub vwap: Option<f64>,
}

impl KLine {
    pub fn new(
        timestamp: DateTime<Utc>,
        symbol: String,
        open: f64,
        high: f64,
        low: f64,
        close: f64,
        volume: u64,
    ) -> Self {
        Self {
            timestamp,
            symbol,
            open,
            high,
            low,
            close,
            volume,
            turnover: None,
            vwap: None,
        }
    }
    
    pub fn with_turnover(mut self, turnover: f64) -> Self {
        self.turnover = Some(turnover);
        self
    }
    
    pub fn with_vwap(mut self, vwap: f64) -> Self {
        self.vwap = Some(vwap);
        self
    }
}

pub fn klines_to_record_batch(klines: &[KLine]) -> Result<RecordBatch> {
    let schema = create_market_data_schema();
    
    let timestamps: Vec<i64> = klines.iter()
        .map(|k| k.timestamp.timestamp_nanos_opt().unwrap_or(0))
        .collect();
    
    let symbols: Vec<&str> = klines.iter()
        .map(|k| k.symbol.as_str())
        .collect();
    
    let opens: Vec<f64> = klines.iter()
        .map(|k| k.open)
        .collect();
    
    let highs: Vec<f64> = klines.iter()
        .map(|k| k.high)
        .collect();
    
    let lows: Vec<f64> = klines.iter()
        .map(|k| k.low)
        .collect();
    
    let closes: Vec<f64> = klines.iter()
        .map(|k| k.close)
        .collect();
    
    let volumes: Vec<u64> = klines.iter()
        .map(|k| k.volume)
        .collect();
    
    let turnovers: Vec<Option<f64>> = klines.iter()
        .map(|k| k.turnover)
        .collect();
    
    let vwaps: Vec<Option<f64>> = klines.iter()
        .map(|k| k.vwap)
        .collect();
    
    let timestamp_array = TimestampNanosecondArray::from(timestamps);
    let symbol_array = StringArray::from(symbols);
    let open_array = Float64Array::from(opens);
    let high_array = Float64Array::from(highs);
    let low_array = Float64Array::from(lows);
    let close_array = Float64Array::from(closes);
    let volume_array = UInt64Array::from(volumes);
    let turnover_array = Float64Array::from(turnovers);
    let vwap_array = Float64Array::from(vwaps);
    
    let batch = RecordBatch::try_new(
        schema,
        vec![
            Arc::new(timestamp_array),
            Arc::new(symbol_array),
            Arc::new(open_array),
            Arc::new(high_array),
            Arc::new(low_array),
            Arc::new(close_array),
            Arc::new(volume_array),
            Arc::new(turnover_array),
            Arc::new(vwap_array),
        ],
    )?;
    
    Ok(batch)
}

pub fn generate_simulated_data(
    symbol: &str,
    start_date: DateTime<Utc>,
    end_date: DateTime<Utc>,
    interval_seconds: i64,
) -> Vec<KLine> {
    let mut rng = rand::thread_rng();
    let mut klines = Vec::new();
    
    let mut current_time = start_date;
    let mut price = 100.0;
    
    while current_time < end_date {
        let change: f64 = rng.gen_range(-0.02..0.02);
        let open = price;
        let close = open * (1.0 + change);
        let high = open.max(close) * (1.0 + rng.gen_range(0.0..0.01));
        let low = open.min(close) * (1.0 - rng.gen_range(0.0..0.01));
        let volume = rng.gen_range(1000..100000);
        
        let turnover = volume as f64 * ((high + low) / 2.0);
        let vwap = turnover / volume as f64;
        
        let kline = KLine::new(
            current_time,
            symbol.to_string(),
            open,
            high,
            low,
            close,
            volume,
        )
        .with_turnover(turnover)
        .with_vwap(vwap);
        
        klines.push(kline);
        
        price = close;
        current_time = current_time + chrono::Duration::seconds(interval_seconds);
    }
    
    klines
}
