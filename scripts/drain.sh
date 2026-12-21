#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/common.sh
LABELS=data/labels.txt
THIEF=${USERS[5]}

# percent of a contract's balance, in wei
share() { wei "$(awk -v b="$(cast balance "$1" --ether)" -v p="$2" 'BEGIN{printf "%d", b*p*10}')"; }

cast rpc evm_increaseTime 7200 >/dev/null
for k in $(seq 1 12); do
  hash=$(cast send "$VAULT_B" "operatorWithdraw(address,uint256)" "$THIEF" "$(share "$VAULT_B" 1)" \
    --from "$ADMIN" --unlocked --json |
    grep -oE '"transactionHash": *"0x[0-9a-f]{64}"' | head -n1 | grep -oE '0x[0-9a-f]{64}')
  echo "$hash slowdrain_$(printf '%02d' "$k")" >> "$LABELS"
  cast rpc evm_increaseTime 300 >/dev/null
  echo "sent slow drain $k/12"
done
