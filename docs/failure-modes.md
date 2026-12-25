# Failure modes

What each part does when something goes wrong. Rows marked "drill" are tested by `scripts/drills.sh`, which checks them against the real contracts on a local chain (14 checks pass).

| Failure | Observed behaviour | Still missing |
|---|---|---|
| Guardian down (drill) | The vault stays unpaused. After a restart the guardian resumes from its saved cursor and pauses. | Late: the attack already happened. |
| Watcher down (drill) | The guardian warns when the watcher's heartbeat goes stale, and announces when it reports again. Missed blocks are then processed and the guardian pauses late. | No pause during the outage. |
| RPC hung (drill) | Same stale-heartbeat warning. The watcher catches up with no data loss when the RPC resumes. | No detection during the outage. |
| Guardian out of gas (drill) | The first pause fails, the ledger records `failed`, and the alert is retried. Once the guardian is funded again the retry pauses the vault and the row becomes `paused`. | The vault stays unprotected while the guardian has no gas. After the daily limit the alert is dropped. Each retry sends a Discord message, which is noisy. |
| Pause transaction stuck | The guardian reads its pending nonce and gives up on a receipt after 30 seconds, then retries. | A node that accepts but never mines would exhaust the retries. |
| Spot-price call fails (empty pool) | The watcher records a price of zero and carries on. Before this fix an unseeded pool made the watcher loop on a division-by-zero revert and stop processing blocks. | A zero price can hide a real price signal on that block. |
| LLM unavailable or erroring | The API logs the error and returns the template explanation. Only LLM answers are cached. | Template text is less detailed. |
| Guardian database missing | `/api/actions` returns an empty list and the dashboard shows no guardian actions. | The dashboard cannot tell "no actions yet" from "guardian never ran". The health banner covers the second case. |
| Heavy use of the expensive API endpoints | `/api/explain` and `/api/simulate` return 429 with a `Retry-After` header: 10 and 6 calls per minute per client by default, and 200 explanations per hour overall. | Limits are in memory and reset on restart. Behind a proxy the API needs `TRUST_FORWARDED=1` to see client addresses, which is only safe when the proxy sets the header. |

## Not covered

- Compromise of the guardian key. It can only pause one vault for 24 hours and cannot move funds, but repeated pauses are a denial of service. The daily limit caps it.
- A watcher or guardian running on the same machine as the chain node shares its failures.
- No drills yet for database corruption, disk full, or clock skew between services.
- Real mainnet or testnet conditions. All drills ran on a local chain.