use crate::error::{BacktestError, Result};
use crate::event::*;
use crate::order::*;
use crate::portfolio::*;
use crate::strategy::*;
use crate::types::*;
use crate::execution::*;
use arrow::array::Float64Array;
use arrow::record_batch::RecordBatch;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MemoryConfig {
    pub max_events: usize,
    pub max_equity_points: usize,
    pub event_sampling_rate: usize,
    pub equity_sampling_rate: usize,
    pub store_market_data_events: bool,
    pub store_order_events: bool,
    pub store_trade_events: bool,
}

impl Default for MemoryConfig {
    fn default() -> Self {
        Self {
            max_events: 100_000,
            max_equity_points: 10_000,
            event_sampling_rate: 1,
            equity_sampling_rate: 1,
            store_market_data_events: false,
            store_order_events: true,
            store_trade_events: true,
        }
    }
}

impl MemoryConfig {
    pub fn conservative() -> Self {
        Self {
            max_events: 10_000,
            max_equity_points: 1_000,
            event_sampling_rate: 10,
            equity_sampling_rate: 10,
            store_market_data_events: false,
            store_order_events: true,
            store_trade_events: true,
        }
    }
    
    pub fn aggressive() -> Self {
        Self {
            max_events: 1_000_000,
            max_equity_points: 100_000,
            event_sampling_rate: 1,
            equity_sampling_rate: 1,
            store_market_data_events: true,
            store_order_events: true,
            store_trade_events: true,
        }
    }
    
    pub fn minimal() -> Self {
        Self {
            max_events: 100,
            max_equity_points: 100,
            event_sampling_rate: 100,
            equity_sampling_rate: 100,
            store_market_data_events: false,
            store_order_events: false,
            store_trade_events: false,
        }
    }
}

struct CircularBuffer<T> {
    data: VecDeque<T>,
    capacity: usize,
}

impl<T> CircularBuffer<T> {
    fn new(capacity: usize) -> Self {
        Self {
            data: VecDeque::with_capacity(capacity),
            capacity,
        }
    }
    
    fn push(&mut self, item: T) {
        if self.data.len() >= self.capacity {
            self.data.pop_front();
        }
        self.data.push_back(item);
    }
    
    fn into_vec(self) -> Vec<T> {
        self.data.into_iter().collect()
    }
    
    fn len(&self) -> usize {
        self.data.len()
    }
    
    fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
    
    fn front(&self) -> Option<&T> {
        self.data.front()
    }
    
    fn back(&self) -> Option<&T> {
        self.data.back()
    }
    
    fn iter(&self) -> impl Iterator<Item = &T> {
        self.data.iter()
    }
}

pub struct BacktestEngine {
    pub id: Uuid,
    pub config: BacktestConfig,
    pub state: BacktestState,
    pub portfolio: Portfolio,
    pub order_manager: OrderManager,
    pub execution_engine: ExecutionEngine,
    events: CircularBuffer<Event>,
    equity_curve: CircularBuffer<EquityPoint>,
    trades: CircularBuffer<TradeRecord>,
    event_counter: usize,
    equity_counter: usize,
    memory_config: MemoryConfig,
    pub current_time: u64,
    pub start_time: u64,
    pub end_time: u64,
    pub is_running: AtomicBool,
    pub is_paused: AtomicBool,
    pub event_count: AtomicU64,
    peak_equity: f64,
    current_drawdown: f64,
    total_return: f64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BacktestState {
    Initialized,
    Running,
    Paused,
    Completed,
    Error,
    Stopped,
}

impl BacktestEngine {
    pub fn new(config: BacktestConfig) -> Self {
        Self::with_memory_config(config, MemoryConfig::default())
    }
    
    pub fn with_memory_config(config: BacktestConfig, memory_config: MemoryConfig) -> Self {
        let start_time = config.start_time.timestamp_nanos_opt().unwrap_or(0) as u64;
        let end_time = config.end_time.timestamp_nanos_opt().unwrap_or(0) as u64;
        
        let portfolio = Portfolio::new(
            config.initial_capital,
            config.commission_rate,
            config.slippage_rate,
            config.enable_short_selling,
            config.max_leverage,
        );
        
        let order_manager = OrderManager::new();
        let execution_engine = ExecutionEngine::new(
            config.commission_rate,
            config.slippage_rate,
        );
        
        Self {
            id: Uuid::new_v4(),
            config,
            state: BacktestState::Initialized,
            portfolio,
            order_manager,
            execution_engine,
            events: CircularBuffer::new(memory_config.max_events),
            equity_curve: CircularBuffer::new(memory_config.max_equity_points),
            trades: CircularBuffer::new(100_000),
            event_counter: 0,
            equity_counter: 0,
            memory_config,
            current_time: start_time,
            start_time,
            end_time,
            is_running: AtomicBool::new(false),
            is_paused: AtomicBool::new(false),
            event_count: AtomicU64::new(0),
            peak_equity: 0.0,
            current_drawdown: 0.0,
            total_return: 0.0,
        }
    }
    
