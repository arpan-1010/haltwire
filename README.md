<p align="center">
  <img src="docs/assets/haltwire-logo.png" alt="Haltwire" width="420">
</p>

# Haltwire

Haltwire watches DeFi contracts for exploit-like transactions and automatically pauses a protected contract when it sees a critical one. It is a research prototype that runs on a local Anvil chain.

It has four parts:

- **Watcher** (Rust). Traces every block, computes features per transaction (outflow share, reentrancy depth, price move, operator withdrawals, rolling-window outflow, sender nonce) and stores them in SQLite.
- **Rules and model.** Hand-written rules raise alerts. An Isolation Forest trained on honest traffic adds warnings for patterns the rules miss. The model never pauses anything on its own.
- **Guardian** (Rust). Pauses protected contracts on **critical** alerts only: 24 hour pause, daily limit, retries, and a warning if the watcher goes silent.
- **Dashboard** (Next.js and Bun) and API (Rust). Alerts, incidents, a timeline of guardian actions, plain-language explanations (optional LLM), and a Simulate attack panel for the lab chain.

## Try it

You need Foundry (`anvil`, `cast`, `forge`), Rust, Bun, `sqlite3` and `curl`.

```bash
bash scripts/demo.sh
```

Open http://localhost:3000, click a Simulate attack button, and watch the alert and the pause appear. Ctrl-C stops everything. Add `WITH_TRAFFIC=1` to send honest transactions first.

Optional: put `LLM_BASE_URL`, `LLM_MODEL` and `LLM_API_KEY` in a `.env` file at the repo root for LLM explanations. Without them the API uses a template. Never commit `.env`.

## Checks

```bash
cargo test --workspace            # Rust unit tests
(cd contracts && forge test)      # contract tests, 26
(cd dashboard && bun test lib)    # dashboard logic tests
bash scripts/drills.sh            # failure drills: guardian down, watcher down, RPC hung, out of gas
bash scripts/latency.sh 10        # time from attack to pause
bash scripts/pipeline.sh          # train, evaluate, write results
```

## Results so far

All numbers are from the local lab with synthetic attacks and synthetic honest traffic. Details and caveats are in `docs/evaluation.md`.

- Rules alone: 8 of 31 attack variants caught, 0 false alarms in 678 honest transactions. They miss small and slow attacks by design.
- Rules plus the model, scored live: roughly 19 to 23 of 31 caught, with 4 to 7 false alarms per 1000 honest transactions. The spread comes from run-to-run variation, so read it as a range.
- Ten variants are caught by neither: the smallest reentrancy attacks, operator sweeps of 2% or less, and slow drains.
- A real mainnet hack was replayed on a free-tier archive fork: the 2023-07-30 Curve pETH-ETH pool exploit was flagged critical by the rules, and the model also flagged it.
- Time from a mined attack to a paused vault on the lab chain: median 735 ms over 10 runs. A real chain adds up to one block time before the watcher can see the block.

## Known limits

- **The first attack transaction is never stopped.** The guardian reacts after the fact. What it prevents is the follow-up transactions.
- **False alarms on real honest traffic are unmeasured.** The only real pool replayed was too quiet to tell. The lab number comes from synthetic traffic.
- **Tracing needs a trace-capable node.** Free RPC tiers do not offer `debug_traceTransaction`, so the live demo uses local Anvil. A Sepolia deploy would cover the contracts only.
- **Not audited.** The lab contracts are deliberately vulnerable. Do not use them with real funds.
- **Public testnet:** one guarded vault is deployed and verified on Sepolia, with the pause roles checked on-chain. See `docs/deployment.md`.

## Documents

- `docs/architecture.md`: how the pieces fit
- `docs/threat-model.md`: what is and is not defended
- `docs/features.md`: feature definitions and the decision log
- `docs/evaluation.md`: method and results
- `docs/failure-modes.md`: what happens when parts fail
- `docs/static-analysis.md`: Slither and coverage
- `docs/results/`: raw outputs from evaluation runs