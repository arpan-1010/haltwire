#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../contracts"
: "${PRIVATE_KEY:?set PRIVATE_KEY to an Anvil key}"
forge script script/DeployDemo.s.sol --rpc-url http://127.0.0.1:8545 --broadcast | tee /tmp/deploy.log
awk 'NF==2 && $1 ~ /^[A-Z_]+$/ && $2 ~ /^0x/ && length($2)==42 {print "export "$1"="$2}' \
  /tmp/deploy.log > ../.env.demo