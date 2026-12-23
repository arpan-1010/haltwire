# Features

| Feature | Meaning | Used by rules | Used by model |
|---|---|---|---|
| outflow_bps | Net outflow of one transaction, share of the balance before it | yes | yes |
| reentry_depth | Deepest nested call into the contract | yes | yes |
| price_move_bps | Largest pool price move seen in the block so far | yes | yes |
| operator_withdrawal | A privileged withdrawal event occurred | yes | yes |
| window_outflow_bps | Net outflow over the trailing window (default 1 hour), share of the balance at the window start | yes | yes |
| sender_nonce | The sender's transaction count. A weak proxy for account age, not the age itself. Misleading for smart wallets. | no | no (stored only) |

## Notes
- The window's opening balance is estimated as balance now plus earlier outflows minus earlier inflows.
  It is exact only if every flow went through observed transactions.
- In the lab, chain time advances 120 s per honest transaction and 2 hours between labelled attacks.
  These spacings are assumptions, so results depend on them.
- sender_nonce is recorded but kept out of the model. Every lab attacker is an old account,
  so the lab cannot show whether it helps. A fresh-account attack is planned before deciding.

## Decision log
- sender_nonce is a model input (6 features). Rule fixed before the run: adopt if mean detections with the nonce beat
  the mean without it by more than the larger standard deviation, with no more false alarms.
  20 seeds, one 29-attack set: 20.4 (sd 2.1) with, 17.3 (sd 1.1) without. False alarms 13.6 vs 15.4 per 1,000.
  The rule was met, but the evidence is weak. The fresh-vs-old twin test showed no effect, and in this lab the nonce
  rises as a run progresses, so an unusual nonce may only mean "late in the run". Treat as unproven.
- Window rule thresholds come from training data. Honest traffic reached 1000 bps in 0.96% of rows (maximum under 1500),
  so warning is 1000, critical is 2000, and the transaction itself must take funds out.
  Consequence: rules cannot pause on a 1%-per-5-minutes drain (it peaks near 1134 bps in 12 steps).
  The on-chain limiter is the hard stop for that case.
- Replication (new eval seeds, 31 attacks, 3 seeds): detected 22.0 with the nonce vs 18.3 without, false alarms 15.2 both.
  Fresh-account twins score about 0.023 lower with the nonce, so it is not detecting new accounts. Mechanism unknown.
  Decide for the final model after real-transaction data (9e).
- Replication (new eval seeds, 31 attacks, 3 seeds): detected 22.0 with the nonce vs 18.3 without, false alarms 15.2 both.
  Fresh-account twins score about 0.023 lower with the nonce, so it is not detecting new accounts. Mechanism unknown.
  Decide for the final model after real-transaction data (9e).
