#[derive(Debug, PartialEq)]
pub enum Decision {
    Pause,
    Skip(&'static str),
}

/// Pure decision logic. No I/O, so every branch is testable.
pub fn decide(
    severity: &str,
    protected: bool,
    paused: bool,
    armed: bool,
    actions_today: u32,
    daily_limit: u32,
) -> Decision {
    if severity != "critical" {
        Decision::Skip("not critical")
    } else if !protected {
        Decision::Skip("target not protected")
    } else if paused {
        Decision::Skip("already paused")
    } else if !armed {
        Decision::Skip("guardian disarmed")
    } else if actions_today >= daily_limit {
        Decision::Skip("daily limit reached")
    } else {
        Decision::Pause
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pauses_critical_on_protected_contract() {
        assert_eq!(decide("critical", true, false, true, 0, 3), Decision::Pause);
    }

    #[test]
    fn ignores_warnings() {
        assert_eq!(decide("warning", true, false, true, 0, 3), Decision::Skip("not critical"));
    }

    #[test]
    fn ignores_unprotected_contracts() {
        assert_eq!(decide("critical", false, false, true, 0, 3), Decision::Skip("target not protected"));
    }

    #[test]
    fn skips_when_paused_or_disarmed() {
        assert_eq!(decide("critical", true, true, true, 0, 3), Decision::Skip("already paused"));
        assert_eq!(decide("critical", true, false, false, 0, 3), Decision::Skip("guardian disarmed"));
    }

    #[test]
    fn stops_at_daily_limit() {
        assert_eq!(decide("critical", true, false, true, 3, 3), Decision::Skip("daily limit reached"));
        assert_eq!(decide("critical", true, false, true, 2, 3), Decision::Pause);
    }
}