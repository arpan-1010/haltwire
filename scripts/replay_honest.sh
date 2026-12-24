#!/usr/bin/env bash
# Replays recent real transactions that touched a pool, then the hack itself, on one local fork.
# Only pool-touching transactions are replayed, so the state is approximate. Reverted replays are counted and ignored.
set -uo pipefail
cd "$(dirname "$0")/.."
: "${ALCHEMY_URL:?export ALCHEMY_URL first}"
POOL=${1:?usage: replay_honest.sh POOL HACK_TX [BLOCKS_BACK] [MAX_TXS] [NAME]}
HACK=${2:?usage: replay_honest.sh POOL HACK_TX [BLOCKS_BACK] [MAX_TXS] [NAME]}
BACK=${3:-50000}
MAX=${4:-150}
NAME=${5:-honest}
if [ "${#POOL}" -ne 42 ] || [ "${#HACK}" -ne 66 ]; then
  echo "POOL must be a 42-character address and HACK_TX a 66-character hash"; exit 1
fi
PORT=8546
LOCAL=http://127.0.0.1:$PORT
DB=data/replay-$NAME.db
LABELS=data/replay-$NAME-labels.txt
mkdir -p data
rm -f "$DB"*

tf() { cast tx "$1" "$2" --rpc-url "$ALCHEMY_URL" | awk '{print $1}'; }
BIG=$(cast to-hex 1000000000000000000000000)   # 1,000,000 ETH so no sender runs short

HB=$(tf "$HACK" blockNumber)
list_txs() { # toAddress or fromAddress: every transaction that moved value to or from the pool
  cast rpc alchemy_getAssetTransfers \
    "{\"fromBlock\":\"$(cast to-hex $((HB - BACK)))\",\"toBlock\":\"$(cast to-hex $((HB - 1)))\",\"$1\":\"$POOL\",\"category\":[\"external\",\"internal\",\"erc20\"],\"maxCount\":\"0x3e8\",\"order\":\"desc\"}" \
    --rpc-url "$ALCHEMY_URL" | grep -oE '"hash": *"0x[0-9a-f]{64}"' | grep -oE '0x[0-9a-f]{64}'
}
CAND=$( (list_txs toAddress; list_txs fromAddress) | awk '!seen[$0]++')
echo "candidate transactions: $(echo "$CAND" | grep -c 0x || true); ordering them (a few calls each)..."
HASHES=$(for h in $CAND; do echo "$(tf "$h" blockNumber) $(tf "$h" transactionIndex) $h"; done \
  | sort -n -k1,1 -k2,2 | awk '{print $3}' | tail -n "$MAX")
COUNT=$(echo "$HASHES" | grep -c 0x || true)
[ "$COUNT" -gt 0 ] || { echo "no transactions found for this pool in blocks $((HB - BACK)) to $((HB - 1))"; exit 1; }
FB=$(tf "$(echo "$HASHES" | head -n1)" blockNumber)
echo "found $COUNT honest transactions, first at block $FB; the hack is at block $HB"

PIDS=()
trap 'for p in "${PIDS[@]:-}"; do kill "$p" 2>/dev/null; done' EXIT
anvil --fork-url "$ALCHEMY_URL" --fork-block-number $((FB - 1)) --port $PORT \
  --compute-units-per-second 200 --retries 10 ${HARDFORK:+--hardfork "$HARDFORK"} \
  > /tmp/haltwire-fork.log 2>&1 &
PIDS+=($!)
for _ in $(seq 1 100); do cast block-number --rpc-url "$LOCAL" >/dev/null 2>&1 && break; sleep 0.3; done
LAST=$(cast block $((FB - 1)) --field timestamp --rpc-url "$ALCHEMY_URL" | awk '{print $1}')

LOCALTX=""
replay_one() { # tx -> sets LOCALTX, returns 0 if it succeeded
  local tx=$1 f t b i v g ts
  f=$(tf "$tx" from); t=$(tf "$tx" to); b=$(tf "$tx" blockNumber)
  i=$(tf "$tx" input); v=$(tf "$tx" value); g=$(tf "$tx" gas)
  case "$t" in 0x*) ;; *) return 1;; esac
  ts=$(cast block "$b" --field timestamp --rpc-url "$ALCHEMY_URL" | awk '{print $1}')
  [ "$ts" -le "$LAST" ] && ts=$((LAST + 1))
  cast rpc evm_setNextBlockTimestamp "$ts" --rpc-url "$LOCAL" >/dev/null 2>&1 && LAST=$ts
  cast rpc anvil_impersonateAccount "$f" --rpc-url "$LOCAL" >/dev/null 2>&1
  cast rpc anvil_setBalance "$f" "$BIG" --rpc-url "$LOCAL" >/dev/null 2>&1
  LOCALTX=$(cast rpc eth_sendTransaction \
    "{\"from\":\"$f\",\"to\":\"$t\",\"data\":\"$i\",\"value\":\"$(cast to-hex "$v")\",\"gas\":\"$(cast to-hex "$g")\"}" \
    --rpc-url "$LOCAL" 2>/dev/null | tr -d '"')
  [ -n "$LOCALTX" ] || return 1
  [ "$(cast receipt "$LOCALTX" status --rpc-url "$LOCAL" 2>/dev/null | awk '{print $1}')" = "1" ]
}

OK=0; SKIP=0; N=0
while read -r tx; do
  [ -n "$tx" ] || continue
  N=$((N + 1))
  if replay_one "$tx"; then OK=$((OK + 1)); else SKIP=$((SKIP + 1)); fi
  if [ $((N % 10)) -eq 0 ]; then echo "replayed $N/$COUNT (ok $OK, reverted or skipped $SKIP)"; fi
done <<< "$HASHES"

if replay_one "$HACK"; then echo "hack replayed: $LOCALTX"; else echo "WARNING: the hack replay reverted or failed ($LOCALTX)"; fi
HACKLOCAL=$LOCALTX

DB_PATH=$DB TARGETS=$POOL RPC_URL=$LOCAL START_BLOCK=$FB \
  target/debug/haltwire-watcher > /tmp/haltwire-watcher-replay.log 2>&1 &
PIDS+=($!)
for _ in $(seq 1 600); do
  head=$(cast block-number --rpc-url "$LOCAL" 2>/dev/null)
  db=$(sqlite3 "$DB" "SELECT COALESCE(MAX(number),0) FROM blocks;" 2>/dev/null || echo 0)
  [ -n "$head" ] && [ "$head" = "$db" ] && break
  sleep 0.5
done
sqlite3 "$DB" "SELECT 1 FROM observations LIMIT 1;" >/dev/null 2>&1 || {
  echo "the watcher produced no data:"; tail -n 8 /tmp/haltwire-watcher-replay.log; exit 1; }

echo "$HACKLOCAL hack" > "$LABELS"
echo "--- replayed honest: $OK succeeded, $SKIP reverted or skipped (of $COUNT)"
echo "--- alerts by rule:"
sqlite3 "$DB" "SELECT rule, severity, COUNT(*) FROM alerts GROUP BY 1,2;"
echo "--- honest rows by depth and outflow:"
sqlite3 "$DB" "SELECT reentry_depth, outflow_bps/500*500 AS outflow_bucket, COUNT(*) FROM observations WHERE reverted=0 AND tx_hash!='$HACKLOCAL' GROUP BY 1,2 ORDER BY 1,2;"
echo "--- evaluation (model.json is trained on lab traffic only):"
target/debug/haltwire-ml evaluate "$DB" data/model.json "$LABELS" 2>&1 | head -n 8
