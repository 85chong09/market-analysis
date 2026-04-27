use crate::types::*;
use statrs::statistics::{Data, OrderStatistics, Statistics};
use std::collections::VecDeque;

pub fn calculate_total_return(equity_curve: &[EquityPoint]) -> f64 {
    if equity_curve.is_empty() {
        return 0.0;
    }
    
    let initial = equity_curve[0].equity;
    let final_ = equity_curve.last().unwrap().equity;
    
    if initial == 0.0 {
        return 0.0;
    }
    
    (final_ - initial) / initial
}

pub fn calculate_annualized_return(equity_curve: &[EquityPoint], trading_days_per_year: f64) -> f64 {
    if equity_curve.len() < 2 {
        return 0.0;
    }
    
    let total_return = calculate_total_return(equity_curve);
    let periods = equity_curve.len() as f64;
    
    (1.0 + total_return).powf(trading_days_per_year / periods) - 1.0
}

pub fn calculate_sharpe_ratio(
    equity_curve: &[EquityPoint],
    risk_free_rate: f64,
    trading_days_per_year: f64,
) -> f64 {
    if equity_curve.len() < 2 {
        return 0.0;
    }
    
    let returns: Vec<f64> = equity_curve
        .windows(2)
        .filter_map(|w| {
            if w[0].equity > 0.0 {
                Some((w[1].equity - w[0].equity) / w[0].equity)
            } else {
                None
            }
        })
        .collect();
    
    if returns.is_empty() {
        return 0.0;
    }
    
    let daily_rf = risk_free_rate / trading_days_per_year;
    
    let excess_returns: Vec<f64> = returns.iter().map(|&r| r - daily_rf).collect();
    
    let mean_excess = excess_returns.iter().sum::<f64>() / excess_returns.len() as f64;
    
    let std_dev = {
        let variance = excess_returns
            .iter()
            .map(|&r| (r - mean_excess).powi(2))
            .sum::<f64>()
            / excess_returns.len() as f64;
        variance.sqrt()
    };
    
    if std_dev == 0.0 {
        return 0.0;
    }
    
    mean_excess / std_dev * trading_days_per_year.sqrt()
}

pub fn calculate_sortino_ratio(
    equity_curve: &[EquityPoint],
    risk_free_rate: f64,
    trading_days_per_year: f64,
) -> f64 {
    if equity_curve.len() < 2 {
        return 0.0;
    }
    
    let returns: Vec<f64> = equity_curve
        .windows(2)
        .filter_map(|w| {
            if w[0].equity > 0.0 {
                Some((w[1].equity - w[0].equity) / w[0].equity)
            } else {
                None
            }
        })
        .collect();
    
    if returns.is_empty() {
        return 0.0;
    }
    
    let daily_rf = risk_free_rate / trading_days_per_year;
    let mean_return = returns.iter().sum::<f64>() / returns.len() as f64;
    
    let downside_returns: Vec<f64> = returns
        .iter()
        .filter(|&&r| r < daily_rf)
        .map(|&r| r - daily_rf)
        .collect();
    
    if downside_returns.is_empty() {
        return if mean_return > daily_rf {
            f64::INFINITY
        } else {
            0.0
        };
    }
    
    let downside_deviation = {
        let mean_downside = downside_returns.iter().sum::<f64>() / downside_returns.len() as f64;
        let variance = downside_returns
            .iter()
            .map(|&r| (r - mean_downside).powi(2))
            .sum::<f64>()
            / downside_returns.len() as f64;
        variance.sqrt()
    };
    
    if downside_deviation == 0.0 {
        return 0.0;
    }
    
    (mean_return - daily_rf) / downside_deviation * trading_days_per_year.sqrt()
}

pub fn calculate_max_drawdown(equity_curve: &[EquityPoint]) -> (f64, usize, usize) {
    if equity_curve.is_empty() {
        return (0.0, 0, 0);
    }
    
    let mut peak = (0, equity_curve[0].equity);
    let mut max_dd = 0.0;
    let mut peak_idx = 0;
    let mut trough_idx = 0;
    
    for (i, point) in equity_curve.iter().enumerate() {
        if point.equity > peak.1 {
            peak = (i, point.equity);
        }
        
        let drawdown = (peak.1 - point.equity) / peak.1;
        if drawdown > max_dd {
            max_dd = drawdown;
            peak_idx = peak.0;
            trough_idx = i;
        }
    }
    
    (max_dd, peak_idx, trough_idx)
}

pub fn calculate_drawdown_duration(equity_curve: &[EquityPoint]) -> Vec<(usize, usize)> {
    if equity_curve.is_empty() {
        return Vec::new();
    }
    
    let mut durations = Vec::new();
    let mut peak = equity_curve[0].equity;
    let mut peak_idx = 0;
    let mut in_drawdown = false;
    let mut current_drawdown_start = 0;
    
    for (i, point) in equity_curve.iter().enumerate() {
        if point.equity > peak {
            if in_drawdown {
                durations.push((current_drawdown_start, i));
                in_drawdown = false;
            }
            peak = point.equity;
            peak_idx = i;
        } else {
            if !in_drawdown && point.equity < peak {
                in_drawdown = true;
                current_drawdown_start = peak_idx;
            }
        }
    }
    
    if in_drawdown {
        durations.push((current_drawdown_start, equity_curve.len() - 1));
    }
    
    durations
}

