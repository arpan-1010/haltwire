use haltwire_core::rules::{Alert, Features};
use rusqlite::{params, Connection, OptionalExtension};

pub struct Record {
    pub tx_hash: String,
    pub target: String,
    pub features: Features,
    pub alerts: Vec<Alert>,
}

pub struct Store {
    conn: Connection,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS blocks (number INTEGER PRIMARY KEY, hash TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS observations (
    block_number INTEGER NOT NULL, tx_hash TEXT NOT NULL, target TEXT NOT NULL,
    outflow_bps INTEGER, reentry_depth INTEGER, price_move_bps INTEGER,
    operator_withdrawal INTEGER, limit_hit INTEGER, reverted INTEGER,
    PRIMARY KEY (tx_hash, target));
CREATE TABLE IF NOT EXISTS alerts (
    block_number INTEGER NOT NULL, tx_hash TEXT NOT NULL, target TEXT NOT NULL,
    rule TEXT NOT NULL, severity TEXT NOT NULL, block_time INTEGER NOT NULL,
    detected_at INTEGER NOT NULL DEFAULT (CAST(strftime('%s','now') AS INTEGER)),
    PRIMARY KEY (tx_hash, target, rule));
";

impl Store {
    pub fn open(path: &str) -> rusqlite::Result<Self> {
        Self::init(Connection::open(path)?)
    }

    fn init(conn: Connection) -> rusqlite::Result<Self> {
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn })
    }

    pub fn last_block(&self) -> rusqlite::Result<Option<u64>> {
        let n: Option<i64> =
            self.conn.query_row("SELECT MAX(number) FROM blocks", [], |r| r.get(0))?;
        Ok(n.map(|n| n as u64))
    }

    pub fn block_hash(&self, number: u64) -> rusqlite::Result<Option<String>> {
        self.conn
            .query_row("SELECT hash FROM blocks WHERE number = ?1", [number as i64], |r| r.get(0))
            .optional()
    }

    pub fn save_block(&mut self, number: u64, hash: &str, time: u64, records: &[Record]) -> rusqlite::Result<()> {
        let n = number as i64;
        let tx = self.conn.transaction()?;
        tx.execute("INSERT OR REPLACE INTO blocks VALUES (?1, ?2)", params![n, hash])?;
        for r in records {
            let f = &r.features;
            tx.execute(
                "INSERT OR REPLACE INTO observations VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![n, r.tx_hash, r.target, f.outflow_bps, f.reentry_depth,
                        f.price_move_bps, f.operator_withdrawal, f.limit_hit, f.reverted],
            )?;
            for a in &r.alerts {
                tx.execute(
                    "INSERT OR REPLACE INTO alerts
                     (block_number, tx_hash, target, rule, severity, block_time)
                     VALUES (?1,?2,?3,?4,?5,?6)",
                    params![n, r.tx_hash, r.target, a.rule, a.severity.as_str(), time as i64],
                )?;
            }
        }
        tx.commit()
    }

    /// Removes this block and everything after it (chain reorganisation).
    pub fn rollback_from(&mut self, number: u64) -> rusqlite::Result<()> {
        let n = number as i64;
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM alerts WHERE block_number >= ?1", [n])?;
        tx.execute("DELETE FROM observations WHERE block_number >= ?1", [n])?;
        tx.execute("DELETE FROM blocks WHERE number >= ?1", [n])?;
        tx.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::init(Connection::open_in_memory().unwrap()).unwrap()
    }

    #[test]
    fn empty_store_has_no_blocks() {
        assert_eq!(store().last_block().unwrap(), None);
    }

    #[test]
    fn rollback_removes_later_blocks() {
        let mut s = store();
        s.save_block(1, "a", 0, &[]).unwrap();
        s.save_block(2, "b", 0, &[]).unwrap();
        s.rollback_from(2).unwrap();
        assert_eq!(s.last_block().unwrap(), Some(1));
        assert_eq!(s.block_hash(2).unwrap(), None);
    }
}