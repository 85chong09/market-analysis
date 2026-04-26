use crate::error::{BacktestError, Result};
use crate::types::*;
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use uuid::Uuid;

pub struct ExecutionEngine {
    pub commission_rate: f64,
    pub slippage_rate: f64,
    pub enable_slippage: bool,
    pub enable_commission: bool,
    pub fill_probability: f64,
    pub partial_fill_probability: f64,
}

impl ExecutionEngine {
    pub fn new(commission_rate: f64, slippage_rate: f64) -> Self {
        Self {
            commission_rate,
            slippage_rate,
            enable_slippage: true,
            enable_commission: true,
            fill_probability: 1.0,
            partial_fill_probability: 0.0,
        }
    }
    
    pub fn execute_market_order(
        &self,
        side: OrderSide,
        quantity: f64,
        current_price: f64,
        time: u64,
    ) -> Result<ExecutionResult> {
        if quantity <= 0.0 {
            return Err(BacktestError::InvalidParameter("Quantity must be positive".to_string()));
        }
        
        let execution_price = if self.enable_slippage {
            match side {
                OrderSide::Buy => current_price * (1.0 + self.slippage_rate),
                OrderSide::Sell => current_price * (1.0 - self.slippage_rate),
            }
        } else {
            current_price
        };
        
        let commission = if self.enable_commission {
            quantity * execution_price * self.commission_rate
        } else {
            0.0
        };
        
        let slippage = if self.enable_slippage {
            (execution_price - current_price).abs() * quantity
        } else {
            0.0
        };
        
        Ok(ExecutionResult {
            order_id: Uuid::new_v4(),
            fill_quantity: quantity,
            fill_price: execution_price,
            commission,
            slippage,
            execution_time: time,
            status: ExecutionStatus::Filled,
        })
    }
    
    pub fn execute_limit_order(
        &self,
        side: OrderSide,
        quantity: f64,
        limit_price: f64,
        current_price: f64,
        time: u64,
    ) -> Result<ExecutionResult> {
        if quantity <= 0.0 {
            return Err(BacktestError::InvalidParameter("Quantity must be positive".to_string()));
        }
        
        let can_fill = match side {
            OrderSide::Buy => current_price <= limit_price,
            OrderSide::Sell => current_price >= limit_price,
        };
        
        if !can_fill {
            return Ok(ExecutionResult {
                order_id: Uuid::new_v4(),
                fill_quantity: 0.0,
                fill_price: 0.0,
                commission: 0.0,
                slippage: 0.0,
                execution_time: time,
                status: ExecutionStatus::NotFilled,
            });
        }
        
        self.execute_market_order(side, quantity, limit_price, time)
    }
    
    pub fn execute_stop_order(
        &self,
        side: OrderSide,
        quantity: f64,
        stop_price: f64,
        current_price: f64,
        time: u64,
    ) -> Result<ExecutionResult> {
        if quantity <= 0.0 {
            return Err(BacktestError::InvalidParameter("Quantity must be positive".to_string()));
        }
        
        let triggered = match side {
            OrderSide::Buy => current_price >= stop_price,
            OrderSide::Sell => current_price <= stop_price,
        };
        
        if !triggered {
            return Ok(ExecutionResult {
                order_id: Uuid::new_v4(),
                fill_quantity: 0.0,
                fill_price: 0.0,
                commission: 0.0,
                slippage: 0.0,
                execution_time: time,
                status: ExecutionStatus::NotTriggered,
            });
        }
        
        self.execute_market_order(side, quantity, current_price, time)
    }
    
