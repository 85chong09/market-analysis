use crate::error::{BacktestError, Result};
use crate::types::*;
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Position {
    pub symbol: String,
    pub side: PositionSide,
    pub quantity: f64,
    pub average_cost: f64,
    pub current_price: f64,
    pub realized_pnl: f64,
    pub entry_time: u64,
    pub last_update_time: u64,
}

impl Position {
    pub fn new(symbol: String, side: PositionSide, quantity: f64, price: f64, time: u64) -> Self {
        Self {
            symbol,
            side,
            quantity,
            average_cost: price,
            current_price: price,
            realized_pnl: 0.0,
            entry_time: time,
            last_update_time: time,
        }
    }
    
    pub fn market_value(&self) -> f64 {
        self.quantity * self.current_price
    }
    
    pub fn unrealized_pnl(&self) -> f64 {
        match self.side {
            PositionSide::Long => (self.current_price - self.average_cost) * self.quantity,
            PositionSide::Short => (self.average_cost - self.current_price) * self.quantity,
        }
    }
    
    pub fn unrealized_pnl_pct(&self) -> f64 {
        if self.average_cost == 0.0 {
            return 0.0;
        }
        match self.side {
            PositionSide::Long => (self.current_price - self.average_cost) / self.average_cost,
            PositionSide::Short => (self.average_cost - self.current_price) / self.average_cost,
        }
    }
    
    pub fn update_price(&mut self, price: f64, time: u64) {
        self.current_price = price;
        self.last_update_time = time;
    }
}

pub struct Portfolio {
    pub id: Uuid,
    pub cash: f64,
    pub initial_capital: f64,
    pub positions: DashMap<String, Position>,
    pub total_trades: AtomicUsize,
    pub total_commission: AtomicU64,
    pub total_slippage: AtomicU64,
    pub commission_rate: f64,
    pub slippage_rate: f64,
    pub enable_short_selling: bool,
    pub max_leverage: f64,
}

