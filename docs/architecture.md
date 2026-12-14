# Haltwire Architecture

## Data flow
```mermaid
flowchart LR
    C["Contracts with outflow limit"] --> W["haltwire-watcher"]
    W --> DB[("SQLite")]
    W --> R["Rules (haltwire-core)"]
    W --> M["Model (haltwire-ml)"]
    R --> D["Decision"]
    M --> D
    D --> G["haltwire-guardian"]
    G -->|"pause()"| C
    D --> N["Discord alert"]
    DB --> API["haltwire-api"]
    API --> UI["Dashboard"]
    API --> L["LLM explanation"]
```

## Defence layers
1. On-chain outflow limit: acts inside the attacking transaction.
2. Rules: deterministic, explainable baseline.
3. Isolation Forest: flags unusual behaviour.
4. Guardian: pauses to stop follow-up transactions.
5. LLM: explains only.

## Components
| Component | Responsibility |
|---|---|
| haltwire-core | Shared types, features, rules |
| haltwire-watcher | Blocks, traces, reorgs, storage |
| haltwire-ml | Training and scoring |
| haltwire-guardian | Holds its key, sends pause, daily limit |
| haltwire-api | Read-only API for the dashboard |

## Decisions
- A limit breach reverts, so it cannot also set a paused flag. The watcher must treat reverted transactions as signals.
- The outflow counter is updated before any external call.
- Any critical rule may pause. A model score alone only alerts until measured false alarms justify more.
- Starting limit: 10% of the window's opening balance per hour. Tune later.

## Metrics
- Detection rate per attack type
- False alarms per 1,000 transactions
- Time from block to alert, and to confirmed pause
- Attacks stopped: attacker gains nothing
- Value saved: share of at-risk funds retained