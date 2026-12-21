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

#[derive(Debug, PartialEq)]
pub enum StaleChange {
    Unchanged,
    BecameStale,
    Recovered,
}

/// Alerts only when the state changes, so a dead watcher does not spam.
pub fn watcher_change(age_secs: i64, limit_secs: i64, was_stale: bool) -> StaleChange {
    match (age_secs > limit_secs, was_stale) {
        (true, false) => StaleChange::BecameStale,
        (false, true) => StaleChange::Recovered,
        _ => StaleChange::Unchanged,
    }
}

/// Where the cursor goes after a tick. A failed pause holds it back so the alert is retried.
pub fn next_cursor(newest: i64, earliest_failed_block: Option<i64>) -> i64 {
    match earliest_failed_block {
        Some(block) => block - 1,
        None => newest,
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

    #[test]
    fn alerts_once_when_watcher_goes_stale() {
        assert_eq!(watcher_change(30, 20, false), StaleChange::BecameStale);
        assert_eq!(watcher_change(40, 20, true), StaleChange::Unchanged);
    }

    #[test]
    fn announces_recovery() {
        assert_eq!(watcher_change(1, 20, true), StaleChange::Recovered);
    }

    #[test]
    fn healthy_watcher_is_quiet() {
        assert_eq!(watcher_change(5, 20, false), StaleChange::Unchanged);
    }

    #[test]
    fn cursor_advances_when_nothing_failed() {
        assert_eq!(next_cursor(20, None), 20);
    }

    #[test]
    fn cursor_stops_before_a_failed_block() {
        assert_eq!(next_cursor(20, Some(15)), 14);
    }
}