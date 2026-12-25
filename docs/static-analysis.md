# Static analysis and coverage

## Method

Slither 102 detectors, run from `contracts/`:

```bash
slither . --filter-paths "lib/|test/|script/"                                  # everything: 26 results
slither . --filter-paths "lib/|test/|script/|Vulnerable|attackers/|mocks/"     # defensive code only: 3 results
```

Saved output: `data/slither-all.txt` and `data/slither-defence.txt`.

Most of the repository is deliberately vulnerable lab code (vaults, a lender, attackers, mocks) that exists to be attacked. Findings in it are expected and are listed below so nobody mistakes them for surprises. The code that matters for the product is `Guarded.sol` and `OutflowLimiter.sol`, which is why the second run excludes the lab contracts.

## Defensive code (`Guarded.sol`, `OutflowLimiter.sol`): 3 results, none need a fix

| Detector | Where | Verdict |
|---|---|---|
| timestamp | `Guarded.paused()` | Intended. The guardian's pause expires after 24 hours. A validator can shift `block.timestamp` by seconds, which does not matter against a 24 hour window. |
| timestamp | `OutflowLimiter._consumeOutflow()` | Intended. The outflow window is 1 hour. Seconds of skew do not matter. |
| incorrect-equality | `OutflowLimiter._consumeOutflow()`, `windowStart == 0` | Safe. `0` is only the "no window started yet" sentinel. The value is never the result of arithmetic, so the strict equality cannot be manipulated. |

## Lab contracts: expected findings

| Detector | Where | Why it is there |
|---|---|---|
| arbitrary-send-eth | `VulnerableVault.operatorWithdraw` | The flaw is deliberate: one operator key can move everyone's funds. The operator-abuse scenario depends on it. |
| arbitrary-send-eth | `MockFlashLender.flashLoan` | Sends ETH to the caller, which is how a flash loan works. Lab mock. |
| reentrancy-eth | `VulnerableVault.withdraw` | The bug is deliberate: balance is updated after the external call. The reentrancy scenario depends on it. |
| divide-before-multiply | `VulnerableLender.borrow` | Rounding error of at most a few wei. The lender is deliberately naive about the spot price, which is the real flaw. |
| unused-return | `PriceAttacker`, `BenignTrader` | Ignored return values of `approve` and swap calls. The lab token reverts on failure instead of returning false. |
| reentrancy-benign, reentrancy-events | `BenignTrader`, lender, vault, AMM | State or events written after an external call in lab code. |
| low-level-calls | vault, lender, AMM, `PriceAttacker` | Needed to send ETH and to give attackers a reentrancy hook. |

Do not deploy any of the lab contracts with real funds.

## Coverage

`forge coverage --no-match-coverage "test|script|lib"`, 26 tests passing:

| | Lines | Statements | Branches | Functions |
|---|---|---|---|---|
| `Guarded.sol` | 100% (18/18) | 100% (20/20) | 100% (4/4) | 100% (5/5) |
| `OutflowLimiter.sol` | 100% (12/12) | 100% (15/15) | 100% (4/4) | 100% (2/2) |
| All of `src/` | 99.33% (148/149) | 94.56% (139/147) | 63.64% (14/22) | 100% (34/34) |

The untested branches and the one untested line are all revert paths in lab contracts (`VulnerableLender`, `PriceAttacker`, `MockAMM`, `MockFlashLender`). They do not affect the defensive code.

## Not done

- No manual audit or formal verification. Static analysis and tests only.
- Only the pause logic and outflow limiter are production-style code. Anyone adopting them in a real protocol needs their own review.