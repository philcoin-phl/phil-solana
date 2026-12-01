# phl_airdrop

Port of `AirdropCampaignLibrary.sol` (+ `Proxy.sol`) from `rewards-contracts/airdrop-campaigns` to Anchor.

- Program id (devnet, not deployed yet): `91CLiE2W5bZnyUMvHKRmauqc9G132iQc74Q8hbaDCCC9`
- Folder: `programs/phl-airdrop`
- Tests: `programs/phl-airdrop/tests/test_airdrop.rs` (LiteSVM, SPL Token and Token-2022)

## Solidity function → instruction

| Solidity | Instruction | Signer |
|---|---|---|
| `init(token, admin)` | `initialize(admin)` (mint is passed as an account) | anyone, only once |
| `updateAdmin(newAdmin)` | `update_admin(new_admin)` | admin |
| `proposeCampaign(start, end, total, perWallet, userId)` | `propose_campaign(campaign_id, start_time, end_time, total_allocation, per_wallet_amount, user_id)` | campaign owner (transfers `total` to the vault) |
| `approveCampaign(id)` | `approve_campaign` | admin |
| `updateCampaignEndDate(id, newEnd)` | `update_campaign_end_date(new_end_time)` | admin or owner |
| `pauseCampaign(id)` / `unpauseCampaign(id)` | `pause_campaign` / `unpause_campaign` | admin or owner |
| `deleteCampaign(id)` | `delete_campaign` | admin or owner (refund goes to the owner's token account) |
| `addToWhitelist(id, user, userId)` | `add_to_whitelist(user, user_id)` | anyone (the signer pays the rent) |
| `claim(id)` | `claim` | the whitelisted user |
| `updateCampaignAmounts` | not ported (no-op in Solidity) | — |
| views (`getCampaign`, `isClaimable`, `getWhitelistedUsers`, `getClaimableCampaigns`...) | off-chain account reads | — |

## Accounts and PDAs

| Account | Seeds | Contents |
|---|---|---|
| `Config` | `["config"]` | `admin`, `mint`, `campaign_count`, `bump` |
| `Campaign` | `["campaign", id u64 LE]` | `id`, `owner`, `owner_user_id`, `start_time`, `end_time`, `total_allocation`, `claimed_amount`, `per_wallet_amount`, `unclaimed_whitelisted`, `approved`, `paused`, `deleted`, bumps |
| vault (token account) | `["vault", campaign]` | campaign escrow, authority = campaign PDA |
| `WhitelistEntry` | `["whitelist", campaign, user]` | `campaign`, `user`, `user_id`, `claimed`, `bump`. Existing = being whitelisted |

## What changed from the EVM and why

- **Selector proxy → program upgrade authority.** `setImplementation` does not exist; upgrading is `solana program deploy` with the upgrade authority.
- **`approve` + `transferFrom` → direct transfer.** The proposer signs `propose_campaign` and the program does a `transfer_checked` from their token account to the vault. There is no allowance.
- **One vault per campaign** instead of a single balance in the contract. Refunds and claims only touch that campaign's escrow.
- **Loop over the whitelist → counter.** The Solidity code iterates over `_whitelistAddresses` to count who has not claimed yet (in `addToWhitelist` and `deleteCampaign`). Here `unclaimed_whitelisted` goes up on join and down on claim. Same result, constant cost.
- **Campaign id becomes an argument.** The PDA needs the id before execution, so the client reads `config.campaign_count` and sends `campaign_count + 1`; any other value fails with `InvalidCampaignId`. Two simultaneous proposals: the second one fails and the client resends.
- **`uint256` → `u64` for amounts and `i64` for time** (native types of SPL Token and `Clock`). `userId` (which comes from `uuid_to_bigint`) becomes `u128`.
- **`approveCampaign` requires an existing campaign.** In Solidity you could approve an id that did not exist yet (and the campaign would be born approved). Here the account must exist.
- **Errors without their own message:** joining the whitelist twice fails because the `WhitelistEntry` account already exists (a system program error, not `AlreadyWhitelisted`); claiming without being whitelisted fails because the account does not exist (an Anchor error, not `NotWhitelisted`). `AlreadyClaimed` on join is covered by the same path: anyone who already claimed has the account.
- **Token-2022 accepted** via `token_interface`. A mint with the transfer fee extension would break the accounting (the vault would receive less than `total`); devnet PHL is classic SPL Token, so this was not handled.

## Rules kept on purpose (including the odd ones)

- `add_to_whitelist` **does not restrict the caller**, same as the current contract (finding already listed in `blockchain-integration-map.md` §2.9). Any wallet can whitelist any address until the allocation runs out. To restrict it to the admin, replace `payer` with `has_one = admin`.
- A **paused or deleted campaign allows claims outside the time window** (the `if (!deleted && !paused)` in `_claim`).
- `pause`/`unpause` work on a deleted campaign.
- `initialize` belongs to whoever calls it first (like the library's `init`). Run it in the same script as the deploy.

## What was left out

- `updateCampaignAmounts` and `isCorrectAmounts`: in Solidity they already do nothing (kept only for ABI compatibility).
- Read functions: they become `getProgramAccounts` with a `memcmp` filter (by `owner` on `Campaign`, by `user` on `WhitelistEntry`) in the backend/web.
- Closing accounts (recovering rent from finished campaigns): does not exist in the original.
- Migration of the 1,168 campaigns and the Polygon escrow: out of scope for this program.
