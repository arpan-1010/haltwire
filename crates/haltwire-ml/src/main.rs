use std::{collections::HashMap, error::Error, fs};

use haltwire_ml::{quantile, Forest, Model, Sample};
use rusqlite::{Connection, OpenFlags};

struct Row {
    tx_hash: String,
    sample: Sample,
    rules: bool,
}

fn open(db: &str) -> rusqlite::Result<Connection> {
    Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY)
}

fn load(db: &str) -> rusqlite::Result<Vec<Row>> {
    // NO_NONCE=1 zeroes the nonce column. A constant column is invisible to the forest
    // (see the features_constant_in_training_are_invisible test), so this equals leaving it out.
    let no_nonce = std::env::var_os("NO_NONCE").is_some();
    let conn = open(db)?;
    let mut stmt = conn.prepare(
        "SELECT o.tx_hash, o.outflow_bps, o.reentry_depth, o.price_move_bps, o.operator_withdrawal,
                o.window_outflow_bps, o.sender_nonce,
                EXISTS(SELECT 1 FROM alerts a WHERE a.tx_hash = o.tx_hash
                       AND a.target = o.target AND a.severity = 'critical')
         FROM observations o WHERE o.reverted = 0 ORDER BY o.block_number, o.tx_hash",
    )?;
    let rows = stmt
        .query_map([], |r| {
            let nonce: f64 = if no_nonce { 0.0 } else { r.get(6)? };
            Ok(Row {
                tx_hash: r.get(0)?,
                sample: [r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, nonce],
                rules: r.get(7)?,
            })
        })?
        .collect();
    rows
}

fn train(db: &str, out: &str) -> Result<(), Box<dyn Error>> {
    let rows = load(db)?;
    if rows.len() < 100 {
        return Err(format!("only {} rows, collect more traffic", rows.len()).into());
    }
    // Every fifth row is held out to choose the threshold.
    let (mut fit, mut calibration) = (Vec::new(), Vec::new());
    for (i, row) in rows.iter().enumerate() {
        if i % 5 == 4 { calibration.push(row.sample) } else { fit.push(row.sample) }
    }
    let seed = std::env::var("SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(42);
    let forest = Forest::fit(&fit, seed);
    let threshold = quantile(calibration.iter().map(|x| forest.score(x)).collect(), 0.99);
    fs::write(out, serde_json::to_string(&Model { forest, threshold })?)?;
    println!("trained on {}, calibrated on {}, threshold {threshold:.4}", fit.len(), calibration.len());
    Ok(())
}

fn evaluate(db: &str, model: &str, labels: &str) -> Result<(), Box<dyn Error>> {
    let rows = load(db)?;
    let model: Model = serde_json::from_str(&fs::read_to_string(model)?)?;
    let labels: HashMap<String, String> = fs::read_to_string(labels)?
        .lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(hash, name)| (hash.to_string(), name.to_string()))
        .collect();

    let (mut attacks, mut normal) = (0u32, 0u32);
    let (mut caught, mut false_alarms) = ([0u32; 3], [0u32; 3]);

    println!("{:<20} {:>8} {:>8} {:>6} {:>7} {:>6} {:>6}", "attack", "outflow", "window", "nonce", "score", "rules", "model");
    for row in &rows {
        let by_model = model.flags(&row.sample);
        let verdicts = [row.rules, by_model, row.rules || by_model];
        let tally = match labels.get(&row.tx_hash) {
            Some(name) => {
                attacks += 1;
                println!("{name:<20} {:>8} {:>8} {:>6} {:>7.4} {:>6} {:>6}",
                         row.sample[0], row.sample[4], row.sample[5],
                         model.forest.score(&row.sample), row.rules, by_model);
                &mut caught
            }
            None => {
                normal += 1;
                &mut false_alarms
            }
        };
        for (count, flagged) in tally.iter_mut().zip(verdicts) {
            *count += u32::from(flagged);
        }
    }

    if attacks as usize != labels.len() {
        return Err("some labelled attacks are missing; let the watcher catch up".into());
    }
    println!("\n{:<8} {:>10} {:>24}", "method", "detected", "false alarms per 1000");
    for (i, method) in ["rules", "model", "both"].iter().enumerate() {
        let rate = f64::from(false_alarms[i]) * 1000.0 / f64::from(normal.max(1));
        println!("{method:<8} {:>7}/{attacks:<2} {rate:>24.1}", caught[i]);
    }
    println!("normal transactions: {normal}");
    Ok(())
}

fn status(db: &str) -> Result<(), Box<dyn Error>> {
    let (block, rows): (Option<i64>, i64) = open(db)?.query_row(
        "SELECT (SELECT MAX(number) FROM blocks), (SELECT COUNT(*) FROM observations)",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    println!("last block {block:?}, observations {rows}");
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["train", db, out] => train(db, out),
        ["evaluate", db, model, labels] => evaluate(db, model, labels),
        ["status", db] => status(db),
        _ => Err("usage: train <db> <model> | evaluate <db> <model> <labels> | status <db>".into()),
    }
}