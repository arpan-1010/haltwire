use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct AlertRow {
    pub block_number: i64,
    pub tx_hash: String,
    pub target: String,
    pub rule: String,
    pub severity: String,
    pub block_time: i64,
    pub detected_at: i64,
}

#[derive(Debug, Serialize)]
pub struct Stats {
    pub last_block: Option<i64>,
    pub transactions: i64,
    pub critical: i64,
    pub warning: i64,
    pub avg_delay_seconds: Option<f64>,
}

pub fn alerts(conn: &Connection, severity: Option<&str>, limit: u32) -> rusqlite::Result<Vec<AlertRow>> {
    let mut stmt = conn.prepare(
        "SELECT block_number, tx_hash, target, rule, severity, block_time, detected_at
         FROM alerts WHERE (?1 IS NULL OR severity = ?1)
         ORDER BY block_number DESC, tx_hash, rule LIMIT ?2",
    )?;
    let rows = stmt
        .query_map(params![severity, limit], |r| {
            Ok(AlertRow {
                block_number: r.get(0)?,
                tx_hash: r.get(1)?,
                target: r.get(2)?,
                rule: r.get(3)?,
                severity: r.get(4)?,
                block_time: r.get(5)?,
                detected_at: r.get(6)?,
            })
        })?
        .collect();
    rows
}

pub fn stats(conn: &Connection) -> rusqlite::Result<Stats> {
    conn.query_row(
        "SELECT (SELECT MAX(number) FROM blocks),
                (SELECT COUNT(DISTINCT tx_hash) FROM observations),
                (SELECT COUNT(*) FROM alerts WHERE severity = 'critical'),
                (SELECT COUNT(*) FROM alerts WHERE severity = 'warning'),
                (SELECT AVG(detected_at - block_time) FROM alerts)",
        [],
        |r| {
            Ok(Stats {
                last_block: r.get(0)?,
                transactions: r.get(1)?,
                critical: r.get(2)?,
                warning: r.get(3)?,
                avg_delay_seconds: r.get(4)?,
            })
        },
    )
}

#[derive(Debug, Clone)]
pub struct Facts {
    pub block: i64,
    pub outflow_bps: i64,
    pub reentry_depth: i64,
    pub price_move_bps: i64,
    pub window_outflow_bps: i64,
    pub operator_withdrawal: bool,
    pub limit_hit: bool,
    pub reverted: bool,
    /// (rule, severity)
    pub rules: Vec<(String, String)>,
}

pub fn facts(conn: &Connection, tx_hash: &str, target: &str) -> rusqlite::Result<Option<Facts>> {
    let found = conn
        .query_row(
            "SELECT block_number, outflow_bps, reentry_depth, price_move_bps,
                    operator_withdrawal, limit_hit, reverted, window_outflow_bps
             FROM observations WHERE tx_hash = ?1 AND target = ?2",
            params![tx_hash, target],
            |r| {
                Ok(Facts {
                    block: r.get(0)?,
                    outflow_bps: r.get(1)?,
                    reentry_depth: r.get(2)?,
                    price_move_bps: r.get(3)?,
                    operator_withdrawal: r.get(4)?,
                    limit_hit: r.get(5)?,
                    reverted: r.get(6)?,
                    window_outflow_bps: r.get(7)?,
                    rules: Vec::new(),
                })
            },
        )
        .optional()?;
    let Some(mut facts) = found else { return Ok(None) };

    let mut stmt = conn
        .prepare("SELECT rule, severity FROM alerts WHERE tx_hash = ?1 AND target = ?2 ORDER BY rule")?;
    facts.rules = stmt
        .query_map(params![tx_hash, target], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Some(facts))
}

pub fn watcher_beat(conn: &Connection) -> rusqlite::Result<Option<i64>> {
    conn.query_row("SELECT at FROM heartbeat WHERE name = 'watcher'", [], |r| r.get(0)).optional()
}

pub fn guardian_beat(conn: &Connection) -> rusqlite::Result<Option<i64>> {
    conn.query_row("SELECT value FROM state WHERE key = 'heartbeat'", [], |r| r.get(0)).optional()
}

#[derive(Debug, Serialize)]
pub struct ActionRow {
    pub at: i64,
    pub target: String,
    pub tx_hash: String,
    pub rules: String,
    pub outcome: String,
    pub pause_tx: Option<String>,
    pub block_time: i64,
}