pub fn calculate_win_rate(trades: &[TradeRecord]) -> f64 {
    if trades.is_empty() {
        return 0.0;
    }
    
    let winning = trades.iter().filter(|t| t.realized_pnl > 0.0).count();
    winning as f64 / trades.len() as f64
}

pub fn calculate_profit_factor(trades: &[TradeRecord]) -> f64 {
    if trades.is_empty() {
        return 0.0;
    }
    
    let gross_profit: f64 = trades
        .iter()
        .filter(|t| t.realized_pnl > 0.0)
        .map(|t| t.realized_pnl)
        .sum();
    
    let gross_loss: f64 = trades
        .iter()
        .filter(|t| t.realized_pnl < 0.0)
        .map(|t| t.realized_pnl.abs())
        .sum();
    
    if gross_loss == 0.0 {
        if gross_profit > 0.0 {
            f64::INFINITY
        } else {
            0.0
        }
    } else {
        gross_profit / gross_loss
    }
}

pub fn calculate_avg_win_loss(trades: &[TradeRecord]) -> (f64, f64) {
    let winning: Vec<f64> = trades
        .iter()
        .filter(|t| t.realized_pnl > 0.0)
        .map(|t| t.realized_pnl)
        .collect();
    
    let losing: Vec<f64> = trades
        .iter()
        .filter(|t| t.realized_pnl < 0.0)
        .map(|t| t.realized_pnl)
        .collect();
    
    let avg_win = if winning.is_empty() {
        0.0
    } else {
        winning.iter().sum::<f64>() / winning.len() as f64
    };
    
    let avg_loss = if losing.is_empty() {
        0.0
    } else {
        losing.iter().sum::<f64>() / losing.len() as f64
    };
    
    (avg_win, avg_loss)
}

pub fn calculate_var(returns: &[f64], confidence_level: f64) -> f64 {
    if returns.is_empty() {
        return 0.0;
    }
    
    let mut sorted = returns.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    
    let index = ((1.0 - confidence_level) * sorted.len() as f64).floor() as usize;
    
    if index < sorted.len() {
        sorted[index]
    } else {
        sorted[0]
    }
}

pub fn calculate_cvar(returns: &[f64], confidence_level: f64) -> f64 {
    if returns.is_empty() {
        return 0.0;
    }
    
    let mut sorted = returns.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    
    let index = ((1.0 - confidence_level) * sorted.len() as f64).floor() as usize;
    
    if index >= sorted.len() {
        return sorted[0];
    }
    
    let tail: Vec<f64> = sorted[0..=index].to_vec();
    
    if tail.is_empty() {
        0.0
    } else {
        tail.iter().sum::<f64>() / tail.len() as f64
    }
}

pub fn calculate_omega_ratio(returns: &[f64], threshold: f64) -> f64 {
    if returns.is_empty() {
        return 0.0;
    }
    
    let gains: f64 = returns
        .iter()
        .filter(|&&r| r > threshold)
        .map(|&r| r - threshold)
        .sum();
    
    let losses: f64 = returns
        .iter()
        .filter(|&&r| r < threshold)
        .map(|&r| threshold - r)
        .sum();
    
    if losses == 0.0 {
        if gains > 0.0 {
            f64::INFINITY
        } else {
            0.0
        }
    } else {
        gains / losses
    }
}

pub fn calculate_calmar_ratio(
    equity_curve: &[EquityPoint],
    trading_days_per_year: f64,
) -> f64 {
    let annualized_return = calculate_annualized_return(equity_curve, trading_days_per_year);
    let (max_dd, _, _) = calculate_max_drawdown(equity_curve);
    
    if max_dd == 0.0 {
        if annualized_return > 0.0 {
            f64::INFINITY
        } else {
            0.0
        }
    } else {
        annualized_return / max_dd
    }
}

pub fn calculate_information_ratio(
    returns: &[f64],
    benchmark_returns: &[f64],
) -> f64 {
    if returns.is_empty() || benchmark_returns.is_empty() || returns.len() != benchmark_returns.len() {
        return 0.0;
    }
    
    let excess_returns: Vec<f64> = returns
        .iter()
        .zip(benchmark_returns.iter())
        .map(|(r, b)| r - b)
        .collect();
    
    let mean_excess = excess_returns.iter().sum::<f64>() / excess_returns.len() as f64;
    
    let tracking_error = {
        let variance = excess_returns
            .iter()
            .map(|&r| (r - mean_excess).powi(2))
            .sum::<f64>()
            / excess_returns.len() as f64;
        variance.sqrt()
    };
    
    if tracking_error == 0.0 {
        if mean_excess > 0.0 {
            f64::INFINITY
        } else {
            0.0
        }
    } else {
        mean_excess / tracking_error
    }
}
