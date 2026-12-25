#!/usr/bin/env bash
# Deploys one guarded vault to Sepolia, verifies it on Etherscan and checks the pause roles on-chain.
# Needs SEPOLIA_RPC_URL, SEPOLIA_PRIVATE_KEY, SEPOLIA_DEPLOYER and ETHERSCAN_API_KEY in .env.
set -euo pipefail
cd "$(dirname "$0")/.."
set -a; source .env; set +a
: "${SEPOLIA_RPC_URL:?missing in .env}" "${SEPOLIA_PRIVATE_KEY:?missing in .env}" "${SEPOLIA_DEPLOYER:?missing in .env}" "${ETHERSCAN_API_KEY:?missing in .env}"
RPC=$SEPOLIA_RPC_URL
mkdir -p docs/results
OUT=docs/results/sepolia.txt

[ "$(cast chain-id --rpc-url "$RPC")" = "11155111" ] || { echo "SEPOLIA_RPC_URL is not Sepolia"; exit 1; }
BAL=$(cast balance "$SEPOLIA_DEPLOYER" --rpc-url "$RPC" --ether)
awk -v b="$BAL" 'BEGIN { exit !(b >= 0.03) }' || { echo "Deployer has $BAL ETH. Need at least 0.03. Use a faucet first."; exit 1; }

# A separate guardian wallet, generated once and kept in .env (never echoed).
if [ -z "${SEPOLIA_GUARDIAN_KEY:-}" ]; then
  out=$(cast wallet new)
  SEPOLIA_GUARDIAN_KEY=$(echo "$out" | awk '/Private key/{print $3}')
  SEPOLIA_GUARDIAN=$(echo "$out" | awk '/Address/{print $2}')
  [ -n "$(tail -c1 .env)" ] && echo >> .env
  { echo "SEPOLIA_GUARDIAN_KEY=$SEPOLIA_GUARDIAN_KEY"; echo "SEPOLIA_GUARDIAN=$SEPOLIA_GUARDIAN"; } >> .env
  unset out
fi
: "${SEPOLIA_GUARDIAN:=$(cast wallet address --private-key "$SEPOLIA_GUARDIAN_KEY")}"

GBAL=$(cast balance "$SEPOLIA_GUARDIAN" --rpc-url "$RPC" --ether)
if awk -v b="$GBAL" 'BEGIN { exit !(b < 0.005) }'; then
  echo "funding the guardian with 0.01 ETH for gas..."
  cast send "$SEPOLIA_GUARDIAN" --value 0.01ether --private-key "$SEPOLIA_PRIVATE_KEY" --rpc-url "$RPC" >/dev/null
else
  echo "guardian already has $GBAL ETH, not funding again"
fi

echo "deploying the vault..."
cd contracts
PRIVATE_KEY=$SEPOLIA_PRIVATE_KEY GUARDIAN_ADDRESS=$SEPOLIA_GUARDIAN \
  forge script script/DeploySepolia.s.sol --rpc-url "$RPC" --broadcast --gas-estimate-multiplier 1000 | tee /tmp/sepolia-deploy.log
VAULT=$(awk '/SEPOLIA_VAULT/{print $2}' /tmp/sepolia-deploy.log | tail -n1)
[ -n "$VAULT" ] || { echo "could not read the vault address from the deploy output"; exit 1; }
cd ..

echo "verifying on Etherscan (this can take a minute)..."
ARGS=$(cast abi-encode "constructor(address,address,uint256)" "$SEPOLIA_DEPLOYER" "$SEPOLIA_GUARDIAN" 1000)
VERIFIED=no
for attempt in 1 2 3; do
  if (cd contracts && forge verify-contract "$VAULT" src/VulnerableVault.sol:VulnerableVault \
        --chain sepolia --etherscan-api-key "$ETHERSCAN_API_KEY" --constructor-args "$ARGS" --watch); then
    VERIFIED=yes; break
  fi
  echo "verify attempt $attempt failed, retrying in 20 s"; sleep 20
done

echo "checking the roles on-chain..."
PASS=0; FAIL=0
check() { if [ "$2" -eq 0 ]; then echo "PASS  $1"; PASS=$((PASS+1)); else echo "FAIL  $1"; FAIL=$((FAIL+1)); fi; }

[ "$(cast call "$VAULT" "paused()(bool)" --rpc-url "$RPC")" = "false" ]; check "vault starts unpaused" $?
GUARDIAN_ROLE=$(cast call "$VAULT" "GUARDIAN_ROLE()(bytes32)" --rpc-url "$RPC")
[ "$(cast call "$VAULT" "hasRole(bytes32,address)(bool)" "$GUARDIAN_ROLE" "$SEPOLIA_GUARDIAN" --rpc-url "$RPC")" = "true" ]; check "guardian wallet holds the guardian role" $?
if cast call "$VAULT" "unpause()" --from "$SEPOLIA_GUARDIAN" --rpc-url "$RPC" >/dev/null 2>&1; then r=1; else r=0; fi
check "guardian cannot unpause" $r

PAUSE_TX=$(cast send "$VAULT" "pause()" --private-key "$SEPOLIA_GUARDIAN_KEY" --rpc-url "$RPC" --json | grep -o '"transactionHash":"0x[0-9a-f]*"' | head -n1 | cut -d'"' -f4)
[ "$(cast call "$VAULT" "paused()(bool)" --rpc-url "$RPC")" = "true" ]; check "guardian pause takes effect" $?
UNPAUSE_TX=$(cast send "$VAULT" "unpause()" --private-key "$SEPOLIA_PRIVATE_KEY" --rpc-url "$RPC" --json | grep -o '"transactionHash":"0x[0-9a-f]*"' | head -n1 | cut -d'"' -f4)
[ "$(cast call "$VAULT" "paused()(bool)" --rpc-url "$RPC")" = "false" ]; check "admin unpause takes effect" $?

{
  echo "Haltwire Sepolia deployment ($(date -u +%Y-%m-%dT%H:%M:%SZ))"
  echo "vault:      $VAULT"
  echo "admin:      $SEPOLIA_DEPLOYER"
  echo "guardian:   $SEPOLIA_GUARDIAN"
  echo "verified:   $VERIFIED"
  echo "pause tx:   $PAUSE_TX"
  echo "unpause tx: $UNPAUSE_TX"
  echo "https://sepolia.etherscan.io/address/$VAULT#code"
  echo "checks passed: $PASS failed: $FAIL"
} | tee "$OUT"
[ "$FAIL" -eq 0 ]