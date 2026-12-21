#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/common.sh
COUNT=${1:-40}
SEED=${2:-1}
RANDOM=$SEED

# Sets R. Avoids a subshell so the seed stays reproducible.
rand() { R=$(($1 + RANDOM % ($2 - $1 + 1))); }

for ((i = 1; i <= COUNT; i++)); do
  key=$(cast keccak "haltwire-honest-fresh-$SEED-$i")
  addr=$(cast wallet address --private-key "$key")
  send "$ADMIN" "$addr" --value 5ether            # funding comes from the admin, so the new account starts at nonce 0
  rand 100 1500; dep=$R
  cast send "$VAULT_B" "deposit()" --value "$(wei "$dep")" --private-key "$key" >/dev/null
  cast rpc evm_increaseTime "${TICK:-120}" >/dev/null
  rand 20 100; wd=$((dep * R / 100))
  cast send "$VAULT_B" "withdraw(uint256)" "$(wei "$wd")" --private-key "$key" >/dev/null
  cast rpc evm_increaseTime "${TICK:-120}" >/dev/null
  if ((i % 10 == 0)); then echo "fresh $i/$COUNT"; fi
done
