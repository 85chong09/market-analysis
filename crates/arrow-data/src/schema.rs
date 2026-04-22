use arrow::datatypes::{DataType, Field, Schema, TimeUnit};
use std::sync::Arc;

pub fn create_market_data_schema() -> Arc<Schema> {
    let fields = vec![
        Field::new("timestamp", DataType::Timestamp(TimeUnit::Nanosecond, None), false),
        Field::new("symbol", DataType::Utf8, false),
        Field::new("open", DataType::Float64, false),
        Field::new("high", DataType::Float64, false),
        Field::new("low", DataType::Float64, false),
        Field::new("close", DataType::Float64, false),
        Field::new("volume", DataType::UInt64, false),
        Field::new("turnover", DataType::Float64, true),
        Field::new("vwap", DataType::Float64, true),
    ];
    
    Arc::new(Schema::new(fields))
}

pub fn create_tick_data_schema() -> Arc<Schema> {
    let fields = vec![
        Field::new("timestamp", DataType::Timestamp(TimeUnit::Nanosecond, None), false),
        Field::new("symbol", DataType::Utf8, false),
        Field::new("price", DataType::Float64, false),
        Field::new("volume", DataType::UInt64, false),
        Field::new("direction", DataType::Int8, false),
        Field::new("order_id", DataType::UInt64, true),
    ];
    
    Arc::new(Schema::new(fields))
}

pub fn create_order_book_schema() -> Arc<Schema> {
    let fields = vec![
        Field::new("timestamp", DataType::Timestamp(TimeUnit::Nanosecond, None), false),
        Field::new("symbol", DataType::Utf8, false),
        Field::new("bid_prices", DataType::List(Box::new(Field::new("item", DataType::Float64, false))), false),
        Field::new("bid_volumes", DataType::List(Box::new(Field::new("item", DataType::UInt64, false))), false),
        Field::new("ask_prices", DataType::List(Box::new(Field::new("item", DataType::Float64, false))), false),
        Field::new("ask_volumes", DataType::List(Box::new(Field::new("item", DataType::UInt64, false))), false),
    ];
    
    Arc::new(Schema::new(fields))
}

pub fn create_indicator_schema() -> Arc<Schema> {
    let fields = vec![
        Field::new("timestamp", DataType::Timestamp(TimeUnit::Nanosecond, None), false),
        Field::new("symbol", DataType::Utf8, false),
        Field::new("sma_5", DataType::Float64, true),
        Field::new("sma_10", DataType::Float64, true),
        Field::new("sma_20", DataType::Float64, true),
        Field::new("ema_5", DataType::Float64, true),
        Field::new("ema_10", DataType::Float64, true),
        Field::new("ema_20", DataType::Float64, true),
        Field::new("rsi_14", DataType::Float64, true),
        Field::new("macd", DataType::Float64, true),
        Field::new("macd_signal", DataType::Float64, true),
        Field::new("macd_histogram", DataType::Float64, true),
        Field::new("bb_upper", DataType::Float64, true),
        Field::new("bb_middle", DataType::Float64, true),
        Field::new("bb_lower", DataType::Float64, true),
        Field::new("atr_14", DataType::Float64, true),
        Field::new("obv", DataType::Float64, true),
    ];
    
    Arc::new(Schema::new(fields))
}
