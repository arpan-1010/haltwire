<p align="center">
  <img src="docs/assets/haltwire-logo.png" alt="Haltwire" width="420">
</p>

<p align="center">
  Exploit detection and automatic pausing for DeFi contracts.<br>
  A research prototype that runs end to end on a local test chain.
</p>

---

## Contents

1. [What it does](#what-it-does)
2. [How it works](#how-it-works)
3. [Repository layout](#repository-layout)
4. [Requirements](#requirements)
5. [Quick start](#quick-start)
6. [Running the pieces by hand](#running-the-pieces-by-hand)
7. [Configuration](#configuration)
8. [Detection rules](#detection-rules)
9. [The guardian and the contracts](#the-guardian-and-the-contracts)
10. [Dashboard and API](#dashboard-and-api)
11. [Scripts](#scripts)
12. [Testing](#testing)
13. [Results so far](#results-so-far)
14. [Known limits](#known-limits)
15. [Public testnet deployment](#public-testnet-deployment)
16. [Replaying a real attack](#replaying-a-real-attack)
17. [Security notes](#security-notes)
18. [Troubleshooting](#troubleshooting)
19. [Documents](#documents)

## What it does

Haltwire watches a set of smart contracts block by block. For every transaction that touches them it works out what happened (how much value left, how deep any reentrancy went, how far a price moved, whether a privileged operator moved funds). Hand-written rules turn that into alerts. An anomaly model trained on honest traffic adds warnings for patterns the rules do not cover. When an alert is **critical**, a separate guardian service pauses the affected contract. A dashboard shows alerts, a timeline, and what the guardian did.

It is a prototype for learning and for demonstration. Read [Known limits](#known-limits) before relying on any number in this file.

## How it works

```
Anvil / RPC node
      |
      |  every block: debug_traceTransaction (callTracer)
      v
  watcher (Rust) ---> SQLite (haltwire.db): blocks, observations, alerts, heartbeat
      |                      ^                         |
      |  rules + model       |                         |  reads
      v                      |                         v
  alerts (warning/critical)  |                  API (Rust, axum) ---> dashboard (Next.js)
      |                      |                         ^
      v                      |                         |
  guardian (Rust) ---- pauses vault on critical ---> guardian.db (actions ledger)
```

- **Watcher.** Traces each block, computes features per transaction, stores everything in SQLite, and applies the rules. If a model file is configured, it also scores every transaction with the anomaly model.
- **Rules and model.** Rules can raise warnings and criticals. The model can only raise warnings, so it can never pause anything on its own.
- **Guardian.** Reads critical alerts and sends a `pause()` transaction. It keeps a ledger of what it did, limits how many pauses it will send per day, retries failures, and raises a warning if the watcher stops reporting.
- **API and dashboard.** The API reads the SQLite files (read only) and serves the dashboard, plain-language explanations (optional LLM) and, in lab mode, a Simulate attack panel.

### Features computed per transaction

| Feature | Meaning |
|---|---|
| `outflow_bps` | Value that left the contract, in basis points (1 bps = 0.01%) of its balance before the transaction |
| `reentry_depth` | Deepest nested call back into the same contract |
| `price_move_bps` | How far the AMM spot price moved during the transaction |
| `operator_withdrawal` | A privileged operator moved funds |
| `limit_hit` | The contract's own outflow limit was hit |
| `reverted` | The transaction reverted |
| `window_outflow_bps` | Net outflow over a trailing window (default 3600 s) |
| `sender_nonce` | The sender's transaction count |

The anomaly model is an Isolation Forest over six of these (outflow, depth, price, operator, window, nonce).

## Repository layout

| Path | What is in it |
|---|---|
| `crates/haltwire-core` | Shared types, features, rules and the SQLite schema |
| `crates/haltwire-watcher` | Block tracer, feature extraction, live model scoring |
| `crates/haltwire-guardian` | The service that pauses contracts |
| `crates/haltwire-ml` | Isolation Forest training and evaluation |
| `crates/haltwire-api` | HTTP API, explanations, rate limits, demo mode |
| `contracts/` | Foundry project: guard contracts, deliberately vulnerable lab contracts, attackers, tests |
| `dashboard/` | Next.js dashboard (Bun) |
| `scripts/` | Demo, drills, evaluation pipeline, traffic and attack generators, deploy scripts |
| `docs/` | Architecture, threat model, features, evaluation, failure modes, static analysis, deployment |
| `data/` | Training and evaluation databases and trained models |

## Requirements

- [Foundry](https://book.getfoundry.sh/) (`anvil`, `cast`, `forge`)
- Rust (stable, edition 2024) and `cargo`
- [Bun](https://bun.sh/) for the dashboard
- `sqlite3` and `curl`

Check them:

```bash
anvil --version && cast --version && cargo --version && bun --version && sqlite3 --version
```

## Quick start

From the repository root:

```bash
bash scripts/demo.sh
```

This starts a local Anvil chain, deploys the lab contracts, then runs the watcher, guardian, API and dashboard together. The first run compiles the Rust crates, which takes a few minutes.

1. Open <http://localhost:3000>.
2. Click one of the **Simulate attack** buttons (reentrancy, operator drain, price manipulation).
3. Within a couple of seconds an alert appears, the guardian pauses the contract, and the timeline dot gets a ring.

Press Ctrl-C to stop everything. Logs are in `/tmp/haltwire-demo`. Add `WITH_TRAFFIC=1` to send some honest transactions first.

The script refuses to start if ports 8545, 4000 or 3000 are busy, so stop any other Anvil, API or `next dev` first.

## Running the pieces by hand

Use separate terminals. All commands run from the repository root unless noted.

**1. Chain and contracts**

```bash
anvil
```

```bash
export PRIVATE_KEY=0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80   # Anvil's public test key
bash scripts/deploy.sh      # writes the contract addresses to .env.demo
source .env.demo
```

**2. Watcher**

```bash
TARGETS="$VAULT_A,$VAULT_B,$LENDER" AMM="$AMM" START_BLOCK=1 DB_PATH=data/live.db \
  cargo run -p haltwire-watcher
```

Add `MODEL_PATH=data/model-s42.json` to enable live anomaly scoring.

**3. Guardian**

```bash
export GUARDIAN_PRIVATE_KEY=$(cast keccak guardian)     # lab only, see Security notes
cast send "$(cast wallet address --private-key $GUARDIAN_PRIVATE_KEY)" --value 1ether --private-key $PRIVATE_KEY
PROTECTED="$VAULT_A,$VAULT_B,$LENDER" DB_PATH=data/live.db GUARDIAN_DB=data/guardian.db \
  cargo run -p haltwire-guardian
```

**4. API**

```bash
DB_PATH=data/live.db GUARDIAN_DB=data/guardian.db DEMO_MODE=1 TRUST_FORWARDED=1 cargo run -p haltwire-api
```

`DEMO_MODE=1` turns on the Simulate attack panel and needs the contract addresses from `.env.demo` in the environment. Leave it off anywhere that is not a lab chain.

**5. Dashboard**

```bash
cd dashboard && bun install && bun run dev
```

The dashboard proxies `/api/*` to `http://127.0.0.1:4000`. Set `API_URL` to change that.

## Configuration

Put secrets in a `.env` file at the repository root. It is gitignored. **Never commit it.** The API loads it automatically.

| Variable | Used by | Meaning |
|---|---|---|
| `RPC_URL` | watcher, guardian, API demo mode | JSON-RPC endpoint (default `http://127.0.0.1:8545`) |
| `TARGETS` | watcher | Comma-separated contract addresses to watch |
| `AMM` | watcher | AMM address used for the price feature |
| `START_BLOCK` | watcher | First block to process |
| `WINDOW_SECS` | watcher | Trailing window for `window_outflow_bps` (default 3600) |
| `MODEL_PATH` | watcher | Anomaly model file. Unset means rules only |
| `DB_PATH` | watcher, API, guardian | SQLite file with blocks and alerts |
| `GUARDIAN_DB` | guardian, API | SQLite file for the guardian's action ledger |
| `PROTECTED` | guardian | Contracts the guardian may pause |
| `GUARDIAN_PRIVATE_KEY` | guardian | Key of the account holding the guardian role |
| `GUARDIAN_DAILY_LIMIT` | guardian | Maximum pause attempts per day |
| `WATCHER_STALE_SECS` | guardian | Seconds without a watcher heartbeat before the guardian warns |
| `DISCORD_WEBHOOK_URL` | guardian | Optional notifications. Treat the URL as a secret |
| `BIND` | API | Listen address (default `127.0.0.1:4000`) |
| `DEMO_MODE` | API | `1` enables `/api/simulate` (lab chain only) |
| `LLM_BASE_URL`, `LLM_MODEL`, `LLM_API_KEY` | API | Optional OpenAI-compatible endpoint for explanations. Without it a template is used |
| `RATE_EXPLAIN_PER_MIN` | API | Per-client limit on `/api/explain` (default 10) |
| `RATE_SIMULATE_PER_MIN` | API | Per-client limit on `/api/simulate` (default 6) |
| `RATE_EXPLAIN_GLOBAL_PER_HOUR` | API | Overall cap on explanations (default 200) |
| `TRUST_FORWARDED` | API | `1` reads the client address from `X-Forwarded-For`. Only safe behind a proxy that sets it |
| `API_URL` | dashboard | Where the Next.js proxy sends `/api/*` |
| `SEPOLIA_RPC_URL`, `SEPOLIA_PRIVATE_KEY`, `SEPOLIA_DEPLOYER`, `ETHERSCAN_API_KEY` | `scripts/sepolia.sh` | Public testnet deployment |

LLM explanations work with any OpenAI-compatible endpoint, for example a hosted free tier or a local Ollama server. Explanations from a model are labelled "AI-generated, may be wrong" in the dashboard.

## Detection rules

Severities and thresholds below are the values in `crates/haltwire-core/src/rules.rs`. "Value at risk" means a transaction moved at least 5% (500 bps) of the contract's balance.

| Rule | Warning | Critical |
|---|---|---|
| `large_outflow` | outflow at least 900 bps | outflow at least 2000 bps |
| `operator_withdrawal` | any operator withdrawal | operator withdrawal of at least 500 bps |
| `reentrancy` | reentrancy depth of 2 or more | value at risk, or depth of 5 or more |
| `price_move` | price move of at least 1000 bps | value at risk, or a move of at least 3500 bps |
| `window_outflow` | trailing-window outflow at least 1000 bps (and larger than this transaction's own) | at least 2000 bps |
| `model_anomaly` | model score above its calibrated threshold | never |

- Reverted transactions are downgraded to warnings, since a revert moved no funds.
- Only criticals can cause a pause.
- The reentrancy depth (5) and price (3500 bps) critical thresholds were set from training data: twice the honest maximum, rounded. They are not universal constants, so recalibrate them for any other protocol.
- The model threshold is the 99th percentile of the model's scores on a held-out fifth of training data (about 0.64 for the models in `data/`).

## The guardian and the contracts

**`Guarded.sol`** (used by every vault in the lab)
- A guardian role can call `pause()` once. The pause expires after 24 hours and the guardian is then disarmed until an admin re-arms it (calling `unpause()` re-arms it).
- Only the admin can `unpause()` or `adminPause()`. An admin pause does not expire.
- The guardian cannot move funds and cannot unpause.

**`OutflowLimiter.sol`**
- Optional hourly cap on withdrawals, as a share of the contract's balance at the start of each hour. A limit of 0 disables it.

**Lab contracts** (`VulnerableVault`, `VulnerableLender`, `MockAMM`, attackers) are deliberately vulnerable. They exist to be attacked. Never deploy them with real funds.

**What the guardian does and does not do**
- It reacts after a transaction has already been mined. It cannot stop the first transaction of a single-transaction attack, only what follows.
- It acts on critical rule alerts only. Model warnings never pause anything.
- If it has no gas, the pause fails, is recorded as `failed`, and is retried until it succeeds or the daily limit is reached.
- If the watcher stops reporting, it says so instead of staying quiet.

## Dashboard and API

The dashboard shows summary cards, a timeline grid of incidents per contract (filled dot critical, hollow dot warning, ring guardian paused, dashed ring pause failed), incident cards with copyable hashes and an Explain button, and Watcher and Guardian status chips. In lab mode it adds the Simulate attack panel.

| Endpoint | Purpose |
|---|---|
| `GET /api/alerts?severity=&limit=` | Alerts, newest first |
| `GET /api/stats` | Summary numbers |
| `GET /api/actions?limit=` | The guardian's ledger (empty if the guardian has not run) |
| `GET /api/health` | Watcher and guardian heartbeat ages |
| `GET /api/explain?tx=&target=` | Plain-language explanation (rate limited) |
| `POST /api/simulate` | Fire a lab attack (`DEMO_MODE=1` only, rate limited) |
| `GET /api/config` | Whether LLM and demo mode are on |

Rate-limited endpoints answer `429` with a `Retry-After` header.

## Scripts

| Script | What it does |
|---|---|
| `scripts/demo.sh` | Starts the whole lab stack |
| `scripts/deploy.sh` | Deploys the lab contracts to local Anvil, writes `.env.demo` |
| `scripts/drills.sh` | Failure drills: guardian down, watcher down, RPC hung, guardian out of gas |
| `scripts/latency.sh [rounds]` | Measures time from a mined attack to a paused vault |
| `scripts/pipeline.sh` | Trains models (several seeds), generates a fresh evaluation chain, runs all attacks, writes results |
| `scripts/traffic.sh`, `trader_traffic.sh`, `fresh_traffic.sh` | Honest traffic generators |
| `scripts/attacks.sh`, `small_attacks.sh`, `sweep.sh`, `drain.sh` | Labelled attack generators |
| `scripts/replay.sh TX TARGET\|auto [NAME]` | Replays one real mainnet transaction on a fork and runs the watcher |
| `scripts/replay_honest.sh` | Replays recent ordinary transactions and then a hack on one fork |
| `scripts/sepolia.sh` | Deploys and verifies one vault on Sepolia and checks the roles |

Several scripts start their own Anvil on port 8545, so stop other chains first.

## Testing

```bash
cargo test --workspace              # Rust unit tests for every crate
(cd contracts && forge test)        # 26 contract tests
(cd dashboard && bun test lib)      # dashboard logic tests
(cd dashboard && bun run typecheck)
bash scripts/drills.sh              # 14 failure-drill checks against a live local chain
```

Coverage and static analysis: `docs/static-analysis.md` (Slither results, 100% line and branch coverage on the two guard contracts).

## Results so far

Every number comes from the local lab with synthetic honest traffic and attacks chosen by the author. Method, thresholds and caveats are in `docs/evaluation.md`.

- **Rules only:** 8 of 31 attack variants caught, 0 false alarms in 678 honest transactions.
- **Rules plus model (scored live in the watcher):** about 19 to 23 of 31, with 4 to 7 false alarms per 1,000 honest transactions. The same configuration varies by about 3 detections between runs, so read these as ranges.
- **Missed by both in one run:** the smallest reentrancy attacks, operator sweeps of 2% or less, and slow drains (the model flags a drain a few steps before the rules, but only as a warning).
- **Real attack replay:** the 2023-07-30 Curve pETH-ETH pool exploit, replayed on a mainnet fork, was flagged critical by the rules (outflow 9,874 bps, reentrancy depth 2) and flagged by the model.
- **Response time on the lab chain:** median 735 ms from a mined attack to a paused vault (10 runs, range 482 to 1,232 ms).
- **Failure drills:** 14 of 14 checks pass.

## Known limits

Please read these before drawing conclusions.

**Detection**
- **The first attack transaction is never stopped.** The guardian reacts after the fact. It limits what follows, such as repeated drains.
- **Detection floor.** About 2% of a contract's value per transaction, or about 5% cumulative over a slow drain, is where both the rules and the model stop seeing attacks. A patient attacker below that is only held back by the contract's own outflow limit, if it has one.
- **The guardian acts on only some detections.** In the evaluation, rules produced criticals for 8 of 31 attacks, so that is the share the guardian would have acted on. The model's extra detections are warnings.
- **False alarms on real honest traffic are unmeasured.** The only real pool replayed was too quiet (40 transactions in a week) and could not be replayed faithfully. The lab false-alarm rate comes from synthetic traffic and has few events (5 to 8 per run), so it is imprecise.
- **The attack set is the author's.** Attack sizes and shapes were chosen by me, so detection counts say more about this set than about attacks in general.
- **The rules and features were adjusted after seeing results**, so the final numbers are not from a blind test. Some thresholds came from training data and are specific to the lab protocol.
- **The sender-nonce feature** raised detections in three evaluations but the reason is unknown. Treat it as unproven until tested on real data.
- **The model flags what is outside its training range.** A feature that is constant in training is invisible to it.

**Operation**
- **Tracing needs a trace-capable node.** The watcher uses `debug_traceTransaction`. Free RPC tiers do not provide it, so the live demo runs on local Anvil. Replaying a real transaction works through a local fork (see below).
- **Timing numbers are best case.** Anvil mines instantly and has no network latency. On Ethereum, add up to one block time (about 12 s) before the watcher sees a block.
- **One watcher, one guardian, one machine.** There is no redundancy. If either is down, there is no detection or pausing during the outage (the drills show it recovers and processes missed blocks afterwards).
- **Guardian key.** It can only pause one contract for 24 hours and cannot move funds, but repeated pauses are a denial of service. The daily limit caps that.
- **Rate limits are in memory** and reset when the API restarts.
- **The lab chain's clock is shifted** by the traffic generators, so on lab databases "Avg delay" can look negative. That is an artifact, not a bug.

**Scope**
- Not audited. The guard contracts have only been checked with unit tests, fuzz tests and Slither, not by a human auditor.
- The lab contracts are intentionally insecure.
- No formal verification.
- Tested on a local chain, and one vault on Sepolia (roles only), never on mainnet.

## Public testnet deployment

One guarded vault is deployed and verified on Ethereum Sepolia to show the roles and the pause on a public chain. The watcher and detection are not run there. Details, addresses and reproduction steps are in `docs/deployment.md`.

To redo it, put `SEPOLIA_RPC_URL`, `SEPOLIA_PRIVATE_KEY`, `SEPOLIA_DEPLOYER` and `ETHERSCAN_API_KEY` in `.env`, fund the deployer wallet with about 0.03 Sepolia ETH, and run:

```bash
bash scripts/sepolia.sh
```

Use a throwaway wallet. Foundry's local gas estimate was far too low for Sepolia (the deploy used about 9.8 million gas against an estimate of about 1.4 million), so the script uses a large gas multiplier. Unused gas is refunded.

## Replaying a real attack

You can run the watcher against a real historical transaction without a paid trace API. Start Anvil as a fork of an archive node at the block before the attack, impersonate the real sender, send the real transaction again, and let the local watcher trace it on the local node.

```bash
# TX is the attack hash, TARGET is the victim contract (or "auto" to list candidates)
bash scripts/replay.sh <TX> <TARGET|auto> [NAME]
```

It needs `ALCHEMY_URL` in `.env` (a free Alchemy archive endpoint is enough for state access). Fidelity depends on the fork state being close to the original, so treat the output as a check on the rules, not as a faithful reproduction.

## Security notes

- Keep every key in `.env`, which is gitignored. Do not paste keys into chats or commit them.
- The key starting `0xac09...ff80` is Anvil's well-known test key. It is only for local labs.
- The lab guardian key is derived from a public string, so anyone can compute it. Never use it on a public network. The Sepolia script generates a separate key.
- If a secret is ever exposed (for example a Discord webhook URL), rotate it.
- Foundry writes a `cache/` folder containing your RPC URL when it broadcasts. It is gitignored. Keep it that way.
- `DEMO_MODE` fires real transactions with a built-in key. It refuses to run unless the chain id is 31337 (Anvil).

## Troubleshooting

| Problem | Fix |
|---|---|
| `Port 3000 is in use` or a second `next dev` error | An earlier dashboard is still running. `pkill -f "next dev"`, then start again |
| `Port 8545 is in use` | Another Anvil is running. Stop it first |
| API prints `llm false` although keys are in `.env` | Run the API from the repository root so it finds `.env` |
| Dashboard shows "Watcher is not reporting" | The watcher is stopped, or `DB_PATH` differs between watcher and API |
| `debug_traceTransaction is not available on the Free tier` | Expected on free RPC tiers. Use local Anvil or a fork replay |
| `eth_getLogs` is limited to 10 blocks | Free-tier Alchemy limit. The replay scripts use the Transfers API instead |
| Sepolia deploy fails with "code storage out of gas" | Raise `--gas-estimate-multiplier` in `scripts/sepolia.sh` |
| Faucet sends nothing | Some faucets need a mainnet balance. Use one that does not, and check the address on Etherscan |
| Tab icon does not update | Browsers cache favicons. Close the tab and open a new one |

## Documents

- `docs/architecture.md`: how the pieces fit together
- `docs/threat-model.md`: what is and is not defended
- `docs/features.md`: feature definitions and the decision log
- `docs/evaluation.md`: method, results and limits
- `docs/failure-modes.md`: what happens when parts fail
- `docs/static-analysis.md`: Slither findings and coverage
- `docs/deployment.md`: the Sepolia deployment
- `docs/results/`: raw outputs from evaluation, latency and deployment runs
