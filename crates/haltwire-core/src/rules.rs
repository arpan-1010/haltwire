#[derive(Debug, Default, Clone)]
pub struct Features {
    pub outflow_bps: u32,
    pub reentry_depth: u32,
    pub price_move_bps: u32,
    pub operator_withdrawal: bool,
    pub limit_hit: bool,
    pub reverted: bool,
    pub window_outflow_bps: u32,
    /// The sender's transaction count. A weak proxy for account age. Not used by rules.
    pub sender_nonce: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Warning,
    Critical,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Warning => "warning",
            Severity::Critical => "critical",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Alert {
    pub rule: &'static str,
    pub severity: Severity,
}

const OUTFLOW_WARN_BPS: u32 = 900;
const OUTFLOW_CRITICAL_BPS: u32 = 2_000;
const OPERATOR_CRITICAL_BPS: u32 = 500;
const PRICE_MOVE_BPS: u32 = 1_000;
/// Reentrancy and price moves are legitimate on their own.
/// They become critical only when real value leaves the contract.
const VALUE_AT_RISK_BPS: u32 = 500;
/// Set from honest training data: twice the honest maximum, so depth or price alone is critical.
const REENTRY_CRITICAL_DEPTH: u32 = 5;
const PRICE_CRITICAL_BPS: u32 = 3500;
const WINDOW_WARN_BPS: u32 = 1_000;
const WINDOW_CRITICAL_BPS: u32 = 2_000;

pub fn evaluate(f: &Features) -> Vec<Alert> {
    use Severity::{Critical, Warning};
    let mut alerts = Vec::new();
    let mut add = |rule, severity: Severity| {
        // A reverted transaction moved nothing, so it is only an attempt.
        let severity = if f.reverted { Warning } else { severity };
        alerts.push(Alert { rule, severity });
    };
    let value_at_risk = f.outflow_bps >= VALUE_AT_RISK_BPS;

    if f.reentry_depth >= 2 {
        let extreme = f.reentry_depth >= REENTRY_CRITICAL_DEPTH;
        add("reentrancy", if value_at_risk || extreme { Critical } else { Warning });
    }
    if f.outflow_bps >= OUTFLOW_CRITICAL_BPS {
        add("large_outflow", Critical);
    } else if f.outflow_bps >= OUTFLOW_WARN_BPS {
        add("large_outflow", Warning);
    }
    if f.price_move_bps >= PRICE_MOVE_BPS {
        let extreme = f.price_move_bps >= PRICE_CRITICAL_BPS;
        add("price_move", if value_at_risk || extreme { Critical } else { Warning });
    }
    if f.operator_withdrawal && f.outflow_bps >= OPERATOR_CRITICAL_BPS {
        add("operator_withdrawal", Critical);
    }
    // Only when earlier transactions in the window add to this one, so a single big
    // transaction does not raise a second alert.
    if f.outflow_bps > 0 && f.window_outflow_bps >= WINDOW_WARN_BPS && f.window_outflow_bps > f.outflow_bps {
        add("window_outflow", if f.window_outflow_bps >= WINDOW_CRITICAL_BPS { Critical } else { Warning });
    }
    if f.limit_hit {
        add("limit_hit", Warning);
    }
    alerts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_activity_is_quiet() {
        let f = Features { outflow_bps: 100, reentry_depth: 1, ..Default::default() };
        assert!(evaluate(&f).is_empty());
    }

    #[test]
    fn reentrancy_with_outflow_is_critical() {
        let f = Features { reentry_depth: 2, outflow_bps: 10_000, ..Default::default() };
        let alerts = evaluate(&f);
        assert!(alerts.contains(&Alert { rule: "reentrancy", severity: Severity::Critical }));
    }

    #[test]
    fn honest_reentrancy_only_warns() {
        let f = Features { reentry_depth: 2, outflow_bps: 10, ..Default::default() };
        assert_eq!(evaluate(&f), vec![Alert { rule: "reentrancy", severity: Severity::Warning }]);
    }

    #[test]
    fn price_move_needs_real_outflow_to_be_critical() {
        let mut f = Features { price_move_bps: 1_500, outflow_bps: 100, ..Default::default() };
        assert_eq!(evaluate(&f)[0].severity, Severity::Warning);
        f.outflow_bps = 600;
        assert_eq!(evaluate(&f)[0].severity, Severity::Critical);
    }

    #[test]
    fn reverted_attempts_only_warn() {
        let f = Features { reentry_depth: 2, limit_hit: true, reverted: true, ..Default::default() };
        assert!(evaluate(&f).iter().all(|a| a.severity == Severity::Warning));
    }

    #[test]
    fn operator_withdrawal_is_critical_above_threshold() {
        let f = Features { operator_withdrawal: true, outflow_bps: 500, ..Default::default() };
        assert_eq!(evaluate(&f), vec![Alert { rule: "operator_withdrawal", severity: Severity::Critical }]);
    }

    #[test]
    fn slow_drain_is_critical_far_above_honest_levels() {
        let f = Features { window_outflow_bps: 2_200, outflow_bps: 100, ..Default::default() };
        assert_eq!(evaluate(&f), vec![Alert { rule: "window_outflow", severity: Severity::Critical }]);
    }

    #[test]
    fn slow_drain_warns_between_the_two_levels() {
        let f = Features { window_outflow_bps: 1_200, outflow_bps: 100, ..Default::default() };
        assert_eq!(evaluate(&f), vec![Alert { rule: "window_outflow", severity: Severity::Warning }]);
    }

    #[test]
    fn honest_level_window_raises_nothing() {
        let f = Features { window_outflow_bps: 800, outflow_bps: 100, ..Default::default() };
        assert!(evaluate(&f).is_empty());
    }

    #[test]
    fn a_transaction_that_takes_nothing_out_raises_no_window_alert() {
        let f = Features { window_outflow_bps: 1_500, outflow_bps: 0, ..Default::default() };
        assert!(!evaluate(&f).iter().any(|a| a.rule == "window_outflow"));
    }

    #[test]
    fn a_single_big_transaction_does_not_raise_the_window_rule() {
        let f = Features { window_outflow_bps: 1_500, outflow_bps: 1_500, ..Default::default() };
        assert!(!evaluate(&f).iter().any(|a| a.rule == "window_outflow"));
    }

    #[test]
    fn extreme_depth_is_critical_without_outflow() {
        let f = Features { reentry_depth: 12, outflow_bps: 10, ..Default::default() };
        assert_eq!(evaluate(&f), vec![Alert { rule: "reentrancy", severity: Severity::Critical }]);
    }

    #[test]
    fn moderate_depth_without_outflow_still_warns() {
        let f = Features { reentry_depth: 4, outflow_bps: 10, ..Default::default() };
        assert_eq!(evaluate(&f), vec![Alert { rule: "reentrancy", severity: Severity::Warning }]);
    }

    #[test]
    fn extreme_price_move_is_critical_without_outflow() {
        let f = Features { price_move_bps: 100_000, outflow_bps: 10, ..Default::default() };
        assert_eq!(evaluate(&f), vec![Alert { rule: "price_move", severity: Severity::Critical }]);
    }
}