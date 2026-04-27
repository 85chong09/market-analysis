use crate::types::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub id: Uuid,
    pub event_type: EventType,
    pub timestamp: u64,
    pub symbol: Option<String>,
    pub payload: EventPayload,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum EventPayload {
    MarketData(MarketDataEvent),
    OrderSubmitted(OrderSubmittedEvent),
    OrderAccepted(OrderAcceptedEvent),
    OrderRejected(OrderRejectedEvent),
    OrderFilled(OrderFilledEvent),
    OrderCancelled(OrderCancelledEvent),
    Trade(TradeEvent),
    PositionUpdate(PositionUpdateEvent),
    PortfolioUpdate(PortfolioUpdateEvent),
    Signal(SignalEvent),
    Start(StartEvent),
    End(EndEvent),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MarketDataEvent {
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: u64,
    pub turnover: Option<f64>,
    pub vwap: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrderSubmittedEvent {
    pub order_id: Uuid,
    pub order_type: OrderType,
    pub order_side: OrderSide,
    pub symbol: String,
    pub quantity: f64,
    pub price: Option<f64>,
    pub stop_price: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrderAcceptedEvent {
    pub order_id: Uuid,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrderRejectedEvent {
    pub order_id: Uuid,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrderFilledEvent {
    pub order_id: Uuid,
    pub fill_quantity: f64,
    pub fill_price: f64,
    pub commission: f64,
    pub slippage: f64,
    pub remaining_quantity: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrderCancelledEvent {
    pub order_id: Uuid,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TradeEvent {
    pub trade_id: Uuid,
    pub symbol: String,
    pub side: OrderSide,
    pub quantity: f64,
    pub price: f64,
    pub commission: f64,
    pub slippage: f64,
    pub realized_pnl: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PositionUpdateEvent {
    pub symbol: String,
    pub side: PositionSide,
    pub quantity: f64,
    pub average_cost: f64,
    pub current_price: f64,
    pub unrealized_pnl: f64,
    pub unrealized_pnl_pct: f64,
    pub market_value: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PortfolioUpdateEvent {
    pub cash: f64,
    pub position_value: f64,
    pub total_equity: f64,
    pub used_margin: f64,
    pub available_margin: f64,
    pub total_pnl: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignalEvent {
    pub signal_id: Uuid,
    pub symbol: String,
    pub signal_type: SignalType,
    pub confidence: f64,
    pub metadata: std::collections::HashMap<String, serde_json::Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum SignalType {
    Buy,
    Sell,
    Hold,
    Short,
    Cover,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StartEvent {
    pub config: BacktestConfig,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EndEvent {
    pub result: Option<BacktestResult>,
}

impl Event {
    pub fn new(event_type: EventType, timestamp: u64, payload: EventPayload) -> Self {
        let symbol = match &payload {
            EventPayload::MarketData(e) => None,
            EventPayload::OrderSubmitted(e) => Some(e.symbol.clone()),
            EventPayload::OrderAccepted(_) => None,
            EventPayload::OrderRejected(_) => None,
            EventPayload::OrderFilled(_) => None,
            EventPayload::OrderCancelled(_) => None,
            EventPayload::Trade(e) => Some(e.symbol.clone()),
            EventPayload::PositionUpdate(e) => Some(e.symbol.clone()),
            EventPayload::PortfolioUpdate(_) => None,
            EventPayload::Signal(e) => Some(e.symbol.clone()),
            EventPayload::Start(_) => None,
            EventPayload::End(_) => None,
        };
        
        Self {
            id: Uuid::new_v4(),
            event_type,
            timestamp,
            symbol,
            payload,
        }
    }
}
