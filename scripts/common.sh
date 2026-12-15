source .env.demo
export ETH_RPC_URL=http://127.0.0.1:8545
mapfile -t ACC < <(cast rpc eth_accounts | grep -oE '0x[0-9a-fA-F]{40}')
ADMIN=${ACC[0]}
USERS=("${ACC[@]:2:6}")

send() { local from=$1; shift; cast send "$@" --from "$from" --unlocked >/dev/null; }
# milli-ether to wei
wei() { echo "${1}000000000000000"; }