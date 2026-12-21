mod ledger;
mod notify;
mod policy;

use std::{
    collections::BTreeMap,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use alloy::{
    network::ReceiptResponse,
    primitives::Address,
    providers::ProviderBuilder,
    signers::local::PrivateKeySigner,
    sol,
};
use anyhow::{anyhow, Context, Result};
use ledger::{Action, Ledger};
use policy::{decide, next_cursor, watcher_change, Decision, StaleChange};
use rusqlite::{Connection, OpenFlags, OptionalExtension};

sol! {
    #[sol(rpc)]
    interface IGuarded {
        function pause() external;
        function paused() external view returns (bool);
        function guardianArmed() external view returns (bool);
    }
}

struct Config {
    rpc_url: String,
    db_path: String,
    ledger_path: String,
    key: String,
    protected: Vec<Address>,
    daily_limit: u32,
    webhook: Option<String>,
    stale_secs: i64,
}

impl Config {
    fn from_env() -> Result<Self> {
        let var = |k: &str| std::env::var(k).ok();
        Ok(Self {
            rpc_url: var("RPC_URL").unwrap_or_else(|| "http://127.0.0.1:8545".into()),
            db_path: var("DB_PATH").unwrap_or_else(|| "haltwire.db".into()),
            ledger_path: var("GUARDIAN_DB").unwrap_or_else(|| "guardian.db".into()),
            key: var("GUARDIAN_PRIVATE_KEY").context("set GUARDIAN_PRIVATE_KEY")?,
            protected: var("PROTECTED")
                .context("set PROTECTED to a comma-separated address list")?
                .split(',')
                .map(|s| s.trim().parse::<Address>())
                .collect::<Result<_, _>>()?,
            daily_limit: var("GUARDIAN_DAILY_LIMIT").map(|s| s.parse()).transpose()?.unwrap_or(3),
            webhook: var("DISCORD_WEBHOOK_URL"),
            stale_secs: var("WATCHER_STALE_SECS").map(|s| s.parse()).transpose()?.unwrap_or(20),
        })
    }
}

struct Alert {
    block: i64,
    tx_hash: String,
    target: String,
    rule: String,
    block_time: i64,
}

fn critical_alerts(conn: &Connection, after: i64) -> rusqlite::Result<Vec<Alert>> {
    let mut stmt = conn.prepare(
        "SELECT block_number, tx_hash, target, rule, block_time FROM alerts
         WHERE severity = 'critical' AND block_number > ?1
         ORDER BY block_number, tx_hash, rule",
    )?;
    let rows = stmt
        .query_map([after], |r| {
            Ok(Alert {
                block: r.get(0)?,
                tx_hash: r.get(1)?,
                target: r.get(2)?,
                rule: r.get(3)?,
                block_time: r.get(4)?,
            })
        })?
        .collect();
    rows
}

fn unix_now() -> Result<i64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64)
}

