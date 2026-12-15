#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/common.sh
COUNT=${1:-600}
RANDOM=${2:-1}
TOKEN=$(cast call "$LENDER" "token()(address)")

# Sets R. Avoids a subshell so the seed stays reproducible.
rand() { R=$(($1 + RANDOM % ($2 - $1 + 1))); }

for u in "${USERS[@]}"; do
  send "$u" "$VAULT_B" "deposit()" --value 30ether
  send "$u" "$TOKEN" "mint(address,uint256)" "$u" 100ether
  send "$u" "$TOKEN" "approve(address,uint256)" "$LENDER" 100ether
  send "$u" "$LENDER" "depositCollateral(uint256)" 100ether
done

for ((i = 1; i <= COUNT; i++)); do
  rand 0 5; u=${USERS[$R]}
  rand 1 100; k=$R
  if ((k <= 35)); then
    rand 100 2000; send "$u" "$VAULT_B" "deposit()" --value "$(wei $R)"
  elif ((k <= 70)); then
    rand 100 1500; send "$u" "$VAULT_B" "withdraw(uint256)" "$(wei $R)"
  elif ((k <= 72)); then # rare honest large withdrawal
    rand 5000 9000; send "$u" "$VAULT_B" "withdraw(uint256)" "$(wei $R)"
  elif ((k <= 85)); then
    rand 100 1000; send "$ADMIN" "$VAULT_B" "operatorWithdraw(address,uint256)" "$u" "$(wei $R)"
  else
    rand 50 800; send "$u" "$LENDER" "borrow(uint256)" "$(wei $R)"
  fi
  if ((i % 50 == 0)); then echo "$i/$COUNT"; fi
done