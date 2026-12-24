#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/.."
export PRIVATE_KEY=0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80 # Anvil's public test key
ML=target/debug/haltwire-ml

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
bash scripts/traffic.sh 600 1 && bash scripts/trader_traffic.sh 300 5 && bash scripts/fresh_traffic.sh 60 7 \
  || { echo "traffic failed"; exit 1; }
wait_synced data/train.db || { echo "watcher did not catch up"; exit 1; }
$ML status data/train.db
echo "--- honest sender nonce buckets:"
sqlite3 data/train.db "SELECT CASE WHEN sender_nonce < 2 THEN '0-1' WHEN sender_nonce < 10 THEN '2-9' ELSE '10+' END AS bucket, COUNT(*) FROM observations GROUP BY 1 ORDER BY 1;"
stop_all
for seed in 42 43 44; do
  SEED=$seed $ML train data/train.db data/model-s$seed.json || exit 1
  NO_NONCE=1 SEED=$seed $ML train data/train.db data/model-nononce-s$seed.json || exit 1
done
cp data/model-s42.json data/model.json

echo; echo "== B. evaluation on a fresh chain =="
rm -f data/eval.db*
: > data/labels.txt
fresh_chain
MODEL_PATH=data/model-s42.json DB_PATH=data/eval.db TARGETS="$VAULT_A,$VAULT_B,$LENDER" AMM="$AMM" START_BLOCK=1 \
  target/debug/haltwire-watcher > /tmp/haltwire-watcher-eval.log 2>&1 &
PIDS+=($!)
bash scripts/traffic.sh 400 888 && bash scripts/trader_traffic.sh 200 999 && bash scripts/fresh_traffic.sh 30 13 \
  && bash scripts/small_attacks.sh && bash scripts/attacks.sh && bash scripts/sweep.sh && bash scripts/drain.sh \
  || { echo "attack run failed"; exit 1; }
wait_synced data/eval.db || { echo "watcher did not catch up"; exit 1; }
$ML status data/eval.db

echo; echo "=== seed 42, WITH nonce (full table) ==="
$ML evaluate data/eval.db data/model-s42.json data/labels.txt
echo; echo "=== seed 42, WITHOUT nonce (full table) ==="
NO_NONCE=1 $ML evaluate data/eval.db data/model-nononce-s42.json data/labels.txt

echo; echo "=== summary across seeds ==="
for seed in 42 43 44; do
  echo "--- seed $seed WITH nonce";    $ML evaluate data/eval.db data/model-s$seed.json data/labels.txt | tail -n 5
  echo "--- seed $seed WITHOUT nonce"; NO_NONCE=1 $ML evaluate data/eval.db data/model-nononce-s$seed.json data/labels.txt | tail -n 5
done
echo; echo "--- alerts by rule:"
sqlite3 data/eval.db "SELECT rule, severity, COUNT(*) FROM alerts GROUP BY 1,2;"
echo "--- thresholds:"
for f in data/model-s4*.json data/model-nononce-s4*.json; do echo "$f $(grep -o '"threshold":[0-9.]*' "$f")"; done
