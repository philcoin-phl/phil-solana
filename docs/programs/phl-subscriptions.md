# phl_subscriptions

A single Anchor program with both recurring subscription products: **PRO** (port of `PaymentProcessorLibrary.sol` + `Proxy.sol`) and **PhilRadio** (port of `RadioSubscription.sol`).

- Program id (devnet, not deployed): `9iEcAeYpenj7pBCWpetaTG3rBDWk5zro4zYRcicLgNKd`
- Folder: `programs/phl-subscriptions`
- Tests: `cargo test -p phl-subscriptions` (LiteSVM, 8 tests)

## Why a single program

An SPL token account accepts **one** delegate. PRO and Radio both charge USDT from the same wallet. Both products use the same delegate PDA (`["delegate"]`), so a single approval covers both subscriptions.

## Recurring billing

1. The subscriber does an `approve` (SPL) on their token account, with the `["delegate"]` PDA as delegate and whatever amount they want to authorize.
2. The keeper calls `pro_process_payment` / `radio_process_payment`.
3. When the payment is due, the program signs as delegate and does a `transfer_checked` directly to the token accounts of the executive wallet and the development wallet.

"Allowance" equals `delegated_amount` when the account's delegate is the PDA, and zero in any other case. The skip reasons are the same as in Solidity (`LowAllowance`, `LowBalance`, `NotDue` etc.). A skip emits the `*PaymentSkipped` event and the transaction does **not** revert.

Charges requested by the user themselves (annual registration, upgrade, `pay_self`, `radio_subscribe`) also go through the delegate. The frontend builds the `approve + instruction` transaction, as on the EVM (`approve` → `register`).

Works with SPL Token and Token-2022 (`token_interface`).

## PDAs

| Seeds | Account | Origin in Solidity |
|---|---|---|
| `delegate` | no data, authority for transfers | `address(this)` of the allowance |
| `pro_config` | `ProConfig` (admin, keeper, base_token, receivers, prices, periods, circuit breaker, counters) | `PaymentStorage` |
| `pro_token, mint` | `ProPaymentToken` (status, decimals, is_base, `last_alt_amount`) | `_tokenRegistry` + `_lastAltAmountPerUser` |
| `pro_user, id_le` | `ProUser` (+ `external_user_id`, `wallet_count`) | `_users`, `_externalIds` |
| `pro_uuid, sha256(uuid)` | `ProUuidIndex` | `_uuidToUserId` |
| `pro_wallet, wallet` | `ProWalletLink` (`user_id`, 0 = unlinked) | `_walletToUserId` + `_userWalletSet` |
| `pro_pending_link, id_le, wallet` | `ProPendingLink` | `_pendingWalletLinks` |
| `pro_free_uuid, sha256(uuid)` / `pro_free_wallet, wallet` | `ProFreeFlag` | `_freeUUID` / `_freeWalletPreApproved` |
| `pro_date_offer, id_le` | `ProDateOffer` | `_dateOffers` |
| `pro_promo_offer, id_le` / `pro_promo_code, sha256(code)` | `ProPromoOffer` / `ProPromoCodeIndex` | `_promoCodeOffers` / `_promoCodeByHash` |
| `pro_promo_usage, id_le, sha256(code)` | `ProPromoUsage` | `_usedPromoCodes` |
| `radio_config` | `RadioConfig` (owner, keeper, mint, receivers, bps, periods, prices[tier][plan], paused) | contract storage |
| `radio_user, id_le` | `RadioUser` | `_users`, `_externalIds` |
| `radio_uuid, sha256(uuid)` | `RadioUuidIndex` (`user_id`, `free_preapproved`) | `_userIdByUUIDHash` + `_freeUUIDHashes` |

`keccak256` became `sha256` (native Solana syscall). The hash is only used as a seed.

**The client passes the hash.** Every instruction whose PDA depends on a UUID or promo code receives `external_user_id_hash: [u8; 32]` or `promo_code_hash: [u8; 32]`, which is the `sha256` of the string's UTF-8 bytes. The reason is that the IDL PDA resolver does not evaluate function calls on arguments.
- The raw string is only sent along when it is stored or emitted in an event: `pro_register`, `pro_import_user`, `radio_subscribe` and `radio_subscribe_free_for`. In those cases the program checks `sha256(string) == hash` and, if it does not match, fails with `ExternalUserIdHashMismatch`.
- `pro_set_free_uuid`, `pro_link_wallet`, `radio_set_free_by_uuid`, `pro_create_promo_offer` and `pro_use_promo_code` receive only the hash. The promo code text is not stored on-chain, only its hash.

## PaymentProcessor v2 → instructions

