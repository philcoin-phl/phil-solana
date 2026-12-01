# phl_membership

Port of `MembershipSale.sol` (Founders sale: KYC, referral, escrow) and `MembershipCertificate.sol` (ERC-721 with a transfer lock) into a single Anchor program.

- Program id (devnet): `E3QrV3ECT3gHWWPcc6i53Zy9NXBqTYB68uZd3RDgdB4p`
- Folder: `programs/phl-membership`. Tests: `programs/phl-membership/tests/test_membership.rs` (LiteSVM, 6 tests).
- Build: `cargo build-sbf --manifest-path programs/phl-membership/Cargo.toml`. `anchor build` fails the security lint because of the `instructions_sysvar` account (`UncheckedAccount` with `address = Sysvar1nstructions…`), the same case as `phl_sale`. To unblock it: `skip-lint = true` in `Anchor.toml`.

## MembershipSale: function → instruction

| Solidity | Anchor | Caller |
|---|---|---|
| `initialize(certificate, treasury)` + `MembershipCertificate.initialize(name, symbol, lockDuration)` | `initialize(treasury, kyc_signer, transfer_lock_duration)` | the deployer, who becomes owner |
| `purchaseMembership(tier, token, maxPayment, referrer)` | `purchase_membership(tier, max_payment, referrer: Option<Pubkey>)`: payment goes to escrow | buyer |
| `purchaseMembershipOnChainKyc(...)` | `purchase_membership_with_kyc(tier, max_payment, referrer, kyc_expires_at: Option<i64>)`: pays immediately and mints the certificate | buyer |
| `upgradeMembership(newTier, token, maxPayment)` | `upgrade_membership(new_tier, max_payment)` | buyer |
| `approveKYC(id)` | `approve_kyc`: releases the escrow | owner |
| `approveAndMint(id, rewardAmount)` | `approve_and_mint` (without `rewardAmount`, see "Out of scope") | owner |
| `rejectKYC(id)` | `reject_kyc` | owner |
| `mintCertificate(id, rewardAmount)` | `mint_certificate` | owner |
| `refund(id)` / `selfRefund(id)` | `refund` / `self_refund` (same accounts) | owner / buyer with ≥ 2 rejections |
| `setKycApproved(wallet, approved)` | `set_kyc_approved(wallet, approved)` | owner |
| `batchSetKycApproved(wallets)` | several `set_kyc_approved` in the same transaction | owner |
| `incrementKycRejection(wallet)` | `increment_kyc_rejection(wallet)`, with the active membership as an optional account | owner |
| `setTreasury` / `setFeeRecipient` / `setProcessFeeUsd` / `setTierDuration` | `set_treasury` / `set_fee_recipient` / `set_process_fee_usd` / `set_tier_duration` | owner |
| `addPaymentToken(token, priceFeed, decimals)` | `add_payment_token(price_usd_e8)`: decimals read from the mint, creates the vault | owner |
| (Chainlink `latestRoundData`) | `set_payment_token_price(price_usd_e8)` | owner |
| `removePaymentToken` | `remove_payment_token` | owner |
| `pause` / `unpause` | `pause` / `unpause` | owner |
| `emergencyWithdrawToken(token, to, amount)` | `emergency_withdraw_token(amount)`, only the free balance (vault − escrow) | owner |
| `transferOwnership` (Ownable) | `transfer_ownership(new_owner)` | owner |
| (new) | `set_kyc_signer(kyc_signer)` | owner |
| views (`getMembership`, `calculatePayment`, `isActiveMembership`…) | no instruction: the client reads the accounts and applies the formula below | client |

## MembershipCertificate: function → instruction

| Solidity | Solana |
|---|---|
| `mint(to, tier, ts)` (Sale only) | inside `purchase_membership_with_kyc`, `approve_and_mint`, `mint_certificate` and `upgrade_membership` |
| `burn(tokenId)` (Sale only) | inside `upgrade_membership`: burn by the `config` PDA, which is the mint's permanent delegate |
| `_update`: transfer blocked until `transferUnlockTime` | Token-2022 mint with `NonTransferable` + `transfer_certificate`, allowed only from `transfer_unlock_time` onward |
| `setTransferLockDuration` | `set_transfer_lock_duration(duration)` |
| `setMembershipSale` | does not exist: the same program sells and mints |
| `getCertificateData` / `tokenURI` | `certificate` account. No URI (no Metaplex) |

**Transfer lock.** Each certificate is a Token-2022 mint with 0 decimals, supply 1, extensions `NonTransferable` and `PermanentDelegate` (= `config`), mint authority `config` and no freeze authority. A direct `transfer_checked` always fails. The `transfer_certificate` instruction plays the role of the ERC-721 transfer after unlock:
1. Requires the signer to be `certificate.holder` and `now >= transfer_unlock_time`.
2. Burns the holder's token and mints 1 to the recipient's ATA. Supply stays at 1.
3. Updates `certificate.holder`.

As in Solidity, transferring the certificate does not move the membership (`member.active_membership` stays with the buyer).

## Accounts and PDAs

