#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/common.sh
: "${BOUNDED_ATTACKER_A:?no BOUNDED_ATTACKER_A in .env.demo, redeploy first}"
LABELS=data/labels.txt
THIEF=${USERS[5]}

fresh_account() { # name -> sets KEY and ADDR, funded from the admin
  KEY=$(cast keccak "$1")
  ADDR=$(cast wallet address --private-key "$KEY")
  send "$ADMIN" "$ADDR" --value 5ether
}

attack() { # name sender("old" or a private key) cast-send-args...
  local name=$1 sender=$2; shift 2
  local auth=(--from "$THIEF" --unlocked)
  if [ "$sender" != old ]; then auth=(--private-key "$sender"); fi
  cast rpc evm_increaseTime 7200 >/dev/null
  local hash
  hash=$(cast send "$@" "${auth[@]}" --json |
    grep -oE '"transactionHash": *"0x[0-9a-f]{64}"' | head -n1 | grep -oE '0x[0-9a-f]{64}')
  echo "$hash $name" >> "$LABELS"
  echo "sent $name"
}

# Reentrancy with tiny outflow: 4 rounds, net 3 deposits. About 60 and 300 bps of a 10 ETH vault.
attack reentry_lo  old "$BOUNDED_ATTACKER_A" "attack(uint256)" 4 --value "$(wei 20)"
attack reentry_mid old "$BOUNDED_ATTACKER_A" "attack(uint256)" 4 --value "$(wei 100)"

# Price manipulation with a tiny borrow (3 ETH): the price moves a lot, little value leaves.
attack price_mid old "$ATTACKER_PRICE" "attack(uint256,uint256,uint256)" 200ether 1ether 3ether

# The same attacks from brand-new accounts (nonce 0).
fresh_account "haltwire-fresh-attacker-reentry"
attack fresh_reentry_lo "$KEY" "$BOUNDED_ATTACKER_A" "attack(uint256)" 4 --value "$(wei 20)"
fresh_account "haltwire-fresh-attacker-price"
attack fresh_price_mid "$KEY" "$ATTACKER_PRICE" "attack(uint256,uint256,uint256)" 200ether 1ether 3ether

# Minimal outflow (under about 90 bps), so only depth or price could reveal them.
attack reentry_deep old "$BOUNDED_ATTACKER_A" "attack(uint256)" 12 --value "$(wei 1)"
attack price_tiny   old "$ATTACKER_PRICE" "attack(uint256,uint256,uint256)" 200ether "$(wei 250)" "$(wei 500)"