| Solidity | Instruction | Signer |
|---|---|---|
| `init` | `pro_initialize` | deployer (pays the rent) |
| `updateConfig` | `pro_update_config` (also changes the keeper) | admin |
| `setCircuitBreaker` | `pro_set_circuit_breaker` | admin |
| `addPaymentToken` | `pro_add_payment_token` | admin |
| `setPaymentTokenStatus` | `pro_set_payment_token_status` | admin |
| `setFreeByUUID(string[])` | `pro_set_free_uuid` (1 per UUID) | admin |
| `setFreeByWallets(address[])` | `pro_set_free_wallet` (1 per wallet) | admin |
| `setUserFreeStatus(ids[])` | `pro_set_user_free` (1 per user) | admin |
| `batchImport(...)` | `pro_import_user` (1 per user) | admin |
| `finalizeImport` | `pro_finalize_import` | admin |
| `setAnnualPlan` | `pro_set_annual_plan` | admin |
| `createDateOffer` / `createPromoCodeOffer` | `pro_create_date_offer` / `pro_create_promo_offer` | admin |
| `setOfferStatus(id, isDate, active)` | `pro_set_date_offer_status` / `pro_set_promo_offer_status` | admin |
| `register` / `registerWithPlan` | `pro_register(uuid_hash, uuid, plan)` (plan 0 = `register`) | user |
| `setPaymentToken` | `pro_set_payment_token` | user |
| `changeSubscription` | `pro_change_subscription(plan)` (new token = mint passed in) | user |
| `approveWalletLink` / `revokeWalletLink` | `pro_approve_wallet_link` / `pro_revoke_wallet_link` | user |
| `linkWalletToUUID` | `pro_link_wallet` | new wallet |
| `setPrimaryWallet` / `unlinkWallet` | `pro_set_primary_wallet` / `pro_unlink_wallet` | user |
| `cancel` / `resume` | `pro_cancel` / `pro_resume` | user |
| `paySelf` | `pro_pay_self` | user |
| `usePromoCode` | `pro_use_promo_code` | user |
| `processPayments` / `processPaymentsByIds` | `pro_process_payment(volatile_token, per_user_amount)` (1 per user; the paying wallet is the owner of the `source` account) | keeper or admin |
| `Proxy.setImplementation` | program upgrade authority (`solana program deploy`) | upgrade authority |

## RadioSubscription → instructions

| Solidity | Instruction | Signer |
|---|---|---|
| `initialize` | `radio_initialize` (same default prices and periods) | deployer |
| `subscribe` | `radio_subscribe` | user |
| `subscribeFreeFor` | `radio_subscribe_free_for` | owner |
| `changeSubscription` / `changeSubscriptionFor` | `radio_change_subscription` | primary wallet |
| `cancel` / `cancelFor` | `radio_cancel` | primary wallet |
| `resume` / `resumeFor` | `radio_resume` | primary wallet |
| `paySelf` / `paySelfFor` | `radio_pay_self` | primary wallet |
| `processPayments(ids[])` | `radio_process_payment` (1 per user) | keeper or owner |
| `setPrices` / `setPeriods` / `setReceivers` / `setKeeper` | `radio_set_prices` / `radio_set_periods` / `radio_set_receivers` / `radio_set_keeper` | owner |
| `setFreeByUUID` / `setUserFreeStatus` | `radio_set_free_by_uuid` / `radio_set_user_free` | owner |
| `pause` / `unpause` | `radio_pause` / `radio_unpause` | owner |
| `transferOwnership` (Ownable) | `radio_transfer_ownership` | owner |
| `upgradeTo` (UUPS) | program upgrade authority | upgrade authority |

## What changed from the EVM to Solana, and why

- **Batches became one instruction per item.** This applies to `processPayments`, `batchImport`, `setFree*` and `setUserFreeStatus`. Each user requires their own accounts, and the keeper groups several instructions into one transaction. The skip (`NOT_REGISTERED`) became an account error. A nonexistent user makes the transaction fail, so the keeper should send one transaction per user or simulate first.
- **Radio `*For` variants merged.** In Solidity, `cancel` and `cancelFor` (and the other pairs) select the user by `msg.sender` or by UUID, and always require the signer to be the primary wallet. Here the client passes the user account and the program checks `primary_wallet == signer`. Radio's `userIdByWallet` index was not ported: lookup by wallet is `getProgramAccounts` with memcmp on `primary_wallet`.
- **PRO gained the `keeper` role.** In Solidity only the admin charges. Here the keeper or the admin charge, and the admin changes the keeper via `pro_update_config`.
- **`last_alt_amount` (volatile token price).** It is only written to the registry entry of the processed account's token (`mint == volatile_token`). In Solidity it writes `_lastAltAmountPerUser[volatileToken]` even if no user in the batch uses that token.
- **Offer discount consumed only when the charge actually happens.** In Solidity, `_applyDiscountIfEligible` decrements `remainingDiscountedPayments` before the allowance and balance check, and the skip does not revert. Result: the user loses the discount without paying. This was fixed on purpose.
- **Offers as accounts.** The user's active offer account (`date_offer` or `promo_offer`) is required on the charge when they have a pending discount (`ActiveOfferAccountMissing`). On registration, the candidate date offers go in `remaining_accounts`, in id order, and the first active one within its window applies.
- **PRO `init` does not register the alt token.** `alt_token` is stored in the config. Registration is done with `pro_add_payment_token(is_base = false)`.
- **Destination accounts.** The program checks that `executive_destination.owner` and `development_destination.owner` are the config wallets, and that the mint is the payment mint. The paying wallet must be the owner of the `source` account (`InvalidWallet`).
- **Nonexistent account errors.** Examples: unlinked wallet, nonexistent promo code, pending link never approved. They come out as Anchor's `AccountNotInitialized`, not with the Solidity error name.
- **Initialization.** `pro_initialize` and `radio_initialize` accept the first caller. The deploy script should call them right after the deploy.
- **Views** (`getUser*`, `pageDueUsers`, `isPaymentDue`, `getConfig`...) do not become instructions. They are read from the accounts: `fetch` or `getProgramAccounts`.
- **Events.** Only billing, registration and plan change events remain (`*UserRegistered`, `*PaymentTaken`, `*PaymentSkipped`, `*SubscriptionChanged`). The rest of the state is read from the accounts.

## What was left out

- `Proxy.setImplementation` and Radio's `upgradeTo` (UUPS): replaced by the program upgrade authority.
- `renounceOwnership` (Ownable): not used and would leave Radio without an owner.
- The Proxy's `receive()`: the program does not receive SOL.
- Read-only functions (views).
