use haltwire_core::rules::{Alert, Features, Severity};
use haltwire_ml::{Model, DIMS};

pub fn load(path: &str) -> anyhow::Result<Model> {
    let text = std::fs::read_to_string(path).map_err(|e| anyhow::anyhow!("cannot read model {path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| anyhow::anyhow!("model {path} is not valid: {e}"))
}

/// Same feature order the model was trained with: see haltwire-ml.
pub fn sample(f: &Features) -> [f64; DIMS] {
    [
        f64::from(f.outflow_bps),
        f64::from(f.reentry_depth),
        f64::from(f.price_move_bps),
        f64::from(u8::from(f.operator_withdrawal)),
        f64::from(f.window_outflow_bps),
        f.sender_nonce as f64,
    ]
}

/// A warning when the model finds the transaction unusual. Never critical, so it cannot cause a pause.
pub fn anomaly(model: &Model, f: &Features) -> Option<Alert> {
    if f.reverted {
        return None;
    }
    (model.forest.score(&sample(f)) > model.threshold)
        .then_some(Alert { rule: "model_anomaly", severity: Severity::Warning })
}

#[cfg(test)]
mod tests {
    use super::*;
    use haltwire_ml::Forest;

    fn typical() -> Features {
        Features { outflow_bps: 10, reentry_depth: 1, window_outflow_bps: 5, ..Default::default() }
    }

    fn extreme() -> Features {
        Features { outflow_bps: 9_000, reentry_depth: 1, window_outflow_bps: 5, ..Default::default() }
    }

    fn model() -> Model {
        let data: Vec<[f64; DIMS]> =
            (0..200).map(|i| [(i % 20) as f64, 1.0, 0.0, 0.0, (i % 10) as f64, 0.0]).collect();
        let forest = Forest::fit(&data, 1);
        let threshold = (forest.score(&sample(&typical())) + forest.score(&sample(&extreme()))) / 2.0;
        Model { forest, threshold }
    }

    #[test]
    fn unusual_transaction_gets_a_warning_never_a_critical() {
        assert_eq!(
            anomaly(&model(), &extreme()),
            Some(Alert { rule: "model_anomaly", severity: Severity::Warning })
        );
    }

    #[test]
    fn typical_transaction_is_quiet() {
        assert_eq!(anomaly(&model(), &typical()), None);
    }

    #[test]
    fn reverted_transaction_is_not_scored() {
        let f = Features { reverted: true, ..extreme() };
        assert_eq!(anomaly(&model(), &f), None);
    }
}