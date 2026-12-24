use std::{
    collections::{HashMap, VecDeque},
    sync::Mutex,
    time::{Duration, Instant},
};

/// The longest window any caller uses. Entries older than this are always safe to drop.
const LONGEST_WINDOW: Duration = Duration::from_secs(3600);
const PRUNE_ABOVE: usize = 10_000;

#[derive(Default)]
pub struct Limiter {
    hits: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl Limiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records one hit for `key`. Returns `Err(seconds_to_wait)` when `limit` hits already happened within `window`.
    pub fn check(&self, key: &str, limit: usize, window: Duration, now: Instant) -> Result<(), u64> {
        if limit == 0 {
            return Err(window.as_secs().max(1));
        }
        let mut map = self.hits.lock().unwrap();
        if map.len() > PRUNE_ABOVE {
            map.retain(|_, q| q.back().is_some_and(|t| now.duration_since(*t) < LONGEST_WINDOW));
        }
        let q = map.entry(key.to_string()).or_default();
        while let Some(&t) = q.front() {
            if now.duration_since(t) >= window {
                q.pop_front();
            } else {
                break;
            }
        }
        if q.len() >= limit {
            let waited = now.duration_since(q[0]);
            return Err((window.saturating_sub(waited)).as_secs() + 1);
        }
        q.push_back(now);
        Ok(())
    }
}

pub struct Limits {
    pub explain_per_min: usize,
    pub simulate_per_min: usize,
    pub explain_global_per_hour: usize,
    /// Read the client address from X-Forwarded-For. Only safe behind a proxy that sets it.
    pub trust_forwarded: bool,
}

impl Limits {
    pub fn from_env(var: impl Fn(&str) -> Option<String>) -> Self {
        let num = |k: &str, default: usize| var(k).and_then(|v| v.parse().ok()).unwrap_or(default);
        Limits {
            explain_per_min: num("RATE_EXPLAIN_PER_MIN", 10),
            simulate_per_min: num("RATE_SIMULATE_PER_MIN", 6),
            explain_global_per_hour: num("RATE_EXPLAIN_GLOBAL_PER_HOUR", 200),
            trust_forwarded: var("TRUST_FORWARDED").is_some_and(|v| v == "1"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: Duration = Duration::from_secs(60);

    #[test]
    fn allows_up_to_the_limit_then_blocks() {
        let l = Limiter::new();
        let t = Instant::now();
        for _ in 0..3 {
            assert!(l.check("a", 3, MIN, t).is_ok());
        }
        assert!(l.check("a", 3, MIN, t).is_err());
    }

    #[test]
    fn reports_how_long_to_wait() {
        let l = Limiter::new();
        let t = Instant::now();
        l.check("a", 1, MIN, t).unwrap();
        let wait = l.check("a", 1, MIN, t + Duration::from_secs(20)).unwrap_err();
        assert_eq!(wait, 41);
    }

    #[test]
    fn frees_up_after_the_window() {
        let l = Limiter::new();
        let t = Instant::now();
        l.check("a", 1, MIN, t).unwrap();
        assert!(l.check("a", 1, MIN, t + Duration::from_secs(30)).is_err());
        assert!(l.check("a", 1, MIN, t + MIN).is_ok());
    }

    #[test]
    fn keys_are_independent() {
        let l = Limiter::new();
        let t = Instant::now();
        l.check("a", 1, MIN, t).unwrap();
        assert!(l.check("b", 1, MIN, t).is_ok());
    }

    #[test]
    fn a_limit_of_zero_blocks_everything() {
        let l = Limiter::new();
        assert!(l.check("a", 0, MIN, Instant::now()).is_err());
    }
}