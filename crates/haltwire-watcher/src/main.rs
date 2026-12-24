mod rpc;
mod store;
mod anomaly;

use std::time::Duration;

use alloy::providers::{Provider, ProviderBuilder};
use anyhow::{Context, Result};
use haltwire_core::{
    primitives::{keccak256, Address, U256},
    rules::{evaluate, Alert, Features, Severity},
    trace::{analyze, bps, deviation_bps, window_bps},
};
use store::{Record, Store};

struct Config {
    rpc_url: String,
    db_path: String,
    targets: Vec<Address>,
    amm: Option<Address>,
    model: Option<haltwire_ml::Model>,
    start_block: Option<u64>,
    window_secs: u64,
}

impl Config {
    fn from_env() -> Result<Self> {
        let var = |key: &str| std::env::var(key).ok();
        let targets = var("TARGETS")
            .context("set TARGETS to a comma-separated address list")?
            .split(',')
            .map(|s| s.trim().parse::<Address>())
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            rpc_url: var("RPC_URL").unwrap_or_else(|| "http://127.0.0.1:8545".into()),
            db_path: var("DB_PATH").unwrap_or_else(|| "haltwire.db".into()),
            targets,
            amm: var("AMM").map(|s| s.parse()).transpose()?,
            model: var("MODEL_PATH").map(|p| anomaly::load(&p)).transpose()?,
            start_block: var("START_BLOCK").map(|s| s.parse()).transpose()?,
            window_secs: var("WINDOW_SECS").map(|s| s.parse()).transpose()?.unwrap_or(3600),
        })
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let config = Config::from_env()?;
    let provider = ProviderBuilder::new().connect_http(config.rpc_url.parse()?);
    let mut store = Store::open(&config.db_path)?;
    println!("watching {} contract(s)", config.targets.len());

    loop {
        if let Err(e) = tick(&provider, &mut store, &config).await {
            eprintln!("watcher error, will retry: {e:#}");
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

async fn tick<P: Provider>(p: &P, store: &mut Store, config: &Config) -> Result<()> {
    let head = p.get_block_number().await?;
    store.beat(unix_now()?)?; // only reached when the RPC answered
    let mut next = match store.last_block()? {
        Some(last) => last + 1,
        None => config.start_block.unwrap_or(head).max(1),
    };
    if next > head + 1 {
        store.rollback_from(head + 1)?;
        return Ok(());
    }
    while next <= head && process_block(p, store, config, next).await? {
        next += 1;
    }
    Ok(())
}

/// Returns false if the block is missing or a reorg was found.
async fn process_block<P: Provider>(p: &P, store: &mut Store, config: &Config, number: u64) -> Result<bool> {
    let Some(block) = rpc::block(p, number).await? else {
        return Ok(false);
    };
    let parent = number - 1;
    if let Some(stored) = store.block_hash(parent)? {
        if stored != block.parent_hash.to_string() {
            store.rollback_from(parent)?;
            return Ok(false);
        }
    }

    let block_time = block.timestamp.to::<u64>();
    let window_start = block_time.saturating_sub(config.window_secs);

    let mut balances = Vec::new();
    let mut windows = Vec::new();
    for target in &config.targets {
        balances.push(rpc::balance(p, *target, parent).await?);
        windows.push(store.window_flows(&target.to_string(), window_start, number)?);
    }
    let reference = match config.amm {
        Some(amm) => rpc::spot_price(p, amm, parent).await?,
        None => U256::ZERO,
    };
    let mut price = reference;

    let swapped = keccak256("Swapped(address,uint256,uint256)");
    let operator = keccak256("OperatorWithdrawal(address,address,uint256)");
    let mut records = Vec::new();

    for hash in &block.transactions {
        let receipt = rpc::receipt(p, *hash).await?.context("receipt missing")?;
        let trace = match rpc::trace(p, *hash).await {
            Ok(trace) => trace,
            // A trace too deep to parse must not stall the watcher.
            Err(e) if e.is_deser_error() => {
                for target in &config.targets {
                    let alerts = vec![Alert { rule: "unreadable_trace", severity: Severity::Critical }];
                    records.push(record(hash.to_string(), *target, Features::default(), alerts, U256::ZERO, U256::ZERO));
                }
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        let nonce = rpc::transaction(p, *hash).await?.map_or(0, |t| t.nonce.to::<u64>());

        let mut price_move_bps = deviation_bps(reference, price);
        for log in &receipt.logs {
            if Some(log.address) == config.amm
                && log.topics.first() == Some(&swapped)
                && log.data.len() == 64
            {
                let eth = U256::from_be_slice(&log.data[..32]);
                let tokens = U256::from_be_slice(&log.data[32..]);
                if !tokens.is_zero() {
                    price = eth * U256::from(1_000_000_000_000_000_000u64) / tokens;
                    price_move_bps = price_move_bps.max(deviation_bps(reference, price));
                }
            }
        }

        for ((target, balance), window) in
            config.targets.iter().zip(balances.iter_mut()).zip(windows.iter_mut())
        {
            let stats = analyze(&trace, *target);
            if stats.reentry_depth == 0 && stats.inflow.is_zero() && stats.outflow.is_zero() {
                continue;
            }
            let features = Features {
                outflow_bps: bps(stats.outflow.saturating_sub(stats.inflow), *balance),
                reentry_depth: stats.reentry_depth,
                price_move_bps,
                operator_withdrawal: receipt
                    .logs
                    .iter()
                    .any(|l| l.address == *target && l.topics.first() == Some(&operator)),
                limit_hit: stats.limit_hit,
                reverted: receipt.status.is_zero(),
                window_outflow_bps: window_bps(*balance, window.0, window.1, stats.outflow, stats.inflow),
                sender_nonce: nonce,
            };
            *balance = balance.saturating_add(stats.inflow).saturating_sub(stats.outflow);
            window.0 = window.0.saturating_add(stats.outflow);
            window.1 = window.1.saturating_add(stats.inflow);
            let mut alerts = evaluate(&features);
            if let Some(model) = &config.model {
                alerts.extend(anomaly::anomaly(model, &features));
            }
            records.push(record(hash.to_string(), *target, features, alerts, stats.outflow, stats.inflow));
        }
    }

    store.save_block(number, &block.hash.to_string(), block_time, &records)?;
    for r in &records {
        for a in &r.alerts {
            println!("block {number} [{}] {} target={} tx={}", a.severity.as_str(), a.rule, r.target, r.tx_hash);
        }
    }
    Ok(true)
}

fn record(
    tx_hash: String,
    target: Address,
    features: Features,
    alerts: Vec<Alert>,
    outflow: U256,
    inflow: U256,
) -> Record {
    Record {
        tx_hash,
        target: target.to_string(),
        features,
        alerts,
        outflow_wei: outflow.to_string(),
        inflow_wei: inflow.to_string(),
    }
}

fn unix_now() -> Result<i64> {
    Ok(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs() as i64)
}