#[tokio::main]
async fn main() -> Result<()> {
    let config = Config::from_env()?;
    let signer: PrivateKeySigner = config.key.parse().context("invalid GUARDIAN_PRIVATE_KEY")?;
    let guardian = signer.address();
    let provider = ProviderBuilder::new().wallet(signer).connect_http(config.rpc_url.parse()?);
    let ledger = Ledger::open(&config.ledger_path)?;
    let http = reqwest::Client::new();

    println!(
        "guardian {guardian} protecting {} contract(s), limit {}/day, discord {}",
        config.protected.len(),
        config.daily_limit,
        if config.webhook.is_some() { "on" } else { "off" },
    );

    let mut watcher_stale = false;
    loop {
        if let Err(e) = ledger.beat(unix_now()?) {
            eprintln!("heartbeat failed: {e}");
        }
        if let Err(e) = check_watcher(&config, &http, &mut watcher_stale).await {
            eprintln!("watcher check failed: {e:#}");
        }
        match tick(&config, &provider, guardian, &ledger, &http).await {
            Ok(true) => tokio::time::sleep(Duration::from_secs(5)).await, // a pause failed: wait, then retry
            Ok(false) => {}
            Err(e) => eprintln!("guardian error, will retry: {e:#}"),
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

async fn tick<P: alloy::providers::Provider>(
    config: &Config,
    provider: &P,
    guardian: Address,
    ledger: &Ledger,
    http: &reqwest::Client,
) -> Result<bool> {
    let source = Connection::open_with_flags(&config.db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let head: Option<i64> = source.query_row("SELECT MAX(number) FROM blocks", [], |r| r.get(0))?;
    let Some(head) = head else { return Ok(false) };

    // First run starts from now, so old alerts never trigger a pause.
    let cursor = match ledger.cursor()? {
        Some(c) => c.min(head), // a reorg can shorten the chain
        None => head,
    };

    let alerts = critical_alerts(&source, cursor)?;
    let mut groups: BTreeMap<String, Vec<Alert>> = BTreeMap::new();
    let mut newest = head.max(cursor);
    let mut earliest_failed: Option<i64> = None;
    for alert in alerts {
        newest = newest.max(alert.block);
        groups.entry(alert.target.clone()).or_default().push(alert);
    }

    for (target_text, group) in &groups {
        let target: Address = target_text.parse()?;
        let protected = config.protected.contains(&target);
        let contract = IGuarded::new(target, provider);

        // A failed read returns early, so the cursor stays and the next tick retries.
        let (paused, armed) = if protected {
            (contract.paused().call().await?, contract.guardianArmed().call().await?)
        } else {
            (false, false)
        };
        let now = unix_now()?;
        let used = ledger.actions_since(now - now % 86_400)?;

        let (outcome, pause_tx): (String, Option<String>) =
            match decide("critical", protected, paused, armed, used, config.daily_limit) {
                Decision::Skip(why) => (why.to_string(), None),
                Decision::Pause => {
                    let mut result: Result<String> = Err(anyhow!("not attempted"));
                    for attempt in 1..=3 {
                        result = match tokio::time::timeout(Duration::from_secs(30), async {
                            // Ask the chain for the nonce, so earlier failed sends cannot leave a gap.
                            let nonce = provider.get_transaction_count(guardian).pending().await?;
                            let receipt = contract.pause().nonce(nonce).send().await?.get_receipt().await?;
                            anyhow::ensure!(receipt.status(), "pause reverted");
                            Ok::<String, anyhow::Error>(receipt.transaction_hash.to_string())
                        })
                        .await
                        {
                            Ok(r) => r,
                            Err(_) => Err(anyhow!("pause timed out after 30s")),
                        };
                        if result.is_ok() || attempt == 3 {
                            break;
                        };
                        tokio::time::sleep(Duration::from_secs(1)).await;
                    }
                    match result {
                        Ok(hash) => ("paused".into(), Some(hash)),
                        Err(e) => {
                            eprintln!("pause failed: {e:#}");
                            ("failed".into(), None)
                        }
                    }
                }
            };

        let mut rules: Vec<&str> = group.iter().map(|a| a.rule.as_str()).collect();
        rules.sort_unstable();
        rules.dedup();
        let rules = rules.join(", ");
        let first = &group[0];
        
        if outcome == "failed" {
            earliest_failed = Some(earliest_failed.map_or(first.block, |b| b.min(first.block)));
        }

        ledger.record(&Action {
            at: unix_now()?,
            target: target_text,
            tx_hash: &first.tx_hash,
            rules: &rules,
            outcome: &outcome,
            pause_tx: pause_tx.as_deref(),
            block_time: first.block_time,
        })?;

        let mut message = format!(
            "Haltwire CRITICAL: {rules} on {target_text} (block {}, tx {}). Guardian: {outcome}",
            first.block, first.tx_hash
        );
        if let Some(hash) = &pause_tx {
            message.push_str(&format!(", pause tx {hash}"));
        }
        if outcome == "failed" {
            message.push_str(" (will retry)");
        }
        println!("{message}");
        if let Some(url) = &config.webhook {
            if let Err(e) = notify::discord(http, url, &message).await {
                eprintln!("discord failed: {e:#}");
            }
        }
    }

    ledger.set_cursor(next_cursor(newest, earliest_failed))?;
    Ok(earliest_failed.is_some())
}

async fn check_watcher(config: &Config, http: &reqwest::Client, was_stale: &mut bool) -> Result<()> {
    let source = Connection::open_with_flags(&config.db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let beat: Option<i64> = source
        .query_row("SELECT at FROM heartbeat WHERE name = 'watcher'", [], |r| r.get(0))
        .optional()?;
    let Some(beat) = beat else { return Ok(()) };
    let age = unix_now()? - beat;

    let text = match watcher_change(age, config.stale_secs, *was_stale) {
        StaleChange::Unchanged => return Ok(()),
        StaleChange::BecameStale => {
            *was_stale = true;
            format!("Haltwire WARNING: watcher has not reported for {age}s. Detection and automatic pausing are down.")
        }
        StaleChange::Recovered => {
            *was_stale = false;
            "Haltwire: watcher is reporting again.".to_string()
        }
    };
    println!("{text}");
    if let Some(url) = &config.webhook {
        if let Err(e) = notify::discord(http, url, &text).await {
            eprintln!("discord failed: {e:#}");
        }
    }
    Ok(())
}