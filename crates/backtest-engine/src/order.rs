use crate::error::{BacktestError, Result};
use crate::types::*;
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Order {
    pub id: Uuid,
    pub order_type: OrderType,
    pub order_side: OrderSide,
    pub symbol: String,
    pub quantity: f64,
    pub filled_quantity: f64,
    pub price: Option<f64>,
    pub stop_price: Option<f64>,
    pub status: OrderStatus,
    pub created_time: u64,
    pub modified_time: u64,
    pub filled_time: Option<u64>,
    pub avg_fill_price: f64,
    pub total_commission: f64,
    pub total_slippage: f64,
    pub time_in_force: TimeInForce,
    pub client_order_id: Option<String>,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum TimeInForce {
    GTC,
    IOC,
    FOK,
    DAY,
}

impl Order {
    pub fn new(
        order_type: OrderType,
        order_side: OrderSide,
        symbol: String,
        quantity: f64,
        price: Option<f64>,
        stop_price: Option<f64>,
        time: u64,
    ) -> Result<Self> {
        if quantity <= 0.0 {
            return Err(BacktestError::InvalidParameter("Quantity must be positive".to_string()));
        }
        
        match order_type {
            OrderType::Limit => {
                if price.is_none() {
                    return Err(BacktestError::InvalidParameter("Limit order requires price".to_string()));
                }
            }
            OrderType::Stop => {
                if stop_price.is_none() {
                    return Err(BacktestError::InvalidParameter("Stop order requires stop_price".to_string()));
                }
            }
            OrderType::StopLimit => {
                if price.is_none() || stop_price.is_none() {
                    return Err(BacktestError::InvalidParameter("Stop-limit order requires price and stop_price".to_string()));
                }
            }
            _ => {}
        }
        
        Ok(Self {
            id: Uuid::new_v4(),
            order_type,
            order_side,
            symbol,
            quantity,
            filled_quantity: 0.0,
            price,
            stop_price,
            status: OrderStatus::Pending,
            created_time: time,
            modified_time: time,
            filled_time: None,
            avg_fill_price: 0.0,
            total_commission: 0.0,
            total_slippage: 0.0,
            time_in_force: TimeInForce::GTC,
            client_order_id: None,
            tags: Vec::new(),
        })
    }
    
    pub fn remaining_quantity(&self) -> f64 {
        self.quantity - self.filled_quantity
    }
    
    pub fn is_complete(&self) -> bool {
        matches!(self.status, OrderStatus::Filled | OrderStatus::Rejected | OrderStatus::Cancelled | OrderStatus::Expired)
    }
    
    pub fn is_active(&self) -> bool {
        matches!(self.status, OrderStatus::Pending | OrderStatus::Submitted | OrderStatus::Accepted | OrderStatus::PartialFill)
    }
}

pub struct OrderBook {
    pub symbol: String,
    pub bids: Vec<OrderBookLevel>,
    pub asks: Vec<OrderBookLevel>,
    pub last_update_time: u64,
}

#[derive(Clone, Debug)]
pub struct OrderBookLevel {
    pub price: f64,
    pub quantity: f64,
    pub order_count: u32,
}

impl OrderBook {
    pub fn new(symbol: String) -> Self {
        Self {
            symbol,
            bids: Vec::new(),
            asks: Vec::new(),
            last_update_time: 0,
        }
    }
    
    pub fn best_bid(&self) -> Option<&OrderBookLevel> {
        self.bids.first()
    }
    
    pub fn best_ask(&self) -> Option<&OrderBookLevel> {
        self.asks.first()
    }
    
    pub fn spread(&self) -> Option<f64> {
        match (self.best_bid(), self.best_ask()) {
            (Some(bid), Some(ask)) => Some(ask.price - bid.price),
            _ => None,
        }
    }
    
    pub fn mid_price(&self) -> Option<f64> {
        match (self.best_bid(), self.best_ask()) {
            (Some(bid), Some(ask)) => Some((bid.price + ask.price) / 2.0),
            _ => None,
        }
    }
    
    pub fn update_bids(&mut self, bids: Vec<OrderBookLevel>, time: u64) {
        self.bids = bids;
        self.bids.sort_by(|a, b| b.price.partial_cmp(&a.price).unwrap());
        self.last_update_time = time;
    }
    
    pub fn update_asks(&mut self, asks: Vec<OrderBookLevel>, time: u64) {
        self.asks = asks;
        self.asks.sort_by(|a, b| a.price.partial_cmp(&b.price).unwrap());
        self.last_update_time = time;
    }
}

pub struct OrderManager {
    orders: DashMap<Uuid, Order>,
    symbol_index: DashMap<String, Vec<Uuid>>,
    pending_orders: DashMap<Uuid, ()>,
    active_orders: DashMap<Uuid, ()>,
}

impl OrderManager {
    pub fn new() -> Self {
        Self {
            orders: DashMap::new(),
            symbol_index: DashMap::new(),
            pending_orders: DashMap::new(),
            active_orders: DashMap::new(),
        }
    }
    
    pub fn submit(&self, order: Order) -> Result<Uuid> {
        let order_id = order.id;
        let symbol = order.symbol.clone();
        
        self.orders.insert(order_id, order);
        self.pending_orders.insert(order_id, ());
        
        self.symbol_index
            .entry(symbol)
            .or_default()
            .push(order_id);
        
        Ok(order_id)
    }
    
    pub fn accept(&self, order_id: Uuid, time: u64) -> Result<()> {
        let mut order = self.orders
            .get_mut(&order_id)
            .ok_or_else(|| BacktestError::OrderNotFound(order_id))?;
        
        order.status = OrderStatus::Accepted;
        order.modified_time = time;
        
        self.pending_orders.remove(&order_id);
        self.active_orders.insert(order_id, ());
        
        Ok(())
    }
    
    pub fn reject(&self, order_id: Uuid, reason: &str, time: u64) -> Result<()> {
        let mut order = self.orders
            .get_mut(&order_id)
            .ok_or_else(|| BacktestError::OrderNotFound(order_id))?;
        
        order.status = OrderStatus::Rejected;
        order.modified_time = time;
        
        self.pending_orders.remove(&order_id);
        self.active_orders.remove(&order_id);
        
        Ok(())
    }
    
    pub fn fill(&self, order_id: Uuid, fill_quantity: f64, fill_price: f64, commission: f64, slippage: f64, time: u64) -> Result<()> {
        let mut order = self.orders
            .get_mut(&order_id)
            .ok_or_else(|| BacktestError::OrderNotFound(order_id))?;
        
        let current_filled = order.filled_quantity;
        let new_filled = current_filled + fill_quantity;
        
        let total_value = order.avg_fill_price * current_filled + fill_price * fill_quantity;
        let new_avg_price = if new_filled > 0.0 { total_value / new_filled } else { 0.0 };
        
        order.filled_quantity = new_filled;
        order.avg_fill_price = new_avg_price;
        order.total_commission += commission;
        order.total_slippage += slippage;
        order.modified_time = time;
        
        if new_filled >= order.quantity {
            order.status = OrderStatus::Filled;
            order.filled_time = Some(time);
            self.active_orders.remove(&order_id);
        } else {
            order.status = OrderStatus::PartialFill;
        }
        
        Ok(())
    }
    
    pub fn cancel(&self, order_id: Uuid, reason: &str, time: u64) -> Result<()> {
        let mut order = self.orders
            .get_mut(&order_id)
            .ok_or_else(|| BacktestError::OrderNotFound(order_id))?;
        
        if !order.is_active() {
            return Err(BacktestError::OrderError(format!("Cannot cancel order with status: {:?}", order.status)));
        }
        
        order.status = OrderStatus::Cancelled;
        order.modified_time = time;
        
        self.pending_orders.remove(&order_id);
        self.active_orders.remove(&order_id);
        
        Ok(())
    }
    
    pub fn get(&self, order_id: Uuid) -> Option<Order> {
        self.orders.get(&order_id).map(|o| o.clone())
    }
    
    pub fn get_by_symbol(&self, symbol: &str) -> Vec<Order> {
        self.symbol_index
            .get(symbol)
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| self.orders.get(id).map(|o| o.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }
    
    pub fn pending_count(&self) -> usize {
        self.pending_orders.len()
    }
    
    pub fn active_count(&self) -> usize {
        self.active_orders.len()
    }
    
    pub fn total_count(&self) -> usize {
        self.orders.len()
    }
}

impl Default for OrderManager {
    fn default() -> Self {
        Self::new()
    }
}
