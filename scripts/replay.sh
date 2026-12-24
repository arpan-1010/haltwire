#!/usr/bin/env bash
# Replays one real mainnet transaction on a local fork, then runs the watcher on the result.
# The free Alchemy plan has no debug/trace API, so the tracing happens on the local node.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${ALCHEMY_URL:?export ALCHEMY_URL first}"
TX=${1:?usage: replay.sh TX TARGET|auto [NAME]}
TARGET=${2:?usage: replay.sh TX TARGET|auto [NAME]}
NAME=${3:-replay}
if [ "$TARGET" != auto ] && [ "${#TARGET}" -ne 42 ]; then
  echo "TARGET must be a 42-character contract address, or the word auto. A transaction hash is 66 characters."
  exit 1
fi
PORT=8546
LOCAL=http://127.0.0.1:$PORT
DB=data/replay-$NAME.db
LABELS=data/replay-$NAME-labels.txt
mkdir -p data
rm -f "$DB"*

field() { cast tx "$TX" "$1" --rpc-url "$ALCHEMY_URL" | awk '{print $1}'; }
FROM=$(field from); TO=$(field to); BLOCK=$(field blockNumber)
INPUT=$(field input); VALUE=$(field value); GAS=$(field gas)
case "$TO" in 0x*) ;; *) echo "contract creation is not supported"; exit 1;; esac
echo "replaying $TX from $FROM to $TO at block $BLOCK (fork at $((BLOCK - 1)))"

PIDS=()
trap 'for p in "${PIDS[@]:-}"; do kill "$p" 2>/dev/null; done' EXIT

anvil --fork-url "$ALCHEMY_URL" --fork-block-number $((BLOCK - 1)) --port $PORT \
  --compute-units-per-second 200 --retries 10 ${HARDFORK:+--hardfork "$HARDFORK"} \
  > /tmp/haltwire-fork.log 2>&1 &
PIDS+=($!)
for _ in $(seq 1 100); do cast block-number --rpc-url "$LOCAL" >/dev/null 2>&1 && break; sleep 0.3; done

cast rpc anvil_impersonateAccount "$FROM" --rpc-url "$LOCAL" >/dev/null
cast rpc anvil_setBalance "$FROM" 0x3635C9ADC5DEA00000 --rpc-url "$LOCAL" >/dev/null   # 1000 ETH for gas
LOCALTX=$(cast rpc eth_sendTransaction \
  "{\"from\":\"$FROM\",\"to\":\"$TO\",\"data\":\"$INPUT\",\"value\":\"$(cast to-hex "$VALUE")\",\"gas\":\"$(cast to-hex "$GAS")\"}" \
  --rpc-url "$LOCAL" | tr -d '"')
STATUS=$(cast receipt "$LOCALTX" status --rpc-url "$LOCAL" | awk '{print $1}')
echo "local transaction $LOCALTX, status $STATUS (1 = succeeded)"
[ "$STATUS" = "1" ] || echo "WARNING: the replay reverted, so the state differs from the real chain. Results below describe the revert."

if [ "$TARGET" = auto ]; then
  echo "--- ETH received per address during the transaction (WETH is 0xc02a...; the pool should show about 40,000):"
  cast rpc debug_traceTransaction "$LOCALTX" '{"tracer":"callTracer"}' --rpc-url "$LOCAL" | python3 -c '
import json, sys, collections
got = collections.Counter()
def walk(f):
    v = int(f.get("value", "0x0"), 16)
    if v and f.get("to"):
        got[f["to"].lower()] += v
    for c in f.get("calls", []):
        walk(c)
walk(json.load(sys.stdin))
for a, v in got.most_common(8):
    print(a, round(v / 1e18, 2), "ETH")
'
  echo "Pick the pool and rerun: bash scripts/replay.sh $TX <pool address> $NAME"
  exit 0
fi

DB_PATH=$DB TARGETS=$TARGET RPC_URL=$LOCAL START_BLOCK=$BLOCK \
  target/debug/haltwire-watcher > /tmp/haltwire-watcher-replay.log 2>&1 &
PIDS+=($!)
for _ in $(seq 1 240); do
  head=$(cast block-number --rpc-url "$LOCAL" 2>/dev/null)
  db=$(sqlite3 "$DB" "SELECT COALESCE(MAX(number),0) FROM blocks;" 2>/dev/null || echo 0)
  [ -n "$head" ] && [ "$head" = "$db" ] && break
  sleep 0.5
done
sqlite3 "$DB" "SELECT 1 FROM observations LIMIT 1;" >/dev/null 2>&1 || {
  echo "the watcher produced no data:"; tail -n 8 /tmp/haltwire-watcher-replay.log; exit 1; }

echo "$LOCALTX $NAME" > "$LABELS"
echo "--- what the watcher saw (an empty table means the transaction never touched the target):"
sqlite3 -header -column "$DB" "SELECT o.reentry_depth AS depth, o.outflow_bps, o.window_outflow_bps AS window, o.sender_nonce AS nonce, o.reverted,
  COALESCE((SELECT group_concat(a.rule||':'||a.severity,' ') FROM alerts a WHERE a.tx_hash=o.tx_hash AND a.target=o.target),'none') AS rules
  FROM observations o WHERE o.tx_hash='$LOCALTX';"
echo "--- model verdict (model.json, trained on lab traffic only):"
target/debug/haltwire-ml evaluate "$DB" data/model.json "$LABELS" 2>&1 | head -n 2
