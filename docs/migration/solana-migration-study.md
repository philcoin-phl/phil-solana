# EVM → Solana migration study: phil-web and phil-defi

*Nov 23, 2026 · initial study*

**Provenance legend:** **[measured]** = read in the code or in an RPC response during this analysis · **[derived]** = calculation based on something measured · **[external]** = how Solana or a vendor works, not in the Phil code · **[assumption]** = needs confirmation.

**What was analyzed** (so nobody has to reread it for nothing):

| Repo | Version | Role |
|---|---|---|
| `philsocial-web` (the "phil-web") | `origin/develop` 86124404, Nov 17 | Next.js, embedded wallet and social features paid in crypto |
| `phil-defi` | `origin/develop` 12acdc6, Nov 17 | Vue 3 + Ionic + Capacitor: PRO, Radio, swap, airdrop, staking, lending |
| `philsocial-api` | `origin/develop` 5cdc4035, Nov 18 | Backend that verifies payments, signs with KMS and runs keepers |
| `rewards-server` | `feat/gp-claims-endpoint` f6da1b1, Nov 18 | Pays out the GP → PHL claim |
| `phil-contracts(-radio)`, `rewards-contracts`, `payment-processor`, `give-swap-contracts` | most recent local branches | Solidity contracts |

The mobile app (`philsocial-app`) was left out, because it moves to Givet Points only.

---

## 1. Summary in 6 points

1. **Solana does not start from scratch in the frontends.** Both apps already have a working non-EVM network, **Endless** (Ed25519 keys, same as Solana), behind a per-network interface **[measured]**: web `ChainClient.ts:25-105`, defi `services/blockchains/*`. phil-web already has SLIP-0010 derivation (`Endless/slip10.ts`); for Solana it only needs the path changed to `m/44'/501'/0'/0'` **[external]**. **The user's current seed phrase works on Solana**, so nobody needs a new backup **[derived]**.
2. **The Solana code that already exists in phil-defi is not a usable base.** It only shows balance and transfers SOL, and it is **broken in the embedded wallet**: the address stored for Solana is the EVM `0x` one (`WalletStore.ts:644-653`, verified) **[measured]**. It does not touch PHL or any paid feature.
3. **The heavy lifting is in the contracts and the backend, not the screens.** Seven features need to become a Solana program or switch patterns: PRO (PaymentProcessor), Radio, the PHL pool on Uniswap v4 with a hook, airdrop (Campaigns), Founders/UnitSale, Sale, and the backend payouts (GP claim, ambassador).
4. **PHL needs at most 9 decimals on Solana.** The on-chain supply is 5,000,000,000 with 18 decimals **[measured, Polygon RPC]**. An SPL token balance is a `u64` **[external]**: with 18 decimals the largest representable amount is 18 PHL, with 9 decimals it is 18.4 billion **[derived]**. Every unit conversion in the three repos depends on this.
5. **The database today would break Solana addresses.** Addresses are stored lowercased (`wallet/account/service.py:21`, `GpClaims.py:29`) and some columns are `String(42)` and `String(66)` **[measured]**. Base58 is case-sensitive, an address is 32 to 44 characters, and a transaction signature is about 88 **[derived]**.
6. **Server custody does not need a different model.** AWS KMS supports Ed25519 keys (`ECC_NIST_EDWARDS25519`) and the `@solana/keychain-aws-kms` package exists **[external, AWS docs]**. The current secp256k1 KMS signer (`founder/kyc/kms_signer.py`) gets a sibling; it does not need to become a hot wallet.

**Conclusion for "getting the base ready":** we can do a **Phase 0** right now, without touching Solana, that removes EVM assumptions from the database, the validations and the interfaces (section 5). It is cheap, changes nothing for the user, and turns the future migration into "write the Solana adapters" instead of "hunt for `0x` across 60 files".

---

## 2. Decisions that block everything else (business, not code)

