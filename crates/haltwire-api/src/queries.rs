use rusqlite::{params, Connection};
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
}