# Evaluation

All results come from a local Anvil chain with deliberately vulnerable contracts, synthetic attacks and synthetic honest traffic. They show how the system behaves in a lab. They are not a claim about real-world performance.

## Setup

- **Model:** Isolation Forest with 6 features: outflow, reentrancy depth, price move, operator-withdrawal flag, outflow over a trailing hour (`window_outflow_bps`), and the sender's nonce.
- **Training data:** 1,037 honest transactions in `data/train.db`, from scripted users, a benign trader contract, and fresh-account traffic. The alert threshold is the 99th percentile of the model's scores on a held-out fifth of that data. The threshold is 0.6446 for the seed-42 model, 0.6392 for seed 43 and 0.6461 for seed 44 (stored in each `data/model-s*.json`).
- **Evaluation data:** a fresh chain with different random seeds (888, 999, 13), 678 honest transactions and 31 labelled attacks. The attacks are reentrancy, price manipulation, operator withdrawals, operator sweeps of 0.5 to 10% of funds, and slow drains in several steps. Some come in small variants and in "fresh account" variants.
- **Rule thresholds that came from training data:** reentrancy critical depth 5 (twice the honest maximum of 2, plus 1) and price-move critical 3500 bps (twice the honest maximum of 1717, rounded up to 500). The rolling-window rule warns at 1000 bps and goes critical at 2000 bps.
- **Seeds:** the model was trained with three seeds, with and without the sender-nonce feature.

## What changed after looking at results

The rules and features were adjusted several times after seeing evaluation output, so the final numbers are not from a blind test:

- Reentrancy and price criticals now require 5% of the contract's value at risk, or an extreme value.
- The rolling-window rule produced 6 false criticals on honest traffic. I recalibrated its thresholds from training data, required a positive outflow in the transaction, and made it a warning at 1000 bps and critical at 2000 bps.
- The sender nonce was added as a feature and adopted because it raised detections in three separate evaluations (+3.1, +3.7 and +2.3 attacks on average) with equal or lower false alarms. I do not know why it helps. It is not simply an account-age signal. Treat it as unproven until it is tested on real data.

## Results

| Method | Attacks detected (of 31) | False alarms per 1,000 honest transactions |
|---|---|---|
| Rules only | 8 | 0.0 |
| Model, with nonce | 19 to 23 across runs and seeds | 4.4 to 7.4 |
| Model, without nonce | 17 to 19 across three seeds | not recorded per seed |

The same seed gave 20 detections in one run and 23 in another, so run-to-run variation is about plus or minus 3. Read the model figures as ranges. In the latest run, the model flagged 23 labelled attacks and 5 honest transactions (5 of 678 is 7.4 per 1,000). The live watcher produced exactly the same flags as the offline evaluation.

**Missed in the 9c-3 run by both rules and model (10 of 31):** the smallest reentrancy attacks (`reentry_lo`, `fresh_reentry_lo`), operator sweeps of 0.5%, 1% and 2%, and the five slow-drain steps (`slowdrain_01` to `05`).

**Slow drains:** the rolling-window rule only warns at step 11 and never goes critical. The model flags the drain at step 6 or 7. That is earlier, but it is a warning, so nothing is paused.

## Real attack replay

The 2023-07-30 Curve pETH-ETH pool exploit (block 17806056) was replayed on an Anvil fork of Alchemy archive state, with the real sender and transaction. The local watcher traced it with these results: reentrancy depth 2, outflow 9,874 bps of the pool balance, rules critical (`large_outflow` and `reentrancy`), model score 0.78 (flagged). The pool held 6,185.56 ETH just before, and 98.74% of that is about 6,108 ETH, in line with the roughly 6,100 reported by CertiK.

I also replayed about a week of ordinary transactions on that pool, to measure false alarms on real traffic. Only 40 pool-touching transactions existed in that week, and most could not be replayed faithfully. **False alarms on real honest traffic remain unmeasured.**

## Response time

`scripts/latency.sh`, 10 rounds on the lab chain: all 10 attacks were followed by a pause. Time from the attack being mined to the vault being paused: min 482 ms, median 735 ms, max 1,232 ms. Anvil mines instantly, so on Ethereum add up to one block time (about 12 s) before the watcher can see the block. The raw output is in `docs/results/latency.txt`.

## Limits

- **Detection floor:** about 2% of a contract's value per transaction, or about 5% cumulative over a slow drain. An attacker below that evades the rules and usually the model. Only the on-chain outflow limit applies.
- **The guardian only acts on critical rule alerts.** In this evaluation the rules produced criticals for 8 of 31 attacks, so that is the share the guardian would act on. Model detections are warnings and never pause anything.
- **The first transaction of a single-transaction attack cannot be stopped.** The pause helps against follow-up transactions.
- **I chose the attack sizes and shapes,** so the detection counts say more about my attack set than about attacks in general.
- **The model flags what is outside its training range.** A feature that is constant in training is invisible to it.
- **Few false-alarm events:** 5 to 8 honest transactions per run, so the false-alarm rate is imprecise.
- **Real-data checks are limited** to one replayed hack and a pool that was too quiet to measure false alarms.