| # | Decision | Why it blocks | Data we already have |
|---|---|---|---|
| D1 | **Which token goes to Solana: PHL or GIVE?** | A **PHL → GIVE** migration is already underway: escrow on Polygon plus a relayer delivering native GIVE on the "Give Blockchain", an EVM L1 (`give-swap-contracts/PLAN.md:35-74`) **[measured]**. Two parallel migrations for the same holder is a product risk. | The Give Blockchain RPC is down, NXDOMAIN (`PLAN.md:283`) **[measured in the doc]** |
| D2 | **How the balance crosses over:** burn/escrow on Polygon + mint on Solana via our own relayer, or a market bridge (Wormhole NTT etc.) | Determines whether a migration contract exists and who operates the relayer | The "escrow + relayer" pattern **has already been designed and audited** in give-swap (Option A). It can be reused, changing only the destination. Difference: the Solana address is **not** the same as the EVM one, so the user has to provide and prove the destination address **[derived]** |
| D3 | **PHL SPL decimals:** 9, 8 or 6 | Every `parseUnits` / `to_wei` conversion | Ceiling of 9 decimals (summary point 4) |
| D4 | **What dies with GP instead of migrating** | Each retired contract is one less Solana program to write and audit | Candidate list in section 3 |
| D5 | **Does the platform pay the user's fee (fee payer)?** | On Solana the fee payer can be a different account **[external]**. The backend can sponsor the transaction, and the user does not need to hold SOL. This replaces the entire gas UI. | Today defi has gas in 29 files **[measured]** |

---

## 3. Map by feature: what exists and where it goes

Possible destinations: **Rewrite** (new Anchor program) · **Ready-made pattern** (use something that already exists on Solana) · **Retire?** (candidate to die with GP; the decision belongs to product).

