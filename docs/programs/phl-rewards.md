# phl_rewards

Port of `RewardsLibrary.sol` (V1) + `RewardsLibraryV2.sol` (V2.1, only `createTicketAndClaim`) from `rewards-contracts/rewards` to Anchor.

- Program id (devnet, not deployed yet): `GbUpEe6xjs2Mn8iLycxqkYZHjKRXar74hzfSxK76i1fP`
- Folder: `programs/phl-rewards`
- Tests: `programs/phl-rewards/tests/test_rewards.rs` (LiteSVM, SPL Token and Token-2022)

## Which version is live on Polygon

According to `broadcast/UpgradeToV21.s.sol/137/run-latest.json`, on Polygon mainnet (chain 137) the proxy `0x3E4144Fc80d18AC54B5A6e080005964896730F8B` routes selector `0x866f4ea5` (`createTicketAndClaim`) to `RewardsLibraryV2` (V2.1, `0xd4f9…edad`). All other selectors remain on V1. `DeployAmoyFull.s.sol` is the full rehearsal on Amoy (chain 80002).

This port follows the same split: `create_ticket_and_claim` has the V2.1 behavior (it does not store the ticket, it only increments the counter and emits an event); everything else follows V1.

## Solidity function → instruction

| Solidity | Instruction | Signer |
|---|---|---|
| `initRewards(token, manager, feeReceiver, userPct, charityPct, devPct, claimDelay)` | `initialize(params)` (mint is passed as an account, creates the vault) | anyone, only once |
| `updateConfig(...)` | `update_config(params)` (`Option` fields) | manager |
| `requestClaim(user, amount, charities, sharePercents)` | `request_claim(claim_id, user, amount, charities)` | manager (pays the ticket rent) |
| `requestCustomClaim(user, amount, charities, sharePercents, delay)` | `request_custom_claim(claim_id, user, amount, charities, delay)` | manager (pays the ticket rent) |
| `cancelClaim(id)` | `cancel_claim` | manager |
| `claim(id)` | `claim` | anyone, after `claim_time` |
| `claimSingleInstant(id)` | `claim_single_instant` | manager, ignores the delay |
| `createTicketAndClaim(user, amount, charities, sharePercents)` (V2.1) | `create_ticket_and_claim(user, amount, charities)` | manager |
| `claimAll()` | not ported (see below) | — |
| — | `withdraw(amount)` (new) | manager |
| views (`getClaimRequests`, `getSingleClaimRequest`, `getAllClaimableRequests`, `getTotalPendingAmount`, `isClaimable`, `lastId`, `getConfig`) | off-chain account reads | — |

`charities` is `Vec<CharityShare { receiver: Pubkey, share_bps: u16 }>`, at most 10. The charities' token accounts go in `remaining_accounts`, **in the same order** as the vector (mutable). In `claim`/`claim_single_instant` the order is that of the vector stored in the `ClaimRequest`.

Split (same as Solidity, rounding down):
- user: `amount * user_share_bps / 10000`
- fee receiver: `amount * development_share_bps / 10000`
- each charity: `(amount * charity_share_bps / 10000) * share_bps / charity_share_bps`

## Accounts and PDAs

| Account | Seeds | Contents |
|---|---|---|
| `Config` | `["config"]` | `manager`, `fee_receiver`, `mint`, `user_share_bps`, `charity_share_bps`, `development_share_bps`, `claim_delay`, `max_claim_amount`, `claim_count`, bumps |
| vault (token account) | `["vault"]` | PHL balance that pays all claims, authority = `config` PDA |
| `ClaimRequest` | `["claim", id u64 LE]` | `user` (offset 8, for `memcmp`), `id`, `amount`, `claim_time`, `status` (`Pending`/`Rejected`/`Claimed`), `bump`, `charities` |

Token accounts per payment instruction: `user_token_account` (authority = user), `fee_receiver_token_account` (authority = `config.fee_receiver`), both of the config mint. They do not need to be ATAs, but they must exist.

Events: `ClaimRequested { user, id, amount, claim_time }`, `ClaimCanceled { id }`, `ClaimExecuted { id, user, amount, user_amount, development_amount, charities, charity_amounts }` (same fields as the V2.1 event).

## What changed from the EVM and why

