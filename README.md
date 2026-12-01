# phil-solana

Philcoin's Solana programs. This is the counterpart of `phil-contracts` (Foundry/Polygon) for the migration.

## Programs

| Program | Polygon contract | Doc |
|---|---|---|
| `phl_airdrop` | AirdropCampaignLibrary | `docs/programs/phl-airdrop.md` |
| `phl_sale` | PHLSale | `docs/programs/phl-sale.md` |
| `phl_pool` | PHLSizedFeeHook + Uniswap v4 pool | `docs/programs/phl-pool.md` |
| `phl_membership` | MembershipSale + MembershipCertificate (founders) | `docs/programs/phl-membership.md` |
| `phl_subscriptions` | PaymentProcessor + RadioSubscription | `docs/programs/phl-subscriptions.md` |
| `phl_rewards` | RewardsLibrary | `docs/programs/phl-rewards.md` |

Devnet program ids and accounts are in `deployments/devnet.json`; the devnet smoke run is in `docs/programs/devnet-smoke.md`.

## Tooling

| Tool | Version |
|---|---|
| Rust | toolchain pinned in `rust-toolchain.toml` |
| Solana CLI (Agave) | 3.1.10, the one recommended by Anchor 1.1.2 |
| Anchor | 1.1.2, installed with `avm` |

**Install:**

```bash
sh -c "$(curl -sSfL https://release.anza.xyz/stable/install)"
```

```bash
cargo install --git https://github.com/solana-foundation/anchor --tag v1.1.2 avm
```

```bash
avm install 1.1.2 && avm use 1.1.2
```

Then add `~/.local/share/solana/install/active_release/bin` and `~/.avm/bin` to your `PATH`.

## From Foundry to Anchor

| Foundry / Polygon | Here |
|---|---|
| Amoy | devnet (`solana config set --url devnet`) |
| Amoy faucet | `solana airdrop 2` or https://faucet.solana.com |
| `forge build` | `anchor build` |
| `forge test` | `anchor test` (runs `cargo test` with LiteSVM; no node needed) |
| `anvil` | `solana-test-validator` |
| `forge script` | `anchor deploy` + scripts in `scripts/` |
| UUPS proxy | programs are upgradeable from the start (upgrade authority) |
| Safe | Squads |
| ERC-20 | SPL Token (no contract to write) |

## Test PHL token

PHL on Solana has **9 decimals**. With 18, the 5 billion supply would not fit in an SPL balance (`u64`).

```bash
./scripts/create-phl-mint.sh localnet
```

```bash
./scripts/create-phl-mint.sh devnet
```

- **localnet** needs `solana-test-validator` running.
- **devnet** needs test SOL in the `~/.config/solana/id.json` wallet.
- The mint address is written to `deployments/<network>.json`.
- On devnet the script does not recreate the token if it already exists.

## Layout

- `programs/`: Anchor programs. `programs/phil-solana` is the Anchor example (counter), kept only to validate build and test.
- `scripts/`: network operations (mint, devnet smoke client).
- `deployments/`: addresses per network.
- `docs/programs/`: one doc per program, with divergences from the Solidity source.
- `docs/migration/`: study and map of everything that touches Polygon today, with where each piece lands on Solana.
