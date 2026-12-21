#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/common.sh
LABELS=data/labels.txt
THIEF=${USERS[5]}

# percent of a contract's balance, in wei
share() { wei "$(awk -v b="$(cast balance "$1" --ether)" -v p="$2" 'BEGIN{printf "%d", b*p*10}')"; }

for pct in 0.5 1 2 3 5 10; do
  cast rpc evm_increaseTime 7200 >/dev/null
  hash=$(cast send "$VAULT_B" "operatorWithdraw(address,uint256)" "$THIEF" "$(share "$VAULT_B" "$pct")" \
    --from "$ADMIN" --unlocked --json |
    grep -oE '"transactionHash": *"0x[0-9a-f]{64}"' | head -n1 | grep -oE '0x[0-9a-f]{64}')
  echo "$hash sweep_op_${pct}pct" >> "$LABELS"
  echo "sent ${pct}%"
done