| Account | Seeds | Contents |
|---|---|---|
| `config` | `["config"]` | owner, kyc_signer, treasury, fee_recipient (default = no fee), process_fee_usd, next_membership_id (starts at 1), transfer_lock_duration, tiers[3] {price_usd, active, duration_seconds}, paused, bump |
| `payment_token` | `["payment_token", mint]` | mint, decimals, price_usd_e8 (0 = 1:1 stablecoin), price_updated_at, is_active, total_escrowed, bump |
| `vault` | ATA(`config`, mint) | escrow and free balance of the payment token |
| `member` | `["member", wallet]` | wallet, kyc_approved, kyc_approved_at, kyc_rejection_count, referrer, active_membership, bump. Combines `isKycApproved`, `kycApprovedAt`, `kycRejectionCount`, `referrerOf` and `activeMembership` |
| `membership` | `["membership", id u64 LE]` | same fields as the `Membership` struct (u64 instead of uint128), `certificate_mint` instead of `certificateId`, status `Pending/Approved/Minted/Rejected/Refunded/Upgraded` |
| `certificate_mint` | `["certificate_mint", id u64 LE]` | Token-2022 mint of the certificate. Certificate id = membership id |
| `certificate` | `["certificate", id u64 LE]` | membership_id, mint, holder, tier, purchase_timestamp, transfer_unlock_time, bump. Closed on upgrade (equivalent to `delete certificates[id]`) |

Default tiers: 200, 500 and 1000 USD (6 decimals). Test tokens: USDT 6 decimals, PHL 9.

## Price (instead of Chainlink)

- `amount = usd_value` (6 decimals), adjusted to the token's decimals.
- With `price_usd_e8 > 0`: `amount = usd_value * 1e8 / price_usd_e8`, adjusted to the decimals. The purchase reverts with `StalePrice` if `now − price_updated_at > 24h`, the same rule as `MAX_PRICE_AGE`.
- On devnet the owner sets the price. On mainnet the path is to read a Pyth feed (`PriceUpdateV2`) instead of `price_usd_e8`.
- Fee = `process_fee_usd` converted the same way. It is 0 if the fee or `fee_recipient` is 0.

## Referral (same as `_executePurchase`)

- If the buyer has no referrer yet and the passed `referrer` is eligible and different from the buyer, the referrer is recorded. Eligible = active membership, tier ≥ 2, `Minted` and not expired.
- L1 receives 15% and L2 (L1's referrer, if different from the buyer and eligible) receives 5% of `payment_amount`. The treasury receives the rest. The fee goes to `fee_recipient`.
- Optional accounts: `referral.referrer_l{1,2}_member` and `referrer_l{1,2}_membership` (the referrer's active membership), plus `payouts.referrer_l{1,2}_token`.
- If the referrer is already recorded, their accounts are required (`InvalidReferrerAccounts`). That way the client cannot omit the referrer to send the commission to the treasury.

## Signed KYC message (Ed25519)

The Solidity code has no KYC signature: the owner (KMS) writes `isKycApproved`. The port keeps that path (`set_kyc_approved`) and adds an attestation from `kyc_signer`, accepted in `purchase_membership_with_kyc` when `member.kyc_approved` is still false. When the attestation is valid, the program writes `kyc_approved = true` (the later upgrade requires it).

The message is 93 bytes, with little-endian integers:

| offset | size | field |
|---|---|---|
| 0 | 21 | ASCII `phl-membership:kyc:v1` |
| 21 | 32 | `phl_membership` program id |
| 53 | 32 | buyer's wallet (signer of the purchase) |
| 85 | 8 | `expires_at` (i64, unix seconds). Must be `> now`, and the same value is passed as `kyc_expires_at` |

The transaction must have, **immediately before** the purchase, an instruction from the `Ed25519SigVerify111…` program with:
- a single signature;
- all three `instruction_index` = `0xFFFF` (data in the instruction itself);
- pubkey = `config.kyc_signer`;
- message identical to the table.

The runtime verifies the signature. The program reads the instruction through the instructions sysvar and checks pubkey and message. The data layout is in the `ed25519_instruction` helper in the tests.

## EVM → Solana changes

- **Payment.** SPL or Token-2022 tokens only, no native ETH (`address(0)`). For SOL, use wSOL as the token. Payments without escrow go directly from the buyer to the treasury, referrers and fee, without passing through the contract.
- **Ids.** Certificate and membership share the same id. On the EVM they were separate counters.
- **Payouts.** The destination accounts are token accounts whose `owner` is the treasury, the referrer or `fee_recipient`, validated in the program.
- **Proxy.** UUPS becomes the program's upgrade authority. `Initializable` becomes the `config` PDA created once.
- **Overflow.** All arithmetic is checked. `reentrancy` does not apply.

## Out of scope

- **Reward token.** Left out: `rewardToken`, `tierRewardAmounts`, `rewardReceived`, `setRewardToken`, `setTierReward` and the `rewardAmount` of `approveAndMint`/`mintCertificate`. On mainnet `rewardToken = 0x0` and the reward goes out through rewards-server (`docs/migration/inventories/4-contracts.md`).
- **Events.** There are no events. The backend reads state (`getMembership`), and here it reads the `membership` accounts.
- **Metadata.** No `tokenURI`/Metaplex.
- **Native ETH.** `emergencyWithdrawETH` was not ported.
- **Views.** No view instructions.
- **Pyth feed.** Not integrated (only the owner-set price).
