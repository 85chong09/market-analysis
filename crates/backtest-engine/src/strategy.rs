use crate::error::{BacktestError, Result};
use crate::event::{Event, EventPayload, SignalEvent, SignalType};
use crate::types::*;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[async_trait]
pub trait Strategy: Send + Sync + 'static {
    fn name(&self) -> &str;
    
    fn id(&self) -> Uuid;
    
    async fn initialize(&mut self, context: &mut StrategyContext) -> Result<()>;
    
    async fn on_bar(&mut self, context: &mut StrategyContext, bar: &BarData) -> Result<()>;
    
    async fn on_tick(&mut self, context: &mut StrategyContext, tick: &TickData) -> Result<()>;
    
    async fn on_order_fill(&mut self, context: &mut StrategyContext, fill: &OrderFill) -> Result<()>;
    
    async fn on_order_reject(&mut self, context: &mut StrategyContext, reject: &OrderReject) -> Result<()>;
    
    async fn finalize(&mut self, context: &mut StrategyContext) -> Result<()>;
}

#[derive(Clone, Debug)]
pub struct StrategyContext {
    pub current_time: u64,
    pub symbols: Vec<String>,
    pub portfolio_value: f64,
    pub cash: f64,
    pub events: Vec<Event>,
    pub parameters: std::collections::HashMap<String, serde_json::Value>,
}

impl StrategyContext {
    pub fn new(symbols: Vec<String>, initial_capital: f64) -> Self {
        Self {
            current_time: 0,
            symbols,
            portfolio_value: initial_capital,
            cash: initial_capital,
            events: Vec::new(),
            parameters: std::collections::HashMap::new(),
        }
    }
    
    pub fn emit_event(&mut self, event: Event) {
        self.events.push(event);
    }
    
    pub fn set_parameter<T: Serialize>(&mut self, key: &str, value: T) {
        if let Ok(json) = serde_json::to_value(value) {
            self.parameters.insert(key.to_string(), json);
        }
    }
    
    pub fn get_parameter<T: for<'de> Deserialize<'de>>(&self, key: &str) -> Option<T> {
        self.parameters
            .get(key)
            .and_then(|v| serde_json::from_value(v.clone()).ok())
    }
}

#[derive(Clone, Debug)]
pub struct BarData {
    pub symbol: String,
    pub timestamp: u64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: u64,
    pub turnover: Option<f64>,
    pub vwap: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct TickData {
    pub symbol: String,
    pub timestamp: u64,
    pub price: f64,
    pub volume: u64,
    pub direction: i8,
    pub bid_price: Option<f64>,
    pub ask_price: Option<f64>,
    pub bid_volume: Option<u64>,
    pub ask_volume: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct OrderFill {
    pub order_id: Uuid,
    pub symbol: String,
    pub side: OrderSide,
    pub fill_quantity: f64,
    pub fill_price: f64,
    pub commission: f64,
    pub slippage: f64,
    pub realized_pnl: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct OrderReject {
    pub order_id: Uuid,
    pub reason: String,
}

pub struct SimpleMovingAverageCrossStrategy {
    pub id: Uuid,
    pub name: String,
    pub fast_window: usize,
    pub slow_window: usize,
    pub position_size: f64,
    pub prices: std::collections::HashMap<String, Vec<f64>>,
}

impl SimpleMovingAverageCrossStrategy {
    pub fn new(fast_window: usize, slow_window: usize, position_size: f64) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: "SMA Cross Strategy".to_string(),
            fast_window,
            slow_window,
            position_size,
            prices: std::collections::HashMap::new(),
        }
    }
}

#[async_trait]
impl Strategy for SimpleMovingAverageCrossStrategy {
    fn name(&self) -> &str {
        &self.name
    }
    
    fn id(&self) -> Uuid {
        self.id
    }
    
    async fn initialize(&mut self, context: &mut StrategyContext) -> Result<()> {
        for symbol in &context.symbols {
            self.prices.insert(symbol.clone(), Vec::new());
        }
        Ok(())
    }
    
    async fn on_bar(&mut self, context: &mut StrategyContext, bar: &BarData) -> Result<()> {
        let prices = self.prices
            .get_mut(&bar.symbol)
            .ok_or_else(|| BacktestError::InvalidParameter(format!("Unknown symbol: {}", bar.symbol)))?;
        
        prices.push(bar.close);
        
        if prices.len() >= self.slow_window {
            let fast_sma = calculate_sma(&prices[prices.len() - self.fast_window..]);
            let slow_sma = calculate_sma(&prices[prices.len() - self.slow_window..]);
            
            let prev_fast_sma = if prices.len() > self.slow_window {
                calculate_sma(&prices[prices.len() - self.fast_window - 1..prices.len() - 1])
            } else {
                fast_sma
            };
            
            let prev_slow_sma = if prices.len() > self.slow_window {
                calculate_sma(&prices[prices.len() - self.slow_window - 1..prices.len() - 1])
            } else {
                slow_sma
            };
            
            if prev_fast_sma <= prev_slow_sma && fast_sma > slow_sma {
                let signal = Event::new(
                    EventType::Signal,
                    bar.timestamp,
                    EventPayload::Signal(SignalEvent {
                        signal_id: Uuid::new_v4(),
                        symbol: bar.symbol.clone(),
                        signal_type: SignalType::Buy,
                        confidence: 0.8,
                        metadata: std::collections::HashMap::new(),
                    }),
                );
                context.emit_event(signal);
            } else if prev_fast_sma >= prev_slow_sma && fast_sma < slow_sma {
                let signal = Event::new(
                    EventType::Signal,
                    bar.timestamp,
                    EventPayload::Signal(SignalEvent {
                        signal_id: Uuid::new_v4(),
                        symbol: bar.symbol.clone(),
                        signal_type: SignalType::Sell,
                        confidence: 0.8,
                        metadata: std::collections::HashMap::new(),
                    }),
                );
                context.emit_event(signal);
            }
        }
        
        Ok(())
    }
    
    async fn on_tick(&mut self, _context: &mut StrategyContext, _tick: &TickData) -> Result<()> {
        Ok(())
    }
    
    async fn on_order_fill(&mut self, _context: &mut StrategyContext, _fill: &OrderFill) -> Result<()> {
        Ok(())
    }
    
    async fn on_order_reject(&mut self, _context: &mut StrategyContext, _reject: &OrderReject) -> Result<()> {
        Ok(())
    }
    
    async fn finalize(&mut self, _context: &mut StrategyContext) -> Result<()> {
        Ok(())
    }
}

fn calculate_sma(data: &[f64]) -> f64 {
    if data.is_empty() {
        return f64::NAN;
    }
    data.iter().sum::<f64>() / data.len() as f64
}
