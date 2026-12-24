#!/usr/bin/env bash
# Measures how long it takes from an attack transaction being mined to the vault being paused.
# Usage: scripts/latency.sh [ROUNDS]   (default 10)
set -o pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
ROUNDS=${1:-10}
OUT=/tmp/haltwire-latency
rm -rf "$OUT"; mkdir -p "$OUT"

export RPC_URL=http://127.0.0.1:8545
export PRIVATE_KEY=0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80 # Anvil's public test key

if cast block-number >/dev/null 2>&1; then echo "Port 8545 is in use. Stop Anvil first."; exit 1; fi
command -v sqlite3 >/dev/null || { echo "sqlite3 is required"; exit 1; }

PIDS=()
cleanup() { for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null; done; }
trap cleanup EXIT

now_ms() { echo $(( $(date +%s%N) / 1000000 )); }

wait_synced() {
  for _ in $(seq 1 120); do
    head=$(cast block-number 2>/dev/null)
    db=$(sqlite3 "$DB_PATH" "SELECT COALESCE(MAX(number),0) FROM blocks;" 2>/dev/null)
    [ -n "$head" ] && [ "$head" = "$db" ] && return 0
    sleep 0.5
  done
  return 1
}

echo "building..."
cargo build -q -p haltwire-watcher -p haltwire-guardian || { echo "build failed"; exit 1; }

anvil > "$OUT/anvil.log" 2>&1 &
PIDS+=("$!")
for _ in $(seq 1 50); do cast block-number >/dev/null 2>&1 && break; sleep 0.2; done

bash scripts/deploy.sh > "$OUT/deploy.log" 2>&1 || { echo "deploy failed:"; tail -n 20 "$OUT/deploy.log"; exit 1; }
source .env.demo

export GUARDIAN_PRIVATE_KEY=$(cast keccak guardian)
GUARDIAN_ADDR=$(cast wallet address --private-key "$GUARDIAN_PRIVATE_KEY")
cast send "$GUARDIAN_ADDR" --value 1ether --private-key "$PRIVATE_KEY" >/dev/null

export DB_PATH="$OUT/haltwire.db" GUARDIAN_DB="$OUT/guardian.db"
export GUARDIAN_DAILY_LIMIT=1000
unset DISCORD_WEBHOOK_URL

TARGETS="$VAULT_A,$VAULT_B,$LENDER" AMM="$AMM" START_BLOCK=1 "$ROOT/target/debug/haltwire-watcher" > "$OUT/watcher.log" 2>&1 &
PIDS+=("$!")
wait_synced || { echo "watcher did not sync"; exit 1; }
PROTECTED="$VAULT_A,$VAULT_B,$LENDER" "$ROOT/target/debug/haltwire-guardian" > "$OUT/guardian.log" 2>&1 &
PIDS+=("$!")
sleep 3

RESULTS="$OUT/results.tsv"
printf "round\ttotal_ms\talert_s\tguardian_s\tstopped\n" > "$RESULTS"

for r in $(seq 1 "$ROUNDS"); do
  cast send "$VAULT_A" "unpause()" --private-key "$PRIVATE_KEY" >/dev/null 2>&1
  cast send "$VAULT_A" "deposit()" --value 10ether --private-key "$PRIVATE_KEY" >/dev/null
  wait_synced

  receipt=$(cast send "$ATTACKER_A" "attack()" --value 1ether --gas-limit 3000000 --private-key "$PRIVATE_KEY" --json)
  mined_ms=$(now_ms)
  mined_s=$(( mined_ms / 1000 ))
  tx=$(echo "$receipt" | grep -o '"transactionHash":"0x[0-9a-f]*"' | head -n1 | cut -d'"' -f4)

  stopped=no; total=""
  for _ in $(seq 1 600); do
    if [ "$(cast call "$VAULT_A" "paused()(bool)" 2>/dev/null)" = "true" ]; then
      total=$(( $(now_ms) - mined_ms )); stopped=yes; break
    fi
    sleep 0.05
  done

  sleep 2 # let the ledger row land
  detected=$(sqlite3 "$DB_PATH" "SELECT MIN(detected_at) FROM alerts WHERE tx_hash='$tx' AND severity='critical';")
  acted=$(sqlite3 "$GUARDIAN_DB" "SELECT at FROM actions WHERE tx_hash='$tx' ORDER BY id LIMIT 1;")
  alert_s=""; guardian_s=""
  [ -n "$detected" ] && alert_s=$(( detected - mined_s ))
  [ -n "$detected" ] && [ -n "$acted" ] && guardian_s=$(( acted - detected ))
  printf "%s\t%s\t%s\t%s\t%s\n" "$r" "${total:--}" "${alert_s:--}" "${guardian_s:--}" "$stopped" | tee -a "$RESULTS"
done

echo
awk -F'\t' 'NR>1 && $5=="yes" {print $2}' "$RESULTS" | sort -n > "$OUT/totals.txt"
n=$(wc -l < "$OUT/totals.txt")
total_rounds=$ROUNDS
echo "paused in time: $n of $total_rounds rounds (waited up to 30 s each)"
if [ "$n" -gt 0 ]; then
  awk -v n="$n" '{a[NR]=$1} END {
    p50=a[int((n+1)*0.5)]; p95=a[int(n*0.95+0.999)]; if (p95=="") p95=a[n];
    printf "time from mined attack to paused vault (ms): min %d  median %d  p95 %d  max %d\n", a[1], p50, p95, a[n]
  }' "$OUT/totals.txt"
fi
echo "per-round table: $RESULTS (alert_s and guardian_s have 1-second resolution)"
echo "note: Anvil mines instantly. On a real chain add up to one block time (12 s on Ethereum) before the watcher sees the block."