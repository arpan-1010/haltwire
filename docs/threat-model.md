# Haltwire Threat Model

## Assets
- ETH and tokens held by protected contracts
- Admin key and guardian key
- Integrity of alerts and stored events

## Actors and trust
| Actor | Trust | Can do |
|---|---|---|
| User | Untrusted | Deposit, withdraw, borrow |
| Attacker | Hostile | Deploy contracts, use flash loans, craft any calldata |
| Guardian bot | Limited | Pause only |
| Admin (multisig in production) | Trusted | Unpause, re-arm guardian, manage roles |
| RPC provider | Partly trusted | May lag, fail or reorganise |
| LLM | Untrusted | Writes explanations only |

## Attack 1: Reentrancy
The vault sends ETH before it sets the caller's balance to zero.

```mermaid
sequenceDiagram
    participant A as Attacker contract
    participant V as Vault
    A->>V: deposit 1 ETH
    A->>V: withdraw()
    loop while the vault has funds
        V->>A: send 1 ETH
        A->>V: withdraw() again
    end
    V->>V: set balance to 0 (too late)
```

Defences: checks-effects-interactions, reentrancy guard, outflow limit.
Signals: deep call stack, repeated calls, large share of TVL leaving.

## Attack 2: Price manipulation
The lender values collateral using the spot price of one AMM pool.

```mermaid
sequenceDiagram
    participant A as Attacker
    participant P as AMM pool
    participant L as Lender
    A->>A: take flash loan
    A->>P: large swap moves the price up
    A->>L: deposit collateral
    L->>P: read spot price
    A->>L: borrow too much
    A->>P: swap back
    A->>A: repay flash loan and keep profit
```

Defences: time-weighted or independent oracle, borrow and outflow limits.
Signals: large price change inside one transaction, borrow right after a swap.

## Attack 3: Abnormal withdrawals
A stolen operator key withdraws funds with valid signatures.

```mermaid
sequenceDiagram
    participant A as Attacker with stolen key
    participant V as Vault
    participant H as Haltwire
    A->>V: operatorWithdraw(large amount)
    V-->>H: event in new block
    H->>V: pause()
    A->>V: operatorWithdraw() again
    V-->>A: revert, paused
```

Defences: outflow limit, multisig, pause.
Signals: unusual size, frequency, recipient or time.

## Threats against Haltwire itself
| Threat | Mitigation |
|---|---|
| Stolen guardian key freezes the protocol | Guardian pause expires after 24 h and the guardian stays disarmed until the admin re-arms it |
| Attacker fills the outflow limit to block users | Admin can adjust limits, document the trade-off |
| Bot or RPC is down | On-chain limit still applies, heartbeat alert |
| Reorg removes an event | Track block hashes and roll back |
| Prompt injection through on-chain text | LLM has no tools and no pause authority |
| Model poisoned by slow, small drains | Fixed rules and on-chain limit, curated training data |

## Out of scope
Consensus attacks, compromised compiler, stolen admin multisig, mainnet funds.

## Limits
- A reactive pause cannot undo a confirmed transaction.
- Getting ahead of a pending attack is never guaranteed.
- Draining slowly below the limit can evade the on-chain check.
- A large deposit before a new window raises the limit for that window.
- Depositors above the limit must withdraw over several windows.- Slow drains are partly covered: a window rule flags net outflow above 10% of the opening balance
  within one hour. An attacker who stays below that rate, or spreads over longer than the window, still evades it.
- Update: the window rule is warning-only for slow drains below 20% per hour. Honest lab traffic reaches 10% per hour
  in about 1% of transactions, so a 10% critical threshold would pause honest users.
