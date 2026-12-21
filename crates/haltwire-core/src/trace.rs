use alloy_primitives::{keccak256, Address, Bytes, U256};
use serde::Deserialize;

/// One frame of the `callTracer` output.
#[derive(Debug, Clone, Deserialize)]
pub struct Frame {
    #[serde(rename = "type")]
    pub kind: String,
    pub from: Address,
    pub to: Option<Address>,
    pub value: Option<U256>,
    pub output: Option<Bytes>,
    pub error: Option<String>,
    #[serde(default)]
    pub calls: Vec<Frame>,
}

#[derive(Debug, Default, PartialEq)]
pub struct TraceStats {
    pub inflow: U256,
    pub outflow: U256,
    pub reentry_depth: u32,
    pub limit_hit: bool,
}

pub fn analyze(root: &Frame, target: Address) -> TraceStats {
    let selector = keccak256("OutflowLimitExceeded(uint256,uint256)");
    let mut stats = TraceStats::default();
    walk(root, target, 0, false, &selector[..4], &mut stats);
    stats
}

fn walk(f: &Frame, target: Address, depth: u32, failed: bool, selector: &[u8], stats: &mut TraceStats) {
    let failed = failed || f.error.is_some();
    let to_target = f.to == Some(target);
    let depth = depth + u32::from(f.kind == "CALL" && to_target);
    stats.reentry_depth = stats.reentry_depth.max(depth);

    // Failed frames move no value. DELEGATECALL values are not transfers.
    if !failed && (f.kind == "CALL" || f.kind == "SELFDESTRUCT") {
        let value = f.value.unwrap_or_default();
        if f.from == target && !to_target {
            stats.outflow = stats.outflow.saturating_add(value);
        }
        if to_target && f.from != target {
            stats.inflow = stats.inflow.saturating_add(value);
        }
    }

    if to_target && f.output.as_ref().is_some_and(|o| o.starts_with(selector)) {
        stats.limit_hit = true;
    }

    for call in &f.calls {
        walk(call, target, depth, failed, selector, stats);
    }
}

/// `part / whole` in basis points.
pub fn bps(part: U256, whole: U256) -> u32 {
    if whole.is_zero() {
        return 0;
    }
    (part.saturating_mul(U256::from(10_000u64)) / whole).saturating_to::<u32>()
}

pub fn deviation_bps(reference: U256, price: U256) -> u32 {
    let diff = if price > reference { price - reference } else { reference - price };
    bps(diff, reference)
}

/// Net outflow over a trailing window, in basis points of the balance at the window's start.
/// `balance` is the balance before this transaction. `prior_*` are the window's earlier flows.
pub fn window_bps(balance: U256, prior_out: U256, prior_in: U256, out: U256, inn: U256) -> u32 {
    let opening = balance.saturating_add(prior_out).saturating_sub(prior_in);
    let net = prior_out.saturating_add(out).saturating_sub(prior_in.saturating_add(inn));
    bps(net, opening)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    const VAULT: &str = "0x1111111111111111111111111111111111111111";
    const USER: &str = "0x2222222222222222222222222222222222222222";

    fn call(kind: &str, from: &str, to: &str, value: &str, calls: Vec<Value>) -> Value {
        json!({ "type": kind, "from": from, "to": to, "value": value, "calls": calls })
    }

    fn run(v: Value) -> TraceStats {
        let frame: Frame = serde_json::from_value(v).unwrap();
        analyze(&frame, VAULT.parse().unwrap())
    }

    #[test]
    fn counts_reentrancy_and_outflow() {
        let inner = call("CALL", USER, VAULT, "0x0", vec![call("CALL", VAULT, USER, "0x5", vec![])]);
        let send = call("CALL", VAULT, USER, "0x5", vec![inner]);
        let stats = run(call("CALL", USER, VAULT, "0x0", vec![send]));
        assert_eq!(stats.reentry_depth, 2);
        assert_eq!(stats.outflow, U256::from(10u64));
    }

    #[test]
    fn ignores_value_in_reverted_frames() {
        let mut root = call("CALL", USER, VAULT, "0x0", vec![call("CALL", VAULT, USER, "0x5", vec![])]);
        root["error"] = json!("execution reverted");
        assert_eq!(run(root).outflow, U256::ZERO);
    }

    #[test]
    fn ignores_delegatecall_value() {
        let stats = run(call("DELEGATECALL", VAULT, USER, "0x5", vec![]));
        assert_eq!(stats.outflow, U256::ZERO);
    }

    #[test]
    fn window_without_history_equals_the_single_transaction() {
        let w = window_bps(U256::from(100u64), U256::ZERO, U256::ZERO, U256::from(10u64), U256::ZERO);
        assert_eq!(w, 1000);
        assert_eq!(w, bps(U256::from(10u64), U256::from(100u64)));
    }

    #[test]
    fn window_accumulates_earlier_outflows() {
        // Opened at 100, 6 left earlier (balance now 94), this transaction takes 5 more.
        let w = window_bps(U256::from(94u64), U256::from(6u64), U256::ZERO, U256::from(5u64), U256::ZERO);
        assert_eq!(w, 1100);
    }

    #[test]
    fn window_inflows_offset_outflows() {
        let w = window_bps(U256::from(100u64), U256::from(10u64), U256::from(10u64), U256::ZERO, U256::ZERO);
        assert_eq!(w, 0);
    }
}