use haltwire_core::rules::{Alert, Features};
use rusqlite::{params, Connection, OptionalExtension};
use haltwire_core::schema::SCHEMA;
use haltwire_core::primitives::U256;

pub struct Record {
    pub tx_hash: String,
    pub target: String,
    pub features: Features,
    pub alerts: Vec<Alert>,
    pub outflow_wei: String,
    pub inflow_wei: String,
}

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &str) -> rusqlite::Result<Self> {
        Self::init(Connection::open(path)?)
    }

    fn init(conn: Connection) -> rusqlite::Result<Self> {
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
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
                "INSERT OR REPLACE INTO observations
                 (block_number, tx_hash, target, outflow_bps, reentry_depth, price_move_bps,
                  operator_withdrawal, limit_hit, reverted, window_outflow_bps, sender_nonce,
                  block_time, outflow_wei, inflow_wei)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
                params![n, r.tx_hash, r.target, f.outflow_bps, f.reentry_depth, f.price_move_bps,
                        f.operator_withdrawal, f.limit_hit, f.reverted, f.window_outflow_bps,
                        f.sender_nonce as i64, time as i64, r.outflow_wei, r.inflow_wei],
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

    pub fn beat(&self, now: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO heartbeat VALUES ('watcher', ?1)
             ON CONFLICT(name) DO UPDATE SET at = excluded.at",
            [now],
        )?;
        Ok(())
    }

    /// Summed (outflow, inflow) of earlier blocks for one target since a block time.
    pub fn window_flows(&self, target: &str, since: u64, before_block: u64) -> rusqlite::Result<(U256, U256)> {
        let mut stmt = self.conn.prepare(
            "SELECT outflow_wei, inflow_wei FROM observations
             WHERE target = ?1 AND block_time >= ?2 AND block_number < ?3 AND reverted = 0",
        )?;
        let rows = stmt.query_map(params![target, since as i64, before_block as i64], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        let (mut out, mut inn) = (U256::ZERO, U256::ZERO);
        for row in rows {
            let (o, i) = row?;
            out = out.saturating_add(U256::from_str_radix(&o, 10).unwrap_or_default());
            inn = inn.saturating_add(U256::from_str_radix(&i, 10).unwrap_or_default());
        }
        Ok((out, inn))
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

    #[test]
    fn beat_overwrites_the_previous_heartbeat() {
        let s = store();
        s.beat(10).unwrap();
        s.beat(20).unwrap();
        let at: i64 = s.conn.query_row("SELECT at FROM heartbeat WHERE name = 'watcher'", [], |r| r.get(0)).unwrap();
        assert_eq!(at, 20);
    }

    #[test]
    fn window_flows_use_recent_earlier_blocks_only() {
        let mut s = store();
        let rec = |hash: &str, out: u64, inn: u64| Record {
            tx_hash: hash.into(),
            target: "t".into(),
            features: Features::default(),
            alerts: vec![],
            outflow_wei: out.to_string(),
            inflow_wei: inn.to_string(),
        };
        s.save_block(1, "a", 100, &[rec("x", 10, 1)]).unwrap();
        s.save_block(2, "b", 5000, &[rec("y", 20, 2)]).unwrap();
        // Window starting at time 4000 sees only block 2.
        assert_eq!(s.window_flows("t", 4000, 3).unwrap(), (U256::from(20u64), U256::from(2u64)));
        // Reading "before block 2" excludes block 2 itself.
        assert_eq!(s.window_flows("t", 0, 2).unwrap().0, U256::from(10u64));
    }
}