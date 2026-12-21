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