- **Who pays: manager allowance → program vault.** In Solidity every payment is `safeTransferFrom(manager, ...)` against the allowance the manager gave the proxy. Here payments come out of the PDA vault `["vault"]`. That way `claim` (which anyone can call) works without the manager signing. Funding the vault = a regular SPL transfer to the vault address. `withdraw` (manager only) takes balance back out.
- **Recipients need a token account.** The EVM transfers to an address; Solana transfers to a token account. The user, fee receiver and each charity must have a token account for the mint before the instruction. The program checks `mint` and `owner` of each one.
- **Ticket id becomes an argument in `request_claim`/`request_custom_claim`.** The PDA needs the id before execution: the client reads `config.claim_count` and sends `claim_count + 1`. Any other value fails with `InvalidClaimId` (6010). The counter is shared with `create_ticket_and_claim` (same as Solidity), so if both run concurrently one fails and the client resends.
- **`create_ticket_and_claim` stores nothing besides the counter** (V2.1 behavior). It does not create a `ClaimRequest`; the receipt is the `ClaimExecuted` event.
- **`ClaimExecuted` is emitted on every payment** (`claim`, `claim_single_instant`, `create_ticket_and_claim`). In Solidity only the V2.1 path emitted it. The `ClaimRequested` from `create_ticket_and_claim` carries `claim_time = now`, like V2.1.
- **`claimAll` was not ported.** Iterating over the user's tickets requires passing each ticket and the charity token accounts for each one; the equivalent is the client building several `claim` instructions in the same transaction (or in several).
- **`uint256` wei → `u64` in mint base units.** `MAX_CLAIM_AMOUNT = 5000e18` became `max_claim_amount = 5000 * 10^decimals`, computed in `initialize` from the mint. Percentages remain in basis points (`u16`).
- **Parallel arrays → vector of structs.** `charities[]` + `sharePercents[]` became `Vec<CharityShare>`. The `WrongCharityData` error no longer exists.
- **`updateConfig` with `Option` instead of zero as a sentinel.** An invalid value now reverts (in Solidity it was silently ignored). `claim_delay = 0` becomes possible (in Solidity, 0 meant "leave unchanged"). The `token` cannot be changed: the vault is tied to the mint.
- **Sum of the three shares capped at 10000** (in `initialize` and `update_config`). Solidity only validated each one between 1 and 10000. The live config (5000/4000/1000, `contract_config.py` in rewards-server) passes.
- **Claim/cancel of a nonexistent id fails due to the missing account** (Anchor error). In Solidity the mapping returns a zeroed record with `status = Pending` and `user = address(0)`; the outcome depended on whether the token accepted a transfer to the zero address.
- **The `amount > MAX_CLAIM_AMOUNT` filters in the views and in claim** were not ported: the program never creates a ticket above the limit.
- **Selector proxy → program upgrade authority.** `setImplementation` does not exist.
- **`ClaimRequest` rent.** Each `request_claim` creates a 410-byte account paid by the manager (local `solana rent 410`: 0.00138535 SOL). The accounts are not closed, same as Solidity, which keeps the history.
- **Token-2022 accepted** via `token_interface`. A mint with transfer fee would break the split; devnet PHL is classic SPL Token.
- `initialize` belongs to whoever calls it first (like `initRewards`). Run it in the same script as the deploy.

## What the rewards-server needs to change

Reference: `app/application/services/TicketsServices.py` and `claim_events.py` at `origin/HEAD`.

1. **Client and signing.** `web3`/ABI → Solana client with the IDL `target/idl/phl_rewards.json`. The manager key becomes a Solana keypair; it signs and pays the fee (SOL instead of MATIC). All the EIP-1559 gas logic (`get_gas_fees`, `_get_dynamic_priority_fee`, nonce collision) goes away; compute budget / priority fee takes its place, if needed.
2. **Funding.** Today the manager keeps a balance + `approve` to the proxy. It becomes: keep PHL in the vault (the program's `["vault"]`). `transfer_erc20` (direct payment without split) remains a plain SPL transfer from the manager wallet, outside the program.
3. **Amounts.** `Web3.to_wei(x, "ether")` → `int(x * 10**decimals)` of the PHL mint on Solana. Limit: 5000 PHL per ticket. Percentages remain `int(donation.percentage * 100)`.
4. **Addresses.** User and charities become Solana pubkeys (`cause_address` needs a Solana address). Before the instruction, include in the same transaction `create_associated_token_account_idempotent` for the user, fee receiver and each charity, and pass the charities' ATAs as `remaining_accounts` in the order of `donations`.
5. **`request_claim` / `request_custom_claim`.** Read `config.claim_count`, send `claim_id = claim_count + 1` and the PDA `["claim", claim_id LE]`. On `InvalidClaimId` (6010), reread and resend.
6. **`getClaimRequests(user)`** → `getProgramAccounts` on the program with a `memcmp` filter at offset 8 = user pubkey (and on the `ClaimRequest` discriminator).
7. **`claim_events.py`.** There is no `get_logs` by topic. For the monthly dedup and confirmation: read `ClaimExecuted` from the transaction's own logs (`Program data:` decoded with the IDL) and, to scan history, `getSignaturesForAddress` on the user's token account (or on the program) + decode the events. Amounts come in base units, not wei (`from_wei(..., "ether")` → divide by `10**decimals`).
8. **Ticket status.** `tx_hash` becomes a base58 signature; the "completed" status should wait for `confirmed`/`finalized` confirmation.

## What was left out

- `claimAll` (see above).
- Views: they become account reads (`Config`, `ClaimRequest`) in the backend.
- Closing `ClaimRequest` to recover rent: does not exist in the original.
- Migration of pending tickets and the Polygon balance: out of scope for this program.