/// Guardian actions, newest first. Reads the guardian's own database.
pub fn actions(conn: &Connection, limit: u32) -> rusqlite::Result<Vec<ActionRow>> {
    let mut stmt = conn.prepare(
        "SELECT at, target, tx_hash, rules, outcome, pause_tx, block_time
         FROM actions ORDER BY id DESC LIMIT ?1",
    )?;
    let rows = stmt
        .query_map(params![limit], |r| {
            Ok(ActionRow {
                at: r.get(0)?,
                target: r.get(1)?,
                tx_hash: r.get(2)?,
                rules: r.get(3)?,
                outcome: r.get(4)?,
                pause_tx: r.get(5)?,
                block_time: r.get(6)?,
            })
        })?
        .collect();
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use haltwire_core::schema::SCHEMA;

    fn db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        conn.execute_batch(
            "INSERT INTO alerts VALUES (1, 'a', 't', 'reentrancy', 'critical', 10, 11);
             INSERT INTO alerts VALUES (2, 'b', 't', 'limit_hit', 'warning', 20, 23);",
        )
        .unwrap();
        conn
    }

    #[test]
    fn filters_by_severity_newest_first() {
        let conn = db();
        assert_eq!(alerts(&conn, None, 10).unwrap()[0].tx_hash, "b");
        let critical = alerts(&conn, Some("critical"), 10).unwrap();
        assert_eq!(critical.len(), 1);
        assert_eq!(critical[0].tx_hash, "a");
    }

    #[test]
    fn computes_stats() {
        let s = stats(&db()).unwrap();
        assert_eq!((s.critical, s.warning), (1, 1));
        assert_eq!(s.avg_delay_seconds, Some(2.0));
    }

    #[test]
    fn loads_facts_for_one_incident() {
        let conn = db();
        conn.execute_batch(
            "INSERT INTO observations
             (block_number, tx_hash, target, outflow_bps, reentry_depth, price_move_bps,
              operator_withdrawal, limit_hit, reverted)
             VALUES (1, 'a', 't', 10000, 11, 0, 0, 0, 0);",
        )
        .unwrap();
        let f = facts(&conn, "a", "t").unwrap().unwrap();
        assert_eq!((f.outflow_bps, f.reentry_depth), (10000, 11));
        assert_eq!(f.rules, vec![("reentrancy".to_string(), "critical".to_string())]);
        assert!(facts(&conn, "zzz", "t").unwrap().is_none());
    }

    #[test]
    fn reads_watcher_heartbeat() {
        let conn = db();
        assert_eq!(watcher_beat(&conn).unwrap(), None);
        conn.execute_batch("INSERT INTO heartbeat VALUES ('watcher', 99);").unwrap();
        assert_eq!(watcher_beat(&conn).unwrap(), Some(99));
    }

    #[test]
    fn reads_guardian_heartbeat() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE state (key TEXT PRIMARY KEY, value INTEGER);").unwrap();
        assert_eq!(guardian_beat(&conn).unwrap(), None);
        conn.execute_batch("INSERT INTO state VALUES ('heartbeat', 7);").unwrap();
        assert_eq!(guardian_beat(&conn).unwrap(), Some(7));
    }

    #[test]
    fn reads_guardian_actions_newest_first() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE actions (id INTEGER PRIMARY KEY, at INTEGER NOT NULL, target TEXT NOT NULL,
                 tx_hash TEXT NOT NULL, rules TEXT NOT NULL, outcome TEXT NOT NULL,
                 pause_tx TEXT, block_time INTEGER NOT NULL);
             INSERT INTO actions (at, target, tx_hash, rules, outcome, pause_tx, block_time)
               VALUES (10, 't', 'a', 'reentrancy', 'failed', NULL, 9);
             INSERT INTO actions (at, target, tx_hash, rules, outcome, pause_tx, block_time)
               VALUES (20, 't', 'a', 'reentrancy', 'paused', '0xpause', 9);",
        )
        .unwrap();
        let rows = actions(&conn, 10).unwrap();
        assert_eq!(rows[0].outcome, "paused");
        assert_eq!(rows[0].pause_tx.as_deref(), Some("0xpause"));
        assert_eq!(rows[1].outcome, "failed");
    }
}