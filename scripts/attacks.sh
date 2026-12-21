#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/common.sh
LABELS=data/labels.txt
: >> "$LABELS"
THIEF=${USERS[5]}

# percent of a contract's balance, in wei
share() { wei "$(awk -v b="$(cast balance "$1" --ether)" -v p="$2" 'BEGIN{printf "%d", b*p*10}')"; }

attack() {
  cast rpc evm_increaseTime 7200 >/dev/null
  local name=$1 from=$2; shift 2
  local hash
  hash=$(cast send "$@" --from "$from" --unlocked --json |
    grep -oE '"transactionHash": *"0x[0-9a-f]{64}"' | head -n1 | grep -oE '0x[0-9a-f]{64}')
  echo "$hash $name" >> "$LABELS"
  echo "sent $name"
}

# Stealthy: below the rule thresholds
attack stealth_op_3 "$ADMIN" "$VAULT_B" "operatorWithdraw(address,uint256)" "$THIEF" "$(share "$VAULT_B" 3)"
attack stealth_op_4 "$ADMIN" "$VAULT_B" "operatorWithdraw(address,uint256)" "$THIEF" "$(share "$VAULT_B" 4)"
attack stealth_borrow "$THIEF" "$LENDER" "borrow(uint256)" "$(share "$LENDER" 8)"

# Loud
attack reentrancy "$THIEF" "$ATTACKER_A" "attack()" --value 1ether
attack operator_drain "$ADMIN" "$VAULT_B" "operatorWithdraw(address,uint256)" "$THIEF" "$(share "$VAULT_B" 60)"
attack price_manip "$THIEF" "$ATTACKER_PRICE" "attack(uint256,uint256,uint256)" 200ether 20ether "$(wei 50000)"