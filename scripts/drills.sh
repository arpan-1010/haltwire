#!/usr/bin/env bash
set -o pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
OUT=/tmp/haltwire-drills
rm -rf "$OUT"; mkdir -p "$OUT"

export RPC_URL=http://127.0.0.1:8545
export PRIVATE_KEY=0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80 # Anvil's public test key

if cast block-number >/dev/null 2>&1; then echo "Port 8545 is in use. Stop Anvil first."; exit 1; fi
command -v sqlite3 >/dev/null || { echo "sqlite3 is required"; exit 1; }

PIDS=()
cleanup() { for p in "${PIDS[@]}"; do kill -CONT "$p" 2>/dev/null; kill "$p" 2>/dev/null; done; }
trap cleanup EXIT

PASS=0; FAIL=0
check() {
  if [ "$2" -eq 0 ]; then echo "PASS  $1"; PASS=$((PASS+1)); else echo "FAIL  $1"; FAIL=$((FAIL+1)); fi
}

wait_log() { # pattern file seconds
  for _ in $(seq 1 $(( $3 * 2 ))); do grep -q "$1" "$2" 2>/dev/null && return 0; sleep 0.5; done
  return 1
}
wait_paused() { # true|false seconds
  for _ in $(seq 1 $(( $2 * 2 ))); do
    [ "$(cast call "$VAULT_A" "paused()(bool)" 2>/dev/null)" = "$1" ] && return 0
    sleep 0.5
  done
  return 1
}
wait_synced() {
  for _ in $(seq 1 120); do
    head=$(cast block-number 2>/dev/null)
    db=$(sqlite3 "$DB_PATH" "SELECT COALESCE(MAX(number),0) FROM blocks;" 2>/dev/null)
    [ -n "$head" ] && [ "$head" = "$db" ] && return 0
    sleep 0.5
  done
  return 1
}
reset() {
  cast send "$VAULT_A" "unpause()" --private-key "$PRIVATE_KEY" >/dev/null
  cast send "$VAULT_A" "deposit()" --value 10ether --private-key "$PRIVATE_KEY" >/dev/null
}
attack() {
  cast send "$ATTACKER_A" "attack()" --value 1ether --gas-limit 3000000 --private-key "$PRIVATE_KEY" >/dev/null
}
clear_log() { : > "$OUT/guardian.log"; }

echo "building..."
cargo build -q -p haltwire-watcher -p haltwire-guardian || { echo "build failed"; exit 1; }

anvil > "$OUT/anvil.log" 2>&1 &
ANVIL=$!; PIDS+=("$ANVIL")
for _ in $(seq 1 50); do cast block-number >/dev/null 2>&1 && break; sleep 0.2; done

bash scripts/deploy.sh > "$OUT/deploy.log" 2>&1 || { echo "deploy failed:"; tail -n 20 "$OUT/deploy.log"; exit 1; }
source .env.demo

export GUARDIAN_PRIVATE_KEY=$(cast keccak guardian)
GUARDIAN_ADDR=$(cast wallet address --private-key "$GUARDIAN_PRIVATE_KEY")
cast send "$GUARDIAN_ADDR" --value 1ether --private-key "$PRIVATE_KEY" >/dev/null

export DB_PATH="$OUT/haltwire.db" GUARDIAN_DB="$OUT/guardian.db"
export GUARDIAN_DAILY_LIMIT=10 WATCHER_STALE_SECS=5
unset DISCORD_WEBHOOK_URL

start_watcher() {
  TARGETS="$VAULT_A,$VAULT_B,$LENDER" AMM="$AMM" START_BLOCK=1 "$ROOT/target/debug/haltwire-watcher" >> "$OUT/watcher.log" 2>&1 &
  WATCHER=$!; PIDS+=("$WATCHER")
}
start_guardian() {
  PROTECTED="$VAULT_A,$VAULT_B,$LENDER" "$ROOT/target/debug/haltwire-guardian" >> "$OUT/guardian.log" 2>&1 &
  GUARDIAN=$!; PIDS+=("$GUARDIAN")
}

start_watcher
wait_synced; check "watcher caught up after deploy" $?
start_guardian
sleep 3

echo; echo "== Control: normal automatic pause =="
attack
wait_paused true 20; check "guardian pauses after an attack" $?

echo; echo "== Drill 1: guardian down =="
reset; wait_synced; clear_log
kill "$GUARDIAN"; wait "$GUARDIAN" 2>/dev/null
attack; wait_synced
[ "$(cast call "$VAULT_A" "paused()(bool)")" = "false" ]; check "vault stays unpaused while the guardian is down" $?
start_guardian
wait_paused true 30; check "guardian pauses after restart (cursor was saved)" $?

echo; echo "== Drill 2: watcher down =="
reset; wait_synced; clear_log
kill "$WATCHER"; wait "$WATCHER" 2>/dev/null
attack
wait_log "has not reported" "$OUT/guardian.log" 20; check "guardian warns that the watcher is silent" $?
[ "$(cast call "$VAULT_A" "paused()(bool)")" = "false" ]; check "vault stays unpaused while the watcher is down" $?
start_watcher
wait_log "reporting again" "$OUT/guardian.log" 30; check "guardian announces the watcher recovered" $?
wait_paused true 40; check "missed blocks are processed and the guardian pauses late" $?

echo; echo "== Drill 3: RPC hung =="
reset; wait_synced; clear_log
kill -STOP "$ANVIL"
wait_log "has not reported" "$OUT/guardian.log" 20; check "guardian warns while the RPC is hung" $?
kill -CONT "$ANVIL"
wait_log "reporting again" "$OUT/guardian.log" 30; check "guardian announces recovery after the RPC resumes" $?
wait_synced; check "watcher catches up with no data loss" $?

echo; echo "== Drill 4: guardian out of gas =="
reset; wait_synced; clear_log
cast rpc anvil_setBalance "$GUARDIAN_ADDR" 0x0 >/dev/null
attack
wait_log "Guardian: failed" "$OUT/guardian.log" 40; check "guardian records a failed pause" $?
[ "$(cast call "$VAULT_A" "paused()(bool)")" = "false" ]; check "vault stays unpaused after the failure" $?
cast rpc anvil_setBalance "$GUARDIAN_ADDR" 0xde0b6b3a7640000 >/dev/null
wait_paused true 60; check "guardian retries and pauses once it has gas" $?
sleep 2 # let the guardian write its final ledger row before cleanup kills it

echo; echo "passed: $PASS  failed: $FAIL   (logs in $OUT)"
[ "$FAIL" -eq 0 ]
