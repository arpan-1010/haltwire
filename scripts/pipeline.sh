#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/.."
export PRIVATE_KEY=0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80 # Anvil's public test key

command -v sqlite3 >/dev/null || { echo "sqlite3 is required"; exit 1; }
if cast block-number >/dev/null 2>&1; then echo "Port 8545 is in use. Stop Anvil first."; exit 1; fi

PIDS=()
stop_all() { for p in "${PIDS[@]:-}"; do kill "$p" 2>/dev/null; wait "$p" 2>/dev/null; done; PIDS=(); }
trap stop_all EXIT

wait_synced() { # db
  for _ in $(seq 1 600); do
    head=$(cast block-number 2>/dev/null)
    db=$(sqlite3 "$1" "SELECT COALESCE(MAX(number),0) FROM blocks;" 2>/dev/null)
    [ -n "$head" ] && [ "$head" = "$db" ] && return 0
    sleep 0.5
  done
  return 1
}

fresh_chain() {
  anvil > /tmp/haltwire-anvil.log 2>&1 &
  PIDS+=($!)
  for _ in $(seq 1 50); do cast block-number >/dev/null 2>&1 && break; sleep 0.2; done
  t1=$(cast block latest --field timestamp)
  cast rpc evm_increaseTime 3600 >/dev/null; cast rpc evm_mine >/dev/null
  t2=$(cast block latest --field timestamp)
  [ $((t2 - t1)) -ge 3600 ] || { echo "evm_increaseTime does not work on this Anvil"; exit 1; }
  bash scripts/deploy.sh > /tmp/haltwire-deploy.log 2>&1 || { echo "deploy failed"; tail -n 20 /tmp/haltwire-deploy.log; exit 1; }
  source .env.demo
}

echo "building..."
cargo build -q -p haltwire-watcher -p haltwire-ml || { echo "build failed"; exit 1; }
mkdir -p data

echo; echo "== A. training data =="
rm -f data/train.db*
fresh_chain
DB_PATH=data/train.db TARGETS="$VAULT_B,$LENDER" AMM="$AMM" START_BLOCK=1 \
  target/debug/haltwire-watcher > /tmp/haltwire-watcher-train.log 2>&1 &
PIDS+=($!)
bash scripts/traffic.sh 600 1 && bash scripts/trader_traffic.sh 300 5 || { echo "traffic failed"; exit 1; }
wait_synced data/train.db || { echo "watcher did not catch up"; exit 1; }
target/debug/haltwire-ml status data/train.db
echo "--- window_outflow_bps buckets (honest traffic):"
sqlite3 data/train.db "SELECT window_outflow_bps/250*250 AS bucket, COUNT(*) FROM observations GROUP BY 1 ORDER BY 1;"
echo "--- window_outflow alerts on honest traffic (should be none or very few):"
sqlite3 data/train.db "SELECT rule, severity, COUNT(*) FROM alerts WHERE rule='window_outflow' GROUP BY 1,2;"
echo "--- sender nonce range:"
sqlite3 data/train.db "SELECT MIN(sender_nonce), MAX(sender_nonce) FROM observations;"
stop_all
target/debug/haltwire-ml train data/train.db data/model.json || exit 1

echo; echo "== B. evaluation on a fresh chain =="
rm -f data/eval.db*
fresh_chain
DB_PATH=data/eval.db TARGETS="$VAULT_A,$VAULT_B,$LENDER" AMM="$AMM" START_BLOCK=1 \
  target/debug/haltwire-watcher > /tmp/haltwire-watcher-eval.log 2>&1 &
PIDS+=($!)
bash scripts/traffic.sh 400 123 && bash scripts/trader_traffic.sh 200 321 \
  && bash scripts/attacks.sh && bash scripts/sweep.sh && bash scripts/drain.sh || { echo "attack run failed"; exit 1; }
wait_synced data/eval.db || { echo "watcher did not catch up"; exit 1; }
target/debug/haltwire-ml status data/eval.db
echo
target/debug/haltwire-ml evaluate data/eval.db data/model.json data/labels.txt
echo "--- alerts by rule:"
sqlite3 data/eval.db "SELECT rule, severity, COUNT(*) FROM alerts GROUP BY 1,2;"
echo "--- model threshold:"
grep -o '"threshold":[0-9.]*' data/model.json
