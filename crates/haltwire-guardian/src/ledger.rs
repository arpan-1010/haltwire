use rusqlite::{Connection, OptionalExtension};

pub struct Action<'a> {
    pub at: i64,
    pub target: &'a str,
    pub tx_hash: &'a str,
    pub rules: &'a str,
    pub outcome: &'a str,
    pub pause_tx: Option<&'a str>,
    pub block_time: i64,
}

/// The guardian's own database: a cursor and an audit log of every decision.
pub struct Ledger {
    conn: Connection,
}

impl Ledger {
    pub fn open(path: &str) -> rusqlite::Result<Self> {
        Self::init(Connection::open(path)?)
    }

    fn init(conn: Connection) -> rusqlite::Result<Self> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS state (key TEXT PRIMARY KEY, value INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS actions (
                 id INTEGER PRIMARY KEY, at INTEGER NOT NULL, target TEXT NOT NULL,
                 tx_hash TEXT NOT NULL, rules TEXT NOT NULL, outcome TEXT NOT NULL,
                 pause_tx TEXT, block_time INTEGER NOT NULL);",
        )?;
        Ok(Self { conn })
    }

    pub fn cursor(&self) -> rusqlite::Result<Option<i64>> {
        self.conn
            .query_row("SELECT value FROM state WHERE key = 'cursor'", [], |r| r.get(0))
            .optional()
    }

    pub fn set_cursor(&self, block: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO state VALUES ('cursor', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [block],
        )?;
        Ok(())
    }

    /// Pause attempts (successful or failed) since a unix timestamp.
    pub fn actions_since(&self, timestamp: i64) -> rusqlite::Result<u32> {
        self.conn.query_row(
            "SELECT COUNT(*) FROM actions WHERE at >= ?1 AND outcome IN ('paused', 'failed')",
            [timestamp],
            |r| r.get(0),
        )
    }

    pub fn record(&self, a: &Action) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO actions (at, target, tx_hash, rules, outcome, pause_tx, block_time)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![a.at, a.target, a.tx_hash, a.rules, a.outcome, a.pause_tx, a.block_time],
        )?;
        Ok(())
    }

    pub fn beat(&self, now: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO state VALUES ('heartbeat', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [now],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ledger() -> Ledger {
        Ledger::init(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn action(at: i64, outcome: &'static str) -> Action<'static> {
        Action { at, target: "t", tx_hash: "h", rules: "r", outcome, pause_tx: None, block_time: 0 }
    }

    #[test]
    fn cursor_round_trips() {
        let l = ledger();
        assert_eq!(l.cursor().unwrap(), None);
        l.set_cursor(5).unwrap();
        l.set_cursor(9).unwrap();
        assert_eq!(l.cursor().unwrap(), Some(9));
    }

    #[test]
    fn counts_only_pause_attempts_in_window() {
        let l = ledger();
        l.record(&action(100, "paused")).unwrap();
        l.record(&action(200, "failed")).unwrap();
        l.record(&action(300, "already paused")).unwrap();
        l.record(&action(50, "paused")).unwrap();
        assert_eq!(l.actions_since(100).unwrap(), 2);
    }

    #[test]
    fn beat_is_stored() {
        let l = ledger();
        l.beat(42).unwrap();
        let v: i64 = l.conn.query_row("SELECT value FROM state WHERE key = 'heartbeat'", [], |r| r.get(0)).unwrap();
        assert_eq!(v, 42);
    }
}