impl Portfolio {
    pub fn new(
        initial_capital: f64,
        commission_rate: f64,
        slippage_rate: f64,
        enable_short_selling: bool,
        max_leverage: f64,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            cash: initial_capital,
            initial_capital,
            positions: DashMap::new(),
            total_trades: AtomicUsize::new(0),
            total_commission: AtomicU64::new(0),
            total_slippage: AtomicU64::new(0),
            commission_rate,
            slippage_rate,
            enable_short_selling,
            max_leverage,
        }
    }
    
    pub fn total_equity(&self) -> f64 {
        let position_value: f64 = self.positions
            .iter()
            .map(|entry| entry.value().market_value())
            .sum();
        self.cash + position_value
    }
    
    pub fn position_value(&self) -> f64 {
        self.positions
            .iter()
            .map(|entry| entry.value().market_value())
            .sum()
    }
    
    pub fn total_pnl(&self) -> f64 {
        self.total_equity() - self.initial_capital
    }
    
    pub fn total_pnl_pct(&self) -> f64 {
        if self.initial_capital == 0.0 {
            return 0.0;
        }
        self.total_pnl() / self.initial_capital
    }
    
    pub fn unrealized_pnl(&self) -> f64 {
        self.positions
            .iter()
            .map(|entry| entry.value().unrealized_pnl())
            .sum()
    }
    
    pub fn get_position(&self, symbol: &str) -> Option<Position> {
        self.positions.get(symbol).map(|p| p.clone())
    }
    
    pub fn has_position(&self, symbol: &str) -> bool {
        self.positions.contains_key(symbol)
    }
    
    pub fn execute_trade(
        &mut self,
        symbol: &str,
        side: OrderSide,
        quantity: f64,
        price: f64,
        time: u64,
    ) -> Result<TradeResult> {
        let commission = quantity * price * self.commission_rate;
        let slippage = quantity * price * self.slippage_rate;
        let total_cost = quantity * price + commission + slippage;
        
        match side {
            OrderSide::Buy => {
                if self.cash < total_cost {
                    return Err(BacktestError::InsufficientFunds {
                        required: total_cost,
                        available: self.cash,
                    });
                }
                
                if let Some(mut position) = self.positions.get_mut(symbol) {
                    match position.side {
                        PositionSide::Long => {
                            let new_quantity = position.quantity + quantity;
                            let new_avg_cost = (position.average_cost * position.quantity + price * quantity) / new_quantity;
                            position.quantity = new_quantity;
                            position.average_cost = new_avg_cost;
                            position.current_price = price;
                            position.last_update_time = time;
                        }
                        PositionSide::Short => {
                            let close_quantity = quantity.min(position.quantity);
                            let realized_pnl = match position.side {
                                PositionSide::Short => (position.average_cost - price) * close_quantity,
                                _ => 0.0,
                            };
                            
                            position.quantity -= close_quantity;
                            position.realized_pnl += realized_pnl;
                            position.last_update_time = time;
                            
                            if position.quantity == 0.0 {
                                self.positions.remove(symbol);
                            } else if quantity > close_quantity {
                                let remaining_quantity = quantity - close_quantity;
                                let new_position = Position::new(
                                    symbol.to_string(),
                                    PositionSide::Long,
                                    remaining_quantity,
                                    price,
                                    time,
                                );
                                self.positions.insert(symbol.to_string(), new_position);
                            }
                        }
                    }
                } else {
                    let position = Position::new(
                        symbol.to_string(),
                        PositionSide::Long,
                        quantity,
                        price,
                        time,
                    );
                    self.positions.insert(symbol.to_string(), position);
                }
                
                self.cash -= total_cost;
            }
            OrderSide::Sell => {
                if let Some(mut position) = self.positions.get_mut(symbol) {
                    match position.side {
                        PositionSide::Long => {
                            if position.quantity < quantity {
                                return Err(BacktestError::InsufficientShares {
                                    symbol: symbol.to_string(),
                                    required: quantity,
                                    available: position.quantity,
                                });
                            }
                            
                            let realized_pnl = (price - position.average_cost) * quantity;
                            
                            position.quantity -= quantity;
                            position.realized_pnl += realized_pnl;
                            position.last_update_time = time;
                            
                            if position.quantity == 0.0 {
                                self.positions.remove(symbol);
                            }
                            
                            let proceeds = quantity * price - commission - slippage;
                            self.cash += proceeds;
                        }
                        PositionSide::Short => {
                            let new_quantity = position.quantity + quantity;
                            let new_avg_cost = (position.average_cost * position.quantity + price * quantity) / new_quantity;
                            position.quantity = new_quantity;
                            position.average_cost = new_avg_cost;
                            position.current_price = price;
                            position.last_update_time = time;
                            
                            self.cash -= commission + slippage;
                        }
                    }
                } else if self.enable_short_selling {
                    let position = Position::new(
                        symbol.to_string(),
                        PositionSide::Short,
                        quantity,
                        price,
                        time,
                    );
                    self.positions.insert(symbol.to_string(), position);
                    
                    self.cash += quantity * price - commission - slippage;
                } else {
                    return Err(BacktestError::InsufficientShares {
                        symbol: symbol.to_string(),
                        required: quantity,
                        available: 0.0,
                    });
                }
            }
        }
        
        self.total_trades.fetch_add(1, Ordering::Relaxed);
        self.total_commission.fetch_add((commission * 1e9) as u64, Ordering::Relaxed);
        self.total_slippage.fetch_add((slippage * 1e9) as u64, Ordering::Relaxed);
        
        Ok(TradeResult {
            commission,
            slippage,
            total_cost,
        })
    }
    
    pub fn update_prices(&self, prices: &std::collections::HashMap<String, f64>, time: u64) {
        for (symbol, &price) in prices {
            if let Some(mut position) = self.positions.get_mut(symbol) {
                position.update_price(price, time);
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct TradeResult {
    pub commission: f64,
    pub slippage: f64,
    pub total_cost: f64,
}