    pub fn calculate_transaction_cost(
        &self,
        quantity: f64,
        price: f64,
        side: OrderSide,
    ) -> TransactionCost {
        let notional = quantity * price;
        let commission = if self.enable_commission {
            notional * self.commission_rate
        } else {
            0.0
        };
        let slippage = if self.enable_slippage {
            notional * self.slippage_rate
        } else {
            0.0
        };
        
        TransactionCost {
            commission,
            slippage,
            market_impact: 0.0,
            total: commission + slippage,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ExecutionResult {
    pub order_id: Uuid,
    pub fill_quantity: f64,
    pub fill_price: f64,
    pub commission: f64,
    pub slippage: f64,
    pub execution_time: u64,
    pub status: ExecutionStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecutionStatus {
    NotTriggered,
    NotFilled,
    PartialFill,
    Filled,
    Rejected,
}

#[derive(Clone, Debug)]
pub struct TransactionCost {
    pub commission: f64,
    pub slippage: f64,
    pub market_impact: f64,
    pub total: f64,
}

pub struct SlippageModel {
    pub model_type: SlippageModelType,
    pub base_slippage: f64,
    pub volatility_factor: f64,
    pub volume_factor: f64,
}

impl SlippageModel {
    pub fn fixed(base_slippage: f64) -> Self {
        Self {
            model_type: SlippageModelType::Fixed,
            base_slippage,
            volatility_factor: 0.0,
            volume_factor: 0.0,
        }
    }
    
    pub fn percentage(base_slippage: f64) -> Self {
        Self {
            model_type: SlippageModelType::Percentage,
            base_slippage,
            volatility_factor: 0.0,
            volume_factor: 0.0,
        }
    }
    
    pub fn calculate(
        &self,
        quantity: f64,
        price: f64,
        volatility: Option<f64>,
        market_volume: Option<f64>,
    ) -> f64 {
        match self.model_type {
            SlippageModelType::Fixed => self.base_slippage,
            SlippageModelType::Percentage => price * self.base_slippage,
            SlippageModelType::VolatilityAdjusted => {
                let mut slippage = price * self.base_slippage;
                if let Some(vol) = volatility {
                    slippage *= 1.0 + vol * self.volatility_factor;
                }
                slippage
            }
            SlippageModelType::MarketImpact => {
                let mut slippage = price * self.base_slippage;
                if let Some(market_vol) = market_volume {
                    if market_vol > 0.0 {
                        let participation = quantity / market_vol;
                        slippage *= 1.0 + participation * self.volume_factor;
                    }
                }
                slippage
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlippageModelType {
    Fixed,
    Percentage,
    VolatilityAdjusted,
    MarketImpact,
}

pub struct CommissionModel {
    pub model_type: CommissionModelType,
    pub fixed_fee: f64,
    pub percentage_rate: f64,
    pub per_share_fee: f64,
    pub minimum_fee: f64,
    pub maximum_fee: Option<f64>,
}

impl CommissionModel {
    pub fn fixed(fixed_fee: f64) -> Self {
        Self {
            model_type: CommissionModelType::Fixed,
            fixed_fee,
            percentage_rate: 0.0,
            per_share_fee: 0.0,
            minimum_fee: 0.0,
            maximum_fee: None,
        }
    }
    
    pub fn percentage(rate: f64) -> Self {
        Self {
            model_type: CommissionModelType::Percentage,
            fixed_fee: 0.0,
            percentage_rate: rate,
            per_share_fee: 0.0,
            minimum_fee: 0.0,
            maximum_fee: None,
        }
    }
    
    pub fn per_share(per_share_fee: f64, minimum_fee: f64) -> Self {
        Self {
            model_type: CommissionModelType::PerShare,
            fixed_fee: 0.0,
            percentage_rate: 0.0,
            per_share_fee,
            minimum_fee,
            maximum_fee: None,
        }
    }
    
    pub fn calculate(&self, quantity: f64, price: f64) -> f64 {
        let notional = quantity * price;
        
        let commission = match self.model_type {
            CommissionModelType::Fixed => self.fixed_fee,
            CommissionModelType::Percentage => notional * self.percentage_rate,
            CommissionModelType::PerShare => {
                let fee = quantity * self.per_share_fee;
                fee.max(self.minimum_fee)
            }
            CommissionModelType::Tiered => {
                let mut fee = notional * self.percentage_rate;
                fee = fee.max(self.minimum_fee);
                if let Some(max) = self.maximum_fee {
                    fee = fee.min(max);
                }
                fee
            }
        };
        
        commission
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommissionModelType {
    Fixed,
    Percentage,
    PerShare,
    Tiered,
}