| Feature | Where it lives today | Who uses it | Suggested destination | Size |
|---|---|---|---|---|
| Embedded wallet: create, import, send, balance | web `WalletService.ts`, `EVMClient.ts`; defi `WalletStore.ts`, `ethereum.ts` | web, defi | **Ready-made pattern**: `SolanaClient` modeled on `EndlessClient`, `m/44'/501'` derivation from the same phrase, SPL + ATA | M |
| Balances and history | BalanceProxy (multicall), Etherscan V2, `getLogs` | web, defi | **Ready-made pattern**: `getTokenAccountsByOwner`, `getSignaturesForAddress` or an indexer (Helius etc.) **[external]** | M |
| **PRO subscription** (PaymentProcessor) | 2485-line ABI; `registerWithPlan`, keeper with `transferFrom` | web, defi (entry gate), backend reads | **Rewrite.** Recurring billing becomes an SPL *delegate* + program. SPL only allows **one delegate per token account** **[external]**, which conflicts with other approves | L |
| **PhilRadio** (RadioSubscription) | `subscribe(uuid,tier,plan)` + keeper `processPayments` via KMS | defi, backend | **Rewrite.** Same pattern as PRO. Worth merging both into a single program | M |
| **PHL/USDT pool** (Uniswap v4 + hook: minimum per sell, daily cap, dynamic sell fee, Permit2) | web `phlPool*`, defi `PhlPool.ts`, `usePhlPoolSwap.ts` | web, defi | **Ready-made pattern + custom rules.** Pool on a Solana AMM (Raydium, Orca, Meteora) **[external]**. The hook rules need a custom program in front of the pool, or a Token-2022 transfer hook (which catches **every** transfer, not just sells) **[external]** | L |
| Aggregated swap (1inch) | routes `/api/swap/*`, `oneInch.ts` | web, defi | **Ready-made pattern**: Jupiter **[external]** | S |
| **Airdrop** (Campaigns) | `approve` → `proposeCampaign`; backend `approveCampaign` / `addToWhitelist` | web, defi, backend | **Retire?** A GP-funded airdrop already exists (`airdrop/service.py:117-122`) **[measured]**. If it stays on-chain: merkle distributor **[external]** | M |
| **Founders / UnitSale + NFT certificate** | `UnitSaleV2` (Chainlink), `OwnershipCertificate` ERC-721; KYC via KMS | backend (+ founders front end) | **Rewrite** (sale + Metaplex). Oracle: Pyth/Switchboard instead of Chainlink **[external]** | L |
| **PHL Sale** (EIP-712 quote + ERC-20 delivery) | `sale/quote`, `sale/webhook`, `sale/recovery` | backend, `phl-sale` | **Rewrite**: Ed25519 signature instead of EIP-712 and SPL delivery | M |
| **GP → PHL claim** | `rewards-server/gp_claims.py` (PHL `transfer` from the hot wallet) | backend | **Swap the payer**: SPL transfer signed by KMS Ed25519. It is the **only GP → chain bridge that stays alive** **[measured]** | M |
| Ambassador payout | `ambassador_treasury/client.py` (ERC-20 `transfer` via KMS) | backend, defi | **Swap the payer** (same SPL payer as the item above) | S |
| Payment verified by txHash (ads, KYC fee, claim-payment) | `integrations/web3/transfer.py`: one pattern copied 3× | web, backend | **Ready-made pattern**: verify the SPL transfer in the transaction. Build **one** verifier per network | M |
| Donation to a cause | stores txHash **without verifying** (`cause/donation/service.py:20-36`) | web | Already GP when the flag is on. **Retire** the on-chain path | S |
| Legacy rewards (`createTicketAndClaim`) | rewards-server + `RewardsLibraryV2` | backend | **Retire**: already blocked by `require_legacy_onchain` with GP on **[measured]** | — |
| StablePool (USDC/USDT "staking") and WBTC/WETH/WXRP Lending | defi `StablePool.ts`, `WBTCLanding.ts` | defi | **Retire?** Custom protocols; rewriting them is the most expensive item of all | L |
| PHL staking on BSC | read-only | web | **Retire?** or keep reading BSC | S |
| WalletConnect / Reown | `eip155` only | web, defi | **Ready-made pattern**: `solana:` namespace (`solana_signTransaction`, `solana_signMessage`) **[external]** | S |
| Onramper | networks `ethereum`, `bsc`, `polygon`; the signing route rejects addresses that don't start with `0x` | web, defi | **Config**: add the Solana network and remove the `0x` regex | S |
| phil-web → phil-defi bridge | sends encrypted mnemonic + EVM/Endless addresses, **no Solana** | web, defi | **Config**: include the Solana address | S |

**[derived]** If D4 retires on-chain Airdrop, StablePool, Lending, legacy Rewards and BSC Staking, **4 Solana programs remain to be written**: Subscriptions (PRO + Radio), Pool rules, Founders/UnitSale and Sale. The rest is ready-made patterns or configuration.

---

## 4. What changes in each layer

### phil-web (philsocial-web)
- **Already helps:** the `ChainClient` interface with `secretType`, Endless as a second network, `slip10.ts`, and PIN-encrypted keys (PBKDF2 600k + AES-GCM) that are already network-agnostic **[measured]**.
- **EVM leaks in the interface:** `ChainClient.ts:1-10` imports types from `EVMClient` (`gasPrice`, `nonce`, `EtherscanTransaction`). Endless fakes the Etherscan format (`EndlessClient.ts:401`).
- **19 feature files call `EVMClient` / `createPolygonClient` directly**, bypassing the interface (ads, airdrop, my-wallet, pro).
- **Identity:** `POST /v2/wallets` registers **only the EVM address** (`walletRegistrationService.ts:11-22`). A wallet imported **by private key** cannot derive Solana (`WalletService.ts:61-72`). We need to define what happens to these users.
- `0x` address and hash regexes in ~8 files; `parseUnits` / `formatUnits` in 15 files; hardcoded decimals in ad payment (`adPaymentService.ts:316-363`).

