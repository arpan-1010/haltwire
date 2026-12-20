# Evaluation

## Setup
- Chain: local Anvil. Contracts: deliberately vulnerable vault and lender.
- Model: Isolation Forest, 4 features (outflow, reentry depth, price move, operator flag).
- Training: <N> normal transactions from scripted users and a benign trader contract
  (15% reentrant top-ups, 3% large swaps). Threshold <value> at the 99th percentile of a held-out fifth.
- Evaluation: fresh chain, new random seeds, 618 normal transactions, 12 labelled attacks.
- Rules were changed once after seeing a first evaluation (reentrancy and price criticals now
  require outflow of at least 5%). The numbers below are from a run made after that change.

## Results
| Method | Detected | False alarms per 1,000 |
|---|---|---|
| Rules | 4/12 | 0.0 |
| Model | 10/12 | 12.9 |
| Both | 10/12 | 12.9 |

| Attack | Outflow (bps) | Rules | Model |
|---|---|---|---|
| stealth_op_3 | 299 | no | yes |
| stealth_op_4 | 399 | no | yes |
| stealth_borrow | 799 | no | yes |
| reentrancy | 10000 | yes | yes |
| operator_drain | 5999 | yes | yes |
| price_manip | 4843 | yes | yes |
| sweep 0.5% | 49 | no | no |
| sweep 1% | 99 | no | no |
| sweep 2% | 199 | no | yes |
| sweep 3% | 299 | no | yes |
| sweep 5% | 499 | no | yes |
| sweep 10% | 999 | yes | yes |

Warnings on honest traffic: 37 reentrancy and 7 price_move (they alert but never pause).

## Limits
- Detection stops between 99 and 199 bps for the model and at 500 bps for the rules.
  A patient attacker below about 1.5% per transaction evades both. Only the on-chain limit applies.
- The model's false alarms come from 8 transactions, so the figure is imprecise.
- I chose the attack sizes. Attacks with large outflow dominate the set.
- Reentrancy and price attacks with small outflow are untested.
- Features other than outflow and the operator flag add little: the model flags what is
  outside its training range.
- The guardian pauses only on rule criticals, so it would have stopped 4 of 12 attacks,
  and none of the first transactions of single-transaction attacks.