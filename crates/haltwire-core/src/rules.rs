#[derive(Debug, Default, Clone)]
pub struct Features {
    pub outflow_bps: u32,
    pub reentry_depth: u32,
    pub price_move_bps: u32,
    pub operator_withdrawal: bool,
    pub limit_hit: bool,
    pub reverted: bool,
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

pub fn evaluate(f: &Features) -> Vec<Alert> {
    use Severity::{Critical, Warning};
    let mut alerts = Vec::new();
    let mut add = |rule, severity: Severity| {
        // A reverted transaction moved nothing, so it is only an attempt.
        let severity = if f.reverted { Warning } else { severity };
        alerts.push(Alert { rule, severity });
    };

    if f.reentry_depth >= 2 {
        add("reentrancy", Critical);
    }
    if f.outflow_bps >= OUTFLOW_CRITICAL_BPS {
        add("large_outflow", Critical);
    } else if f.outflow_bps >= OUTFLOW_WARN_BPS {
        add("large_outflow", Warning);
    }
    if f.price_move_bps >= PRICE_MOVE_BPS {
        add("price_move", if f.outflow_bps > 0 { Critical } else { Warning });
    }
    if f.operator_withdrawal && f.outflow_bps >= OPERATOR_CRITICAL_BPS {
        add("operator_withdrawal", Critical);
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
    fn reentrancy_is_critical() {
        let f = Features { reentry_depth: 2, ..Default::default() };
        assert_eq!(evaluate(&f), vec![Alert { rule: "reentrancy", severity: Severity::Critical }]);
    }

    #[test]
    fn price_move_needs_outflow_to_be_critical() {
        let mut f = Features { price_move_bps: 5_000, ..Default::default() };
        assert_eq!(evaluate(&f)[0].severity, Severity::Warning);
        f.outflow_bps = 100;
        assert_eq!(evaluate(&f)[0].severity, Severity::Critical);
    }

    #[test]
    fn reverted_attempts_only_warn() {
        let f = Features { reentry_depth: 2, limit_hit: true, reverted: true, ..Default::default() };
        assert!(evaluate(&f).iter().all(|a| a.severity == Severity::Warning));
    }
}