### phil-defi
- **Already helps:** dispatch by network name, per-network `AssetsMetadata.json`, network-agnostic SQLite tables, CSP already allowing `*.solana.com` **[measured]**.
- **Literal `'polygon'` in the paid features:** `useRadioSubscription.ts:123,152,199`, `usePayments.ts:266`, `useStablePool.ts:350`, and `CHAIN_NAME = 'polygon'` in `chain.ts:177`.
- **Hand-built calldata** (per-contract parsers) and the "unsigned tx hex → sign" flow are all EVM.
- Existing Solana code: **discard or fix**. The wrappers in `hdwallet.ts:224-342` have no caller; `buildTransaction` builds the transaction without `recentBlockhash` (`solana.ts:166-227`) **[assumption: fails on send; not executed]**.

### Backend (philsocial-api + rewards-server)
- **Already helps:** the whole GP ledger is off-chain, the `GIVET_POINTS` flag turns off the legacy on-chain flows, login via Cognito (no wallet login), and *ports* already designed (`Web3Provider`, `PhlTokenProvider`, `AmbassadorTreasuryProvider`, `OnchainSubscriptionProvider`, `RewardsTicketProvider`) **[measured]**. Today they leak EVM concepts (`from_block`, `nonce`, `uuid_to_bigint`).
- **Data:** address lowercasing, `String(42)` / `String(66)`, `last_synced_block` (becomes *slot* on Solana), `price_e18`.
- **Signers:** KMS secp256k1 (ambassador, Radio, Founders) and two local keys (`CAMPAIGN_ADMIN_PRIVATE_KEY`, `SALE_SIGNER_PRIVATE_KEY`), plus the rewards-server `PRIVATE_KEY`.
- **Indexing:** QuickNode/Alchemy webhooks with EVM log format and `get_logs` by block range. On Solana the source becomes transaction webhooks (Helius or similar) and *commitment* (`confirmed` / `finalized`) replaces "N confirmations" **[external]**.

---

## 5. Phase 0: "base ready", without touching Solana

These are changes that **change nothing for the user today**, run on EVM and remove network assumptions. They are ordered by value/cost.

### Backend (do this first: bad data written now becomes a data migration later)
| # | Change | Where |
|---|---|---|
| B1 | Stop lowercasing addresses. Normalize **per network** (EVM: checksum; Solana: as received) | `wallet/account/service.py:21`, `rs/.../GpClaims.py:29`, `luffa/repository.py:17`, KYC Dynamo GSI |
| B2 | Widen the columns: address → 64, tx_hash → 128 | `gp_claims.user_address` String(42) and `tx_hash` String(66) (`Tickets.py:75,79`); `causes_donations.tx_hash` (`cause/orm.py:136`); `referral.tx_hash` (`referral/orm.py:24`) |
| B3 | A `chain` column everywhere that stores an address or tx_hash and doesn't have one yet | `wallet_accounts`, `gp_claims`, airdrops (`onChainId` with no network), donations. Includes the unique index `uq_gp_claims_wallet_month` |
| B4 | **One** per-network address/hash validation module, replacing the scattered regexes | `wallet/account/schemas.py:7`, `points/claim/constants.py:35`, `rewards_ticket/constants.py:9`, `payment_verification/service.py:34`, `wallet/token/constants.py:9` |
| B5 | **One** payment verifier (port + EVM implementation), used by ads, claim-payment and KYC fee | today it is copied in `ad/payment`, `reward/claim/payment_verification`, `verification/service.py` |
| B6 | Convert amounts using the token's `decimals`, never `to_wei(...,"ether")` | `rs/gp_claims.py:168` |
| B7 | **Proof of ownership when linking a wallet** (message signature). It is already needed today and the design already serves both networks (EVM `personal_sign` / Solana `signMessage`) | `wallet/account/routes.py:14-21`, QR link (`link/service.py:24-40`). Today the GP payout trusts an address the user merely declared |

