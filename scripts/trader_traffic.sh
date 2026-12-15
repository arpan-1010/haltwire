#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/common.sh
: "${TRADER:?no TRADER in .env.demo, redeploy first}"
COUNT=${1:-300}
RANDOM=${2:-5}
TOKEN=$(cast call "$LENDER" "token()(address)")

# Sets R. Avoids a subshell so the seed stays reproducible.
rand() { R=$(($1 + RANDOM % ($2 - $1 + 1))); }

# One-time setup. The extra lender ETH keeps its balance healthy for the attack script.
send "$ADMIN" "$LENDER" --value 50ether
send "$ADMIN" "$TRADER" --value 1000ether
send "$ADMIN" "$TOKEN" "mint(address,uint256)" "$TRADER" 3000ether
send "$ADMIN" "$TRADER" "approveAll()"
send "$ADMIN" "$TRADER" "deposit(uint256)" 400ether

for ((i = 1; i <= COUNT; i++)); do
  price=$(cast call "$AMM" "spotPrice()(uint256)" | awk '{print $1}')
  rand 1 100; k=$R
  # Mean reversion keeps the pool price near 1.
  if ((price > 1000000000000000000)); then up=30; else up=70; fi
  if ((k <= up)); then buy=true; else buy=false; fi

  rand 1 100
  if ((R <= 3)); then rand 6000 9000; else rand 100 3000; fi # 3% large trades
  swap=$(wei $R)
  rand 10 120; borrow=$(wei $R)
  rand 1 100
  if ((R <= 15)); then rand 1000 5000; topup=$(wei $R); else topup=0; fi # 15% reentrant top-ups
  rand 0 5; u=${USERS[$R]}

  send "$u" "$TRADER" "swapAndBorrow(bool,uint256,uint256,uint256)" "$buy" "$swap" "$borrow" "$topup" \
    || echo "skipped $i"
  if ((i % 50 == 0)); then echo "$i/$COUNT"; fi
done