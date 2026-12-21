pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS blocks (number INTEGER PRIMARY KEY, hash TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS observations (
    block_number INTEGER NOT NULL, tx_hash TEXT NOT NULL, target TEXT NOT NULL,
    outflow_bps INTEGER, reentry_depth INTEGER, price_move_bps INTEGER,
    operator_withdrawal INTEGER, limit_hit INTEGER, reverted INTEGER,
    window_outflow_bps INTEGER NOT NULL DEFAULT 0,
    sender_nonce INTEGER NOT NULL DEFAULT 0,
    block_time INTEGER NOT NULL DEFAULT 0,
    outflow_wei TEXT NOT NULL DEFAULT '0',
    inflow_wei TEXT NOT NULL DEFAULT '0',
    PRIMARY KEY (tx_hash, target));
CREATE TABLE IF NOT EXISTS alerts (
    block_number INTEGER NOT NULL, tx_hash TEXT NOT NULL, target TEXT NOT NULL,
    rule TEXT NOT NULL, severity TEXT NOT NULL, block_time INTEGER NOT NULL,
    detected_at INTEGER NOT NULL DEFAULT (CAST(strftime('%s','now') AS INTEGER)),
    PRIMARY KEY (tx_hash, target, rule));
CREATE INDEX IF NOT EXISTS alerts_by_block ON alerts (block_number);
CREATE TABLE IF NOT EXISTS heartbeat (name TEXT PRIMARY KEY, at INTEGER NOT NULL);
";