### phil-web
| # | Change | Where |
|---|---|---|
| W1 | Remove EVM types from the `ChainClient` interface (fee and history in a neutral format) | `ChainClient.ts:1-10`, `EVMClient.ts:112-200` |
| W2 | Route the flows that **will survive** through the interface, instead of calling `EVMClient` directly | the 19 feature files |
| W3 | Register **all** of the user's addresses with their network (EVM + Endless today, Solana tomorrow) | `walletRegistrationService.ts`, `WalletSetupScreen` |
| W4 | Consolidate address/hash validation and unit conversion in one place | ~8 + 15 files |

### phil-defi
| # | Change | Where |
|---|---|---|
| D1 | **Fix or hide Solana:** today it shows up in the selector on mainnet with the wrong address | `WalletStore.ts:644-653`, `TopSelector.vue` |
| D2 | Remove the literal `'polygon'` from the features and read the network from config | `useRadioSubscription.ts`, `usePayments.ts`, `useStablePool.ts`, `chain.ts:177` |
| D3 | Centralized address validation (today in 6 files) | `chain.ts:45`, `address.ts`, `onramper.ts`, `PayoutAddressCard.vue`… |
| D4 | Bridge with phil-web also carrying the Solana address | `walletBridge.ts`, `usePhilsocialWalletConnect.ts` |
| D5 | Cleanup: unused `bip32`, `swapExactUSDTForPHL`, dead Solana wrappers, `campaignsAbi.json` | — |

### Proof of concept (the only task that touches Solana, on devnet)
| # | What | Why |
|---|---|---|
| S1 | Test PHL mint with 9 decimals, KMS Ed25519 key, and the rewards-server paying a GP claim in SPL on devnet | It is the simplest end-to-end path. Validates KMS, decimals, database (B1-B3) and confirmation by commitment, without any Anchor program |

---

## 6. After Phase 0: suggested migration order

1. **Decisions D1-D5** settled.
2. **Wallet + balance + send** in both front ends (`SolanaClient` modeled on Endless) + WalletConnect `solana:` + Onramper Solana.
3. **Backend payers** (GP claim, ambassador) in SPL via KMS Ed25519.
4. **Solana payment verifier** (ads, KYC, claim-payment).
5. **Subscriptions program** (PRO + Radio), with an audit. It is defi's entry gate, so it needs to coexist with the EVM version (read both networks until the last subscription expires).
6. **PHL token**: mint + balance migration (D2) + **pool** with the hook rules.
7. **Founders/UnitSale and Sale**, if they continue.
8. Turn off the EVM paths.

---

## 7. Side findings (valid now, with or without Solana)

| Finding | Where | Severity |
|---|---|---|
| QuickNode URLs **with key** embedded in the browser bundle | web `shared/wallet/blockchain/metadata.json:5,26,48` | High: rotate the key |
| QuickNode URL with token as a **hardcoded default in the code** | `rewards-server/.../rewardsabi.py:167` | High: rotate the key |
| Wallet linking **without proof of ownership**, and the GP payout pays to that address | `wallet/account/routes.py:14-21` | High (see B7) |
| Donation with txHash stored **without verification** | `cause/donation/service.py:20-36` | Medium (blocked with GP on) |
| Claim-payment and KYC fee do not tie the **sender** to the user | `payment_verification/service.py:129-185`, `verification/service.py:128-175` | Medium |
| defi keystore protected by a **4-digit PIN** (10,000 combinations) | `hdwallet.ts:13-16` | Medium |
| defi uses **USDC.e** (bridged) and web uses **native USDC** | `defi chain.ts:79-88` vs web `AssetsMetadata.json:29` | Low, but matters when mapping stablecoins to SPL |

---

## 8. Open questions

1. Does the PHL → GIVE migration (give-swap) continue? If so, which token goes to Solana?
2. Do StablePool, Lending and on-chain Airdrop keep existing after GP?
3. Does the GP → PHL claim continue in the mobile app? If the app "has no blockchain", who receives the PHL and in which wallet?
4. What do we do with phil-web users who imported a wallet **by private key only**? Without a seed phrase, the Solana address cannot be derived.
5. Where does the Radio keeper (`process_payments`) run? It has no caller inside `app/` **[measured]**; **[assumption]** it is an external job.
