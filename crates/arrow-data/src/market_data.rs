use crate::error::{ArrowDataError, Result};
use crate::schema::create_market_data_schema;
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
    use arrow::array::{
        Float64Builder, StringBuilder, TimestampNanosecondBuilder, UInt64Builder,
    };
    
    let schema = create_market_data_schema();
    let len = klines.len();
    
    let mut timestamp_builder = TimestampNanosecondBuilder::with_capacity(len);
    let mut symbol_builder = StringBuilder::with_capacity(len, len * 10);
    let mut open_builder = Float64Builder::with_capacity(len);
    let mut high_builder = Float64Builder::with_capacity(len);
    let mut low_builder = Float64Builder::with_capacity(len);
    let mut close_builder = Float64Builder::with_capacity(len);
    let mut volume_builder = UInt64Builder::with_capacity(len);
    let mut turnover_builder = Float64Builder::with_capacity(len);
    let mut vwap_builder = Float64Builder::with_capacity(len);
    
    for kline in klines {
        timestamp_builder.append_value(kline.timestamp.timestamp_nanos_opt().unwrap_or(0));
        symbol_builder.append_value(&kline.symbol);
        open_builder.append_value(kline.open);
        high_builder.append_value(kline.high);
        low_builder.append_value(kline.low);
        close_builder.append_value(kline.close);
        volume_builder.append_value(kline.volume);
        turnover_builder.append_option(kline.turnover);
        vwap_builder.append_option(kline.vwap);
    }
    
    let timestamp_array = timestamp_builder.finish();
    let symbol_array = symbol_builder.finish();
    let open_array = open_builder.finish();
    let high_array = high_builder.finish();
    let low_array = low_builder.finish();
    let close_array = close_builder.finish();
    let volume_array = volume_builder.finish();
    let turnover_array = turnover_builder.finish();
    let vwap_array = vwap_builder.finish();
    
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
