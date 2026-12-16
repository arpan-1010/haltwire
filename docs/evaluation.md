# Evaluation Results

## Attack Detection Rules

| Attack Type | Outflow | Score | Rules | Model |
|---|---:|---:|---|---|
| stealth_op_3 | 299 | 0.7286 | false | true |
| stealth_op_4 | 399 | 0.7383 | false | true |
| stealth_borrow | 799 | 0.7525 | false | true |
| reentrancy | 10000 | 0.7686 | true | true |
| operator_drain | 5999 | 0.7555 | true | true |
| price_manip | 4843 | 0.8026 | true | true |
| sweep_op_0.5pct | 49 | 0.5917 | false | false |
| sweep_op_1pct | 99 | 0.6703 | false | false |
| sweep_op_2pct | 199 | 0.7064 | false | true |
| sweep_op_3pct | 299 | 0.7286 | false | true |
| sweep_op_5pct | 499 | 0.7524 | false | true |
| sweep_op_10pct | 999 | 0.7555 | true | true |

## Detection Performance

| Method | Detected | False Alarms per 1000 |
|---|---:|---:|
| Rules | 4/12 | 0.0 |
| Model | 10/12 | 12.9 |
| Both | 10/12 | 12.9 |

## Transaction Statistics

| Metric | Value |
|---|---:|
| Normal Transactions | 618 |
