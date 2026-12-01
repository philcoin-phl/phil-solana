#!/usr/bin/env bash
set -euo pipefail

cluster="${1:-localnet}"
decimals=9
initial_supply=5000000000

case "$cluster" in
  localnet) rpc_url="http://127.0.0.1:8899" ;;
  devnet) rpc_url="https://api.devnet.solana.com" ;;
  *) echo "usage: $0 [localnet|devnet]" >&2; exit 1 ;;
esac

deployment_file="deployments/${cluster}.json"
if [ "$cluster" != "localnet" ] && [ -f "$deployment_file" ]; then
  echo "PHL already created on $cluster:"
  cat "$deployment_file"
  exit 0
fi

mint_address=$(spl-token -u "$rpc_url" create-token --decimals "$decimals" --output json | jq -r '.commandOutput.address')
spl-token -u "$rpc_url" create-account "$mint_address" >/dev/null
spl-token -u "$rpc_url" mint "$mint_address" "$initial_supply" >/dev/null

mkdir -p deployments
jq -n \
  --arg mint "$mint_address" \
  --arg authority "$(solana address)" \
  --argjson decimals "$decimals" \
  --arg supply "$initial_supply" \
  '{phl_mint: $mint, mint_authority: $authority, decimals: $decimals, initial_supply: $supply}' \
  > "$deployment_file"
cat "$deployment_file"
