#!/usr/bin/env bash
# One-command local demo: Anvil + contracts + watcher + guardian + API + dashboard.
# Usage: scripts/demo.sh        (Ctrl-C stops everything)
#   WITH_TRAFFIC=1 scripts/demo.sh   also sends some honest transactions first
set -o pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
OUT=/tmp/haltwire-demo
rm -rf "$OUT"; mkdir -p "$OUT"

export RPC_URL=http://127.0.0.1:8545
export PRIVATE_KEY=0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80 # Anvil's public test key

for tool in anvil cast cargo bun sqlite3 curl; do
  command -v "$tool" >/dev/null || { echo "$tool is required"; exit 1; }
done
for port in 8545 4000 3000; do
  if (echo > "/dev/tcp/127.0.0.1/$port") 2>/dev/null; then echo "Port $port is in use. Stop whatever is using it first."; exit 1; fi
done

if pgrep -f "next dev" >/dev/null; then
  echo "A Next.js dev server is already running. Stop it first: pkill -f 'next dev'"; exit 1
fi

PIDS=(); DASH=""
cleanup() {
  echo; echo "stopping..."
  [ -n "$DASH" ] && kill -TERM -- "-$DASH" 2>/dev/null
  for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null; done
}
trap cleanup EXIT
trap 'exit 0' INT TERM

wait_for() { # description command seconds
  for _ in $(seq 1 $(( $3 * 2 ))); do eval "$2" >/dev/null 2>&1 && return 0; sleep 0.5; done
  echo "timed out waiting for $1. See logs in $OUT"; exit 1
}

echo "building (first run takes a few minutes)..."
cargo build -q -p haltwire-watcher -p haltwire-guardian -p haltwire-api || { echo "build failed"; exit 1; }
[ -d dashboard/node_modules ] || (cd dashboard && bun install --silent) || { echo "bun install failed"; exit 1; }

echo "starting the local chain and deploying contracts..."
anvil > "$OUT/anvil.log" 2>&1 &
PIDS+=("$!")
wait_for "anvil" "cast block-number" 10
bash scripts/deploy.sh > "$OUT/deploy.log" 2>&1 || { echo "deploy failed:"; tail -n 20 "$OUT/deploy.log"; exit 1; }
source .env.demo

export GUARDIAN_PRIVATE_KEY=$(cast keccak guardian)
GUARDIAN_ADDR=$(cast wallet address --private-key "$GUARDIAN_PRIVATE_KEY")
cast send "$GUARDIAN_ADDR" --value 1ether --private-key "$PRIVATE_KEY" >/dev/null

export DB_PATH="$OUT/haltwire.db" GUARDIAN_DB="$OUT/guardian.db"
export GUARDIAN_DAILY_LIMIT=50
unset DISCORD_WEBHOOK_URL # the demo never posts to Discord

if [ "$WITH_TRAFFIC" = "1" ]; then
  echo "sending honest traffic..."
  bash scripts/traffic.sh 40 7 > "$OUT/traffic.log" 2>&1 || echo "traffic script failed (see $OUT/traffic.log), continuing"
fi

echo "starting watcher, guardian and API..."
[ -f data/model-s42.json ] && export MODEL_PATH=data/model-s42.json
TARGETS="$VAULT_A,$VAULT_B,$LENDER" AMM="$AMM" START_BLOCK=1 "$ROOT/target/debug/haltwire-watcher" > "$OUT/watcher.log" 2>&1 &
PIDS+=("$!")
PROTECTED="$VAULT_A,$VAULT_B,$LENDER" "$ROOT/target/debug/haltwire-guardian" > "$OUT/guardian.log" 2>&1 &
PIDS+=("$!")
DEMO_MODE=1 TRUST_FORWARDED=1 "$ROOT/target/debug/haltwire-api" > "$OUT/api.log" 2>&1 &
PIDS+=("$!")
wait_for "the API" "curl -sf http://127.0.0.1:4000/api/config" 20

echo "starting the dashboard..."
setsid bash -c 'cd dashboard && exec bun dev' > "$OUT/dashboard.log" 2>&1 &
DASH=$!
wait_for "the dashboard" "curl -sf http://127.0.0.1:3000" 60

echo
echo "Haltwire demo is running."
echo "  Dashboard: http://localhost:3000"
echo "  Click one of the Simulate attack buttons and watch the alert and the pause appear."
echo "  Logs: $OUT"
echo "  Press Ctrl-C to stop everything."
echo
wait