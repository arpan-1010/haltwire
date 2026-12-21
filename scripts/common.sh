source .env.demo
export ETH_RPC_URL=http://127.0.0.1:8545
mapfile -t ACC < <(cast rpc eth_accounts | grep -oE '0x[0-9a-fA-F]{40}')
ADMIN=${ACC[0]}
USERS=("${ACC[@]:2:6}")

# Each honest transaction advances chain time (default 120 s, about 30 per hour),
# otherwise Anvil would pack hours of "normal" traffic into one trailing window.
send() {
  local from=$1 status=0; shift
  cast send "$@" --from "$from" --unlocked >/dev/null || status=$?
  cast rpc evm_increaseTime "${TICK:-120}" >/dev/null || true
  return $status
}
# milli-ether to wei
wei() { echo "${1}000000000000000"; }