    pub fn memory_config(&self) -> &MemoryConfig {
        &self.memory_config
    }
    
    pub fn events(&self) -> Vec<Event> {
        self.events.iter().cloned().collect()
    }
    
    pub fn equity_curve(&self) -> Vec<EquityPoint> {
        self.equity_curve.iter().cloned().collect()
    }
    
    pub fn trades(&self) -> Vec<TradeRecord> {
        self.trades.iter().cloned().collect()
    }
    
    pub async fn run(&mut self, strategy: &mut impl Strategy, data: &[RecordBatch]) -> Result<BacktestResult> {
        self.state = BacktestState::Running;
        self.is_running.store(true, Ordering::Release);
        
        let mut context = StrategyContext::new(
            self.config.symbols.clone(),
            self.config.initial_capital,
        );
        
        strategy.initialize(&mut context).await?;
        
        self.emit_event(Event::new(
            EventType::Start,
            self.current_time,
            EventPayload::Start(StartEvent {
                config: self.config.clone(),
            }),
        ));
        
        self.peak_equity = self.portfolio.total_equity();
        self.record_equity_point();
        
        for batch in data {
            if !self.is_running.load(Ordering::Acquire) {
                break;
            }
            
            while self.is_paused.load(Ordering::Acquire) {
                tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
            }
            
            self.process_batch(strategy, &mut context, batch).await?;
        }
        
        strategy.finalize(&mut context).await?;
        
        self.emit_event(Event::new(
            EventType::End,
            self.current_time,
            EventPayload::End(EndEvent {
                result: None,
            }),
        ));
        
        self.state = BacktestState::Completed;
        self.is_running.store(false, Ordering::Release);
        
        let result = self.calculate_result();
        Ok(result)
    }
    
    async fn process_batch(
        &mut self,
        strategy: &mut impl Strategy,
        context: &mut StrategyContext,
        batch: &RecordBatch,
    ) -> Result<()> {
        let close_array = batch
            .column_by_name("close")
            .ok_or_else(|| BacktestError::DataNotFound("close column not found".to_string()))?
            .as_any()
            .downcast_ref::<Float64Array>()
            .ok_or_else(|| BacktestError::TypeMismatch)?;
        
        let timestamp_array = batch
            .column_by_name("timestamp")
            .ok_or_else(|| BacktestError::DataNotFound("timestamp column not found".to_string()))?;
        
        let open_array = batch
            .column_by_name("open")
            .ok_or_else(|| BacktestError::DataNotFound("open column not found".to_string()))?
            .as_any()
            .downcast_ref::<Float64Array>()
            .ok_or_else(|| BacktestError::TypeMismatch)?;
        
        let high_array = batch
            .column_by_name("high")
            .ok_or_else(|| BacktestError::DataNotFound("high column not found".to_string()))?
            .as_any()
            .downcast_ref::<Float64Array>()
            .ok_or_else(|| BacktestError::TypeMismatch)?;
        
        let low_array = batch
            .column_by_name("low")
            .ok_or_else(|| BacktestError::DataNotFound("low column not found".to_string()))?
            .as_any()
            .downcast_ref::<Float64Array>()
            .ok_or_else(|| BacktestError::TypeMismatch)?;
        
        let symbol_array = batch
            .column_by_name("symbol")
            .ok_or_else(|| BacktestError::DataNotFound("symbol column not found".to_string()))?;
        
        for i in 0..batch.num_rows() {
            let timestamp = timestamp_array.to_data().buffers()[0]
                .typed_data::<i64>()[i] as u64;
            self.current_time = timestamp;
            context.current_time = timestamp;
            context.portfolio_value = self.portfolio.total_equity();
            context.cash = self.portfolio.cash;
            
            let symbol = symbol_array.to_data().buffers()[0]
                .typed_data::<i32>()[i] as usize;
            
            let bar = BarData {
                symbol: self.config.symbols[0].clone(),
                timestamp,
                open: open_array.value(i),
                high: high_array.value(i),
                low: low_array.value(i),
                close: close_array.value(i),
                volume: 0,
                turnover: None,
                vwap: None,
            };
            
            if self.memory_config.store_market_data_events {
                self.emit_event(Event::new(
                    EventType::MarketData,
                    timestamp,
                    EventPayload::MarketData(MarketDataEvent {
                        open: bar.open,
                        high: bar.high,
                        low: bar.low,
                        close: bar.close,
                        volume: bar.volume,
                        turnover: bar.turnover,
                        vwap: bar.vwap,
                    }),
                ));
            }
            
            strategy.on_bar(context, &bar).await?;
            
            self.process_context_events(context).await?;
            
            self.record_equity_point();
        }
        
        Ok(())
    }
    
    async fn process_context_events(&mut self, context: &mut StrategyContext) -> Result<()> {
        for event in context.events.drain(..) {
            if self.should_store_event(&event) {
                self.emit_event(event.clone());
            }
            
            if let EventPayload::Signal(signal) = &event.payload {
                let current_price = self.portfolio
                    .get_position(&signal.symbol)
                    .map(|p| p.current_price)
                    .unwrap_or(100.0);
                
                let quantity = (self.portfolio.cash * 0.1 / current_price).max(100.0);
                
                match signal.signal_type {
                    SignalType::Buy => {
                        self.place_order(
                            &signal.symbol,
                            OrderSide::Buy,
                            quantity,
                            None,
                            None,
                            event.timestamp,
                        )?;
                    }
                    SignalType::Sell => {
                        if let Some(position) = self.portfolio.get_position(&signal.symbol) {
                            if position.quantity > 0.0 {
                                self.place_order(
                                    &signal.symbol,
                                    OrderSide::Sell,
                                    position.quantity.min(quantity),
                                    None,
                                    None,
                                    event.timestamp,
                                )?;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        
        Ok(())
    }
    
    fn should_store_event(&self, event: &Event) -> bool {
        match event.event_type {
            EventType::MarketData => self.memory_config.store_market_data_events,
            EventType::OrderSubmitted | EventType::OrderAccepted | 
            EventType::OrderRejected | EventType::OrderFilled | 
            EventType::OrderCancelled => self.memory_config.store_order_events,
            EventType::Trade => self.memory_config.store_trade_events,
            EventType::Start | EventType::End => true,
            _ => true,
        }
    }
    
    fn place_order(
        &mut self,
        symbol: &str,
        side: OrderSide,
        quantity: f64,
        price: Option<f64>,
        stop_price: Option<f64>,
        time: u64,
    ) -> Result<Uuid> {
        let order_type = match (price, stop_price) {
            (None, None) => OrderType::Market,
            (Some(_), None) => OrderType::Limit,
            (None, Some(_)) => OrderType::Stop,
            (Some(_), Some(_)) => OrderType::StopLimit,
        };
        
        let order = Order::new(
            order_type,
            side.clone(),
            symbol.to_string(),
            quantity,
            price,
            stop_price,
            time,
        )?;
        
        let order_id = order.id;
        
        if self.memory_config.store_order_events {
            self.emit_event(Event::new(
                EventType::OrderSubmitted,
                time,
                EventPayload::OrderSubmitted(OrderSubmittedEvent {
                    order_id,
                    order_type,
                    order_side: side,
                    symbol: symbol.to_string(),
                    quantity,
                    price,
                    stop_price,
                }),
            ));
        }
        
        self.order_manager.submit(order)?;
        self.order_manager.accept(order_id, time)?;
        
        if self.memory_config.store_order_events {
            self.emit_event(Event::new(
                EventType::OrderAccepted,
                time,
                EventPayload::OrderAccepted(OrderAcceptedEvent {
                    order_id,
                }),
            ));
        }
        
        let execution_price = price.unwrap_or(
            self.portfolio
                .get_position(symbol)
                .map(|p| p.current_price)
                .unwrap_or(100.0),
        );
        
        let execution = self.execution_engine.execute_market_order(
            side,
            quantity,
            execution_price,
            time,
        )?;
        
        if execution.status == ExecutionStatus::Filled {
            self.portfolio.execute_trade(
                symbol,
                side,
                quantity,
                execution.fill_price,
                time,
            )?;
            
            self.order_manager.fill(
                order_id,
                execution.fill_quantity,
                execution.fill_price,
                execution.commission,
                execution.slippage,
                time,
            )?;
            
            if self.memory_config.store_order_events {
                self.emit_event(Event::new(
                    EventType::OrderFilled,
                    time,
                    EventPayload::OrderFilled(OrderFilledEvent {
                        order_id,
                        fill_quantity: execution.fill_quantity,
                        fill_price: execution.fill_price,
                        commission: execution.commission,
                        slippage: execution.slippage,
                        remaining_quantity: 0.0,
                    }),
                ));
            }
        }
        
        Ok(order_id)
    }
    
    fn emit_event(&mut self, event: Event) {
        self.event_counter += 1;
        
        if self.memory_config.event_sampling_rate > 1 {
            if self.event_counter % self.memory_config.event_sampling_rate != 0 {
                self.event_count.fetch_add(1, Ordering::Relaxed);
                return;
            }
        }
        
        self.events.push(event);
        self.event_count.fetch_add(1, Ordering::Relaxed);
    }
    
    fn record_equity_point(&mut self) {
        self.equity_counter += 1;
        
        let current_equity = self.portfolio.total_equity();
        
        if current_equity > self.peak_equity {
            self.peak_equity = current_equity;
        }
        
        if self.peak_equity > 0.0 {
            self.current_drawdown = (self.peak_equity - current_equity) / self.peak_equity;
        }
        
        if self.memory_config.equity_sampling_rate > 1 {
            if self.equity_counter % self.memory_config.equity_sampling_rate != 0 {
                return;
            }
        }
        
        let timestamp = DateTime::from_timestamp_nanos(self.current_time as i64)
            .unwrap_or_else(|| DateTime::from_naive_utc_and_offset(
                chrono::NaiveDateTime::default(),
                Utc,
            ));
        
        let equity_point = EquityPoint {
            timestamp,
            equity: current_equity,
            cash: self.portfolio.cash,
            position_value: self.portfolio.position_value(),
        };
        
        self.equity_curve.push(equity_point);
    }
    
    fn calculate_result(&self) -> BacktestResult {
        let final_equity = self.portfolio.total_equity();
        let total_return = (final_equity - self.config.initial_capital) / self.config.initial_capital;
        
        let equity_points: Vec<EquityPoint> = self.equity_curve();
        
        let returns: Vec<f64> = equity_points
            .windows(2)
            .filter_map(|w| {
                if w[0].equity > 0.0 {
                    Some((w[1].equity - w[0].equity) / w[0].equity)
                } else {
                    None
                }
            })
            .collect();
        
        let sharpe_ratio = if !returns.is_empty() {
            let mean_return = returns.iter().sum::<f64>() / returns.len() as f64;
            let std_dev = (returns.iter().map(|&r| (r - mean_return).powi(2)).sum::<f64>() / returns.len() as f64).sqrt();
            if std_dev > 0.0 {
                (mean_return - 0.0001) / std_dev * (252.0_f64).sqrt()
            } else {
                0.0
            }
        } else {
            0.0
        };
        
        let max_drawdown = self.calculate_max_drawdown();
        let annualized_return = if !equity_points.is_empty() {
            (1.0 + total_return).powf(252.0 / equity_points.len() as f64) - 1.0
        } else {
            0.0
        };
        
        BacktestResult {
            config: self.config.clone(),
            total_return,
            annualized_return,
            sharpe_ratio,
            sortino_ratio: 0.0,
            max_drawdown,
            max_drawdown_duration: 0,
            win_rate: 0.0,
            profit_factor: 0.0,
            total_trades: self.trades.len(),
            winning_trades: 0,
            losing_trades: 0,
            avg_win: 0.0,
            avg_loss: 0.0,
            avg_holding_period: 0,
            final_equity,
            equity_curve: equity_points,
            trade_history: self.trades(),
        }
    }
    
    fn calculate_max_drawdown(&self) -> f64 {
        let equity_points = self.equity_curve();
        
        if equity_points.is_empty() {
            return 0.0;
        }
        
        let mut peak = equity_points[0].equity;
        let mut max_drawdown = 0.0;
        
        for point in &equity_points {
            if point.equity > peak {
                peak = point.equity;
            }
            
            let drawdown = (peak - point.equity) / peak;
            if drawdown > max_drawdown {
                max_drawdown = drawdown;
            }
        }
        
        max_drawdown
    }
    
    pub fn pause(&self) {
        self.is_paused.store(true, Ordering::Release);
    }
    
    pub fn resume(&self) {
        self.is_paused.store(false, Ordering::Release);
    }
    
    pub fn stop(&self) {
        self.is_running.store(false, Ordering::Release);
        self.is_paused.store(false, Ordering::Release);
        self.state = BacktestState::Stopped;
    }
    
    pub fn get_state(&self) -> BacktestState {
        self.state.clone()
    }
}
