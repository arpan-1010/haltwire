# Sepolia deployment

One deliberately vulnerable vault is deployed on Ethereum Sepolia (chain id 11155111) to show the on-chain half of Haltwire on a public network: roles, the 24 hour guardian pause and the admin unpause. The watcher and the detection pipeline are not run on Sepolia. They need `debug_traceTransaction`, which the free RPC tier does not provide, so detection is demonstrated on a local Anvil chain.

| | |
|---|---|
| Vault | `0xDe9C66Dc5B354654188C2D865A1EF26909779E81` (verified source on Etherscan) |
| Admin | `0xB704f24B145B5F6955Be6D07582d6330925b91a0` (throwaway wallet) |
| Guardian | `0x961c81169C6e8d71Cd9C4a84c06730C47D417128` (separate throwaway wallet) |
| Settings | outflow limit 10% per hour, 0.01 test ETH deposited |
| Pause tx | `0xe8ed5fdf3316802333a139121e0be8039b2a35d1974eccf1ec07c54140f0f491` |
| Unpause tx | `0xa76c46ac1e5d829c11fc287fa96328753fe98b3e395d085174180ac3750c72d5` |

https://sepolia.etherscan.io/address/0xDe9C66Dc5B354654188C2D865A1EF26909779E81#code

## Reproduce

Put `SEPOLIA_RPC_URL`, `SEPOLIA_PRIVATE_KEY`, `SEPOLIA_DEPLOYER` and `ETHERSCAN_API_KEY` in `.env` (never commit it), fund the deployer with about 0.03 Sepolia ETH, then run `bash scripts/sepolia.sh`. It deploys, verifies, and runs five on-chain checks. Output is saved to `docs/results/sepolia.txt`.

## What the checks show

- The vault starts unpaused.
- The guardian wallet holds the guardian role.
- The guardian cannot unpause (only the admin can).
- A guardian pause takes effect immediately.
- An admin unpause takes effect.

## Things worth knowing

- **Gas.** The first two attempts failed with "contract creation code storage out of gas". Foundry estimated about 1.4 million gas for the vault deploy, but the deploy that succeeded used 9,762,663 gas. I did not identify the cause. If you deploy anything similar to Sepolia with Foundry 1.5.1, raise `--gas-estimate-multiplier` (the script uses 1000, about 10 times the estimate). Unused gas is refunded, and Sepolia gas is nearly free.
- **Guardian key.** The local demo derives its guardian key from a public string. That key must never guard a public network, so the Sepolia guardian is a freshly generated wallet.
- **The vault is deliberately vulnerable.** It holds 0.01 test ETH. Do not copy it into anything holding real funds.