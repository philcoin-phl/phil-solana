# Blockchain integration map: EVM → Solana

**Scope:** everything that touches the blockchain in phil-web and phil-defi, in the backends that serve them, and in the on-chain contracts. The mobile app is out of scope (it moves to Givet Points).

**Date and baseline:** Nov 23, 2026. Code read at:

| Repository | Branch / commit |
|---|---|
| philsocial-web (phil-web) | `origin/develop` 86124404 |
| phil-defi | `origin/develop` 12acdc6 |
| philsocial-api | `origin/develop` 5cdc4035 |
| rewards-server | `feat/gp-claims-endpoint` f6da1b1 |
| backoffice-api | `origin/main` f11841d |
| Contracts | phil-contracts, phil-contracts-radio, payment-processor, rewards-contracts, give-swap-contracts |

On-chain state (owner, balance, counts) was read on Polygon with read calls on Nov 23.

**Provenance marks:**
- **[measured]**: it is in the cited file, line or on-chain read.
- **[derived]**: a calculation or inference made from something measured.
- **[external]**: comes from knowledge about Solana, not from the code.
- **[assumption]**: it is an assumption.

**Per-layer detail, with file and line for each link:**
- `inventories/1-phil-web.md`
- `inventories/2-phil-defi.md`
- `inventories/3-backends.md`
- `inventories/4-contracts.md`

---

## 1. The size of the thing

| Layer | What touches the chain | Source |
|---|---|---|
| Contracts | 29 contracts; 23 with a mainnet address; **14 live with Philcoin logic** | [measured] inv. 4 §a |
| phil-web | 32 features (30 with a real integration); 12 contract families; 11 external services; 16 backend endpoints with on-chain data | [measured] inv. 1 |
| phil-defi | 31 features (11 need a new program); literal `'polygon'` **142×** across 32 files; 53 approve/allowance calls | [measured] inv. 2 |
| Backends | 46 flows (30 api, 10 rewards-server, 6 backoffice); 5 signers; 16 jobs, webhooks and keepers; 89 endpoints; ~27 columns with an address or hash; 38 `.lower()` on addresses | [measured] inv. 3 |

**With `GIVET_POINTS` on, only these turn off:** on-chain donation and the referral, social, monthly and earnings claims.

**Still on-chain:**
- PHL sale
- ad, badge and fee payments
- ambassador
- PRO and Radio subscriptions
- founders
- on-chain airdrop
- GP→PHL bridge

[measured] inv. 3

---

## 2. Map by feature (across all layers)

Possible destinations:
- **Retire.**
- **Solana pattern:** SPL, Jupiter, Metaplex, merkle distributor, indexer.
- **New program:** Anchor.

Effort: **S** = days · **M** = 1–3 weeks · **L** = more than 3 weeks.

### 2.1 PHL token and liquidity

**On-chain** [measured]:
- Contract: Polygon `0x24c80D7F…7334`, immutable.
- **There is no source code in any repo**: the functions were read from the bytecode.
- Supply of 5B, equal to the cap. It has role-based mint/burn and `permit`. No pause, blacklist or fee. The owner is an EOA `0x1eFE…`.

**State to migrate** [measured]:
- the balances of all holders;
- 1.49M PHL in the Airdrop escrow;
- 957k in PHLSale;
- 495k in the hot wallet `0xc421…`;
- the v4 liquidity: about 600k PHL and 999 USDT, according to the August HANDOFF.

**Destination:** **Solana pattern**. SPL mint, or Token-2022 if the pool hook goes that route (see 2.5).

**Decimals:** at most **9**, because 5e27 does not fit in a `u64` [derived].

**Effort:** **L**. Includes snapshot, re-issuance or bridge, CEX and listings.

**Across all layers:** the `1e18` scales (`price_e18`, `USDT_PHL_SCALE=10**30`, `MAX_DELIVERY_PHL_WEI`, `value_wei`, `parseUnits(…,18)`) change [measured] inv. 3 §cross-cutting 3.

### 2.2 Wallet and identity (keys, address, linking)

| Layer | Today | Change | Eff. |
|---|---|---|---|
| web | BIP-39 seed → EVM + Endless (`slip10.ts`, Ed25519). Keys in IndexedDB encrypted by PIN | derive `m/44'/501'/0'/0'` with the same `slip10.ts` [derived]. **A wallet imported by secp256k1 private key has no Solana address**: these users need to create a new wallet | S / M |
| web | backend registration of the EVM address only (`walletRegistrationService.ts`) | register the Solana address, with its network | M |
| web→PRO | the `postMessage` bridge goes to `NEXT_PUBLIC_PRO_DASHBOARD_URL` and carries the EVM and Endless addresses | include Solana. **That this destination is phil-defi is an [assumption]** | S |
| defi | ethers keystore (secp256k1) with a 4-digit PIN, written once per chain. **Solana receives the EVM 0x** (`WalletStore.ts:644-653`, including devnet and testnet). `solana.ts` breaks on `new PublicKey('0x…')` | curve-agnostic keystore (encrypted mnemonic) and **migration of current users' SQLite** | M |
| defi | connect external wallet (WalletConnect `eip155`) | Wallet Adapter (Phantom/Solflare) or `solana:` namespace [external] | M |
| backend | 38 `.lower()` on addresses; 9 `^0x…{40}$` regexes + EIP-55 checksum; KYC Dynamo GSI indexed in lowercase; Luffa in lowercase | normalize **per network** (base58 is case-sensitive); a single validator | M |
| backend | wallet linking **without proof of ownership**, and the GP payout goes to that address | ed25519 `signMessage` on linking [external] | M |
| backend (NestJS `backend`) | login by EVM signature and indexers for 5 networks | **out of scope**: phil-defi does not call this backend (0 occurrences) [measured]. It seems to belong to the mobile app [assumption] | — |

### 2.3 Reading: balances, history, prices, explorer

| Layer | Today | Destination | Eff. |
|---|---|---|---|
| web/defi | balance via `ParserBalanceProxy.balancesOf` (contract **without source**, read-only) or per-token `balanceOf`; history via Etherscan V2 and `getLogs`; links to polygonscan | `getTokenAccountsByOwner`; history via `getSignaturesForAddress` or an indexer (Helius) [external]; links to Solscan. The BalanceProxy is retired | M |
| web | prices come from the backend (`/v2/wallets/tokens/prices`) | change the ids on CMC | S |
| defi | PHL price read from the pool | Jupiter Price or reading the pool | S |
| backend | `PhlTokenClient` always on Polygon mainnet; the backoffice ledger indexes treasury transfers | `getTokenAccountBalance`; index the treasury ATA | S / M |

### 2.4 Send and receive

| Layer | Today | Destination | Eff. |
|---|---|---|---|
| web/defi | ERC-20 `transfer`, EIP-1559 gas, nonce | `transferChecked` + `createAssociatedTokenAccountIdempotent` + blockhash + priority fee [external]. Fee paid in SOL (decide who sponsors it, D5) | M |

### 2.5 Swap and PHL pool

| Piece | Today | Destination | Eff. |
|---|---|---|---|
| Aggregated swap | 1inch (`/api/swap/*` routes on web; `FEATURES.swap1inch` on defi) | Jupiter [external] | M |
| **PHL/USDT pool + hook** | Uniswap v4: `PHLSizedFeeHook` `0xCfF2…` (**not in git**), UniversalRouter, Permit2, V4Quoter. The on-chain fee today is **1% on buy and 25–35% on sell**. The 10k PHL daily cap **expired on Sep 2** [measured]. defi shows something else: 50–70% in the `phlPool.ts:59-61` config, which is outdated [measured] | **There is no ready-made equivalent.** No major AMM accepts per-swap logic [external]. Options: Token-2022 Transfer Hook (catches **every** transfer; a size-based variable fee can't come from it), Meteora with dynamic fee, or a custom AMM | L |
| Buy on web | behind the `buy_phl` flag (default false) | same | — |

### 2.6 PHL sale (PHLSale)

**On-chain:** `0x4957…` on Polygon, immutable, with an inventory of 957k PHL. The quote is EIP-712, signed by the local key `SALE_SIGNER_PRIVATE_KEY` [measured].

**Backend:**
- `sale/quote`: generates the signed quote.
- `sale/webhook/{chain}`: receives the payment webhook (QuickNode Streams).
- `sale/recovery`: `SaleDeliveryRecoveryMonitor`, which recovers stuck deliveries.

**Problem:**
- The buyer pays USDT on **Ethereum**, and the order is matched to the payment by the **same address on both chains** (`sale/webhook/service.py:81`) [measured].
- A Solana address does not match an Ethereum address, so this rule breaks.

**Destination:** a small **New program**. The signature becomes ed25519, verified through the Instructions sysvar [external]. Matching is done by order id instead. Delivery becomes SPL + ATA.

**Effort:** **M–L**.

### 2.7 PRO subscription (PaymentProcessor v2)

**On-chain:** `0xf754…` on Polygon, with **106 users**. It is a per-selector proxy owned by the **EOA hot wallet `0xc421…`** [measured].

**How it works today:**
- The user grants `approve(MaxUint256)`.
- A KMS keeper pulls the payment with `transferFrom`.
- There are linked wallets, offers and promos.

**Where it shows up:**
- **web:** `/pro` route, behind the `pro_subscription` flag; gas is estimated via Etherscan.
- **defi:** every route with `requiresPayment` reads the contract on navigation (60 s cache), which puts the contract on the **critical path** of navigation.
- **Backend:** checkout and status; Alchemy/QuickNode webhook; indexer starting from `last_synced_block`.

**Destination:** **New program**.
- The allowance becomes an **SPL delegate**. SPL only allows **one delegate per token account**, and PRO and Radio both charge in USDT from the same wallet [external].
- That is why the proposal is to **merge PRO and Radio into a single subscription program**.
- **The 106 subscribers need to authorize again** [derived].

**Effort:** **L**.

**Legacy:** v1 `0xB1d5…` (27 users) and the "dev on mainnet" `0xE65a…` (33 users) are retired.

### 2.8 PhilRadio (RadioSubscription)

**On-chain:** the proxy in use is `0x7502…`, with 1 user [measured].
- This proxy **does not appear in any deploy script**.
- The proxy that is in the broadcast, `0xa110…`, is orphaned.

**Keeper:** a GitHub Actions cron runs every hour, triggers an ECS task `renew_radio_subscriptions.py` and signs with KMS [measured].

**Where it shows up:**
- **defi:** web only (outside Capacitor). The "withdrawal wallet" validates a TRC-20 (Tron) address and sends nothing [measured].

**Destination:** goes into the single subscription program (2.7). The keeper becomes a crank: the current cron calling the program instruction.

**Effort:** **M**, counted together with 2.7.

### 2.9 Airdrop (AirdropCampaign)

**On-chain** [measured]:
- Contract `0xea58…`, with **1,168 campaigns and 1.49M PHL in escrow**.
- **Flaw:** `addToWhitelist` does not restrict who calls it.

**Where it shows up:**
- **web:** create (no flag), whitelist, claim (`claim_airdrops` flag), delete.
- **defi:** create, manage and claim.
- **Backend:**
  - `approveCampaign` / `addToWhitelist` with the local key `CAMPAIGN_ADMIN_PRIVATE_KEY`;
  - QuickNode webhook;
  - `AirdropTxReconcileMonitor`;
  - the on-chain id is the record key and `uuid_to_bigint` is the userId.

**An alternative already exists:** GP-funded airdrop, which skips the chain (`airdrop/service.py:117-120`) [measured].

**Destination:** **Retire?** (decision D4).
- If retired: return the escrow and keep only the GP airdrop.
- If kept: PDA escrow or merkle distributor [external].

**Effort:** **L** if kept.

### 2.10 Payments verified by hash (ad, verification badge, claim fee) and donation

**Web:**
- Signs the transaction, stores the bytes, broadcasts and recovers later, using the **nonce** to detect replacement [measured].
- On Solana the tx **expires with the blockhash**, so this recovery has to be redone [derived].

**Backend:**
- `integrations/web3/transfer.py` is the shared verifier (used by `ad/payment` and by the sale).
- There are **2 inline copies**: `reward/claim/payment_verification` and `verification/service.py`.
- Donation stores the txHash **without verifying**, and the route returns 403 with GP on [measured].

**Destination:** **Solana pattern**. One verifier per network: `getTransaction(finalized)` + diff of `pre/postTokenBalances` [external]. On-chain donation is retired.

**Effort:** **M**.

### 2.11 GP → PHL bridge and ambassador payout

**GP → PHL bridge:**
- Path: `POST /points/claims` → rewards-server `POST /claims` → ERC-20 `transfer`.
- The hot wallet uses the local key `PRIVATE_KEY`, with `nonce_manager` and a global lock.
- Finality is 64 blocks [measured].

**Ambassador:**
- `ambassador_treasury/client.py` transfers USDT with KMS.
- Handles the "nonce superseded" case.

**Destination:** **Solana pattern**. SPL `transferChecked` + ATA, signed by an Ed25519 key in KMS (`ECC_NIST_EDWARDS25519` [external]). The nonce goes away and blockhash and priority fee management comes in.

**Effort:** **M**. It is **the only GP → chain bridge that survives GP**, which makes it the best first flow to prove the base.

### 2.12 Legacy rewards (Rewards contract)

**On-chain** [measured]:
- Proxy `0x3E41…`, owned by the hot wallet `0xc421…`.
- The contract does the 50/40/10 split on-chain.

**Backend:**
- The referral, social, monthly and earnings claims already return 403 with GP on.
- `ClaimConfirmer` runs as a thread in the rewards-server.

**Destination:** **Retire**. Before the cutover, the pending V1 requests have to be settled.

### 2.13 Founders / Membership

**On-chain (mainnet):**
- `MembershipSale` `0xB4b7…`: 4 memberships.
- `MembershipCertificate` `0x66f0…`: 3 NFTs with a transfer lock.
- Both are UUPS, with KMS as the owner [measured].
- **Source problems:**
  - The Certificate is **not in git**.
  - The mainnet Sale impl **does not match any revision in the repo** [measured].

**Testnet:** `UnitSale`/`UnitSaleV2` + `OwnershipCertificate` exist only on Amoy and Sepolia.

**Backend:**
- An approved KYC becomes an on-chain transaction with KMS and Chainlink.
- KYC and mint **sweep all chains with no environment filter**, so Ethereum mainnet is called even in dev [measured].
- There is also an Alchemy webhook.

**Destination:** **New program** (sale + KYC + referral) plus Metaplex Core with the Freeze plugin for the lock. Pyth instead of Chainlink [external].

**Effort:** **L**.

### 2.14 PHL → GIVE migration (give-swap) and registries

**give-swap** [measured]:
- `PHLGiveSwapLocked` v3 + `lGIVE` on Polygon, and `GiveClaim` on **BSC**.
- It is a demo, with 5 positions.
- The `README`/`PLAN.md` are obsolete: the repo's own HANDOFF says to ignore them.

**Registries:** `AgreementRegistry` + `TermsOfUseRegistry` (EIP-191 signature per wallet).

**Destination:** depends on **D1 (PHL or GIVE)**. The registries become a minimal program, or stay off-chain as historical proof [derived].

**Effort:** **S** each.

### 2.15 StablePool, Lending, PHLD

**WBTC/WETH/XRP Lending:** 3 markets in prod, **empty** (0/0/0) [measured]. The front end swaps the labels of the WETH and XRP markets.

**stablePool and PHLD:** contracts **without source code**, owned by an EOA with EIP-7702 delegation [measured]. NestJS monitors a different StablePool (`0xb739…`) from the one defi uses (`0x95A8…`).

**Destination:** **Retire** lending. StablePool and PHLD: **investigate before deciding**.

### 2.16 Onramper and WalletConnect

**Onramper:**
- Today it only works with ETH, BSC and Polygon.
- The signing route rejects addresses that are not `0x`.
- Destination: config `networkWallets=solana:<addr>` [assumption: Onramper supports Solana].
- Effort: **S**.

**WalletConnect / Reown:**
- Today it only uses the `eip155` namespace.
- Destination: `solana:` namespace [external].
- Effort: **S–M**.

---

## 3. Cross-cutting infrastructure (affects every flow)

| Item | Today [measured] | On Solana |
|---|---|---|
| **Signers** | KMS secp256k1 (MembershipSale, Radio keeper, PP keeper, ambassador, founders); local keys `CAMPAIGN_ADMIN_PRIVATE_KEY`, `SALE_SIGNER_PRIVATE_KEY`, `PRIVATE_KEY` (rewards-server); hot wallet `0xc421…` is the **owner** of Rewards and PP v2 | Ed25519 keys in KMS [external]; program admin via Squads (multisig) [external]; separate the quote key from the delivery hot wallet |
| **Jobs** | 6 in-process monitors (`main.py:116-122`), hourly Radio cron on GitHub Actions, ClaimConfirmer, backoffice ledger, backfills | the same jobs, with `getSignatureStatuses` / `getSignaturesForAddress`; crank = cron calling an instruction |
| **Webhooks** | QuickNode Streams (sale, airdrop), Alchemy (founders, PP/Radio), HMAC per provider | Helius or QuickNode Solana [external]; Anchor events come from the `Program data:` logs |
| **Indexing** | `get_logs` by range, `last_synced_block`, 64/60 blocks of finality | cursor by signature or slot; `finalized` commitment |
| **Nonce and gas** | `nonce_manager.py`, `gp_claims.nonce`, `ambassador_payouts.nonce`, EIP-1559 `fee_history` | goes away; replaced by recent blockhash + priority fee + idempotent resend by signature |
| **ATA** | does not exist | every transfer to a new wallet creates an ATA (rent paid by the sender): a new operating cost [external] |
| **Data** | ~27 columns with an address or hash; `varchar(42/66)`, `String(42)` in the rewards-server; no network column; unique index `uq_gp_claims_wallet_month` | `chain` column + larger sizes (address 44, signature 88) + migration of the data already stored |
| **Env vars** | 24 required chain vars in philsocial-api (the app won't start without them) + rewards-server + backoffice | parallel Solana set (RPC, program ids, mints, keys) |
| **Network config** | defi: `chain.ts` with per-network presets, `CHAIN_NAME='polygon'`, 142 literals; web: `metadata.json` with RPCs (**QuickNode with key in the bundle**) | a single network registry per app; RPC behind a proxy |
| **Validation/units** | `0x` regex in ~9 places in the backend + several in web/defi; `parseUnits` in 15 files on web; hardcoded decimals in ad payment | one module per app; decimals read from the mint |

---

## 4. What needs to be resolved before migrating (not code, governance)

1. **No source code:** PHL, PHLD, stablePool, swapIntermediate and BalanceProxy [measured].
2. **Not in git:** PHLSizedFeeHook, MembershipCertificate, TermsOfUseRegistry, AmbassadorVault, GivetFoundingPartner.
3. **Divergence from the repo:** the mainnet MembershipSale impl doesn't match any revision; the Radio proxy in use is not in any broadcast.
4. **Owners that are EOAs:** PHL (`0x1eFE…`), Rewards and PP v2 (`0xc421…`, the backend hot wallet), Lending (`0xB8BB…`), stablePool/PHLD (`0x31eb…`). On Solana the right answer is Squads; here it would already be Safe.
5. **Hole in AirdropCampaign:** `addToWhitelist` open to any caller.
6. **Exposed secrets:** QuickNode with key in the web bundle and in the rewards-server default; `rpc:rpc@` credentials for BTC nodes in the defi `metadata.json`.

---

## 5. Summary by destination

| Destination | Items |
|---|---|
| **Retire** [derived] | Legacy Rewards, on-chain donation, Lending, BalanceProxy, V4Quoter, PP v1 and dev, Radio `0xa110…`, mocks and MembershipSaleTest, BSC staking (dead on web), dead code (`hdwallet.ts`, `Provider.ts`, `WalletService.sendTransaction`, tx cancel, Phil Ads in defi) |
| **Retire?** (product decision) | On-chain Airdrop (GP already exists), StablePool, PHLD, give-swap/GIVE |
| **Solana pattern** | SPL mint, wallet/derivation, balances/history, send, Jupiter, payment verifier, GP→PHL bridge, ambassador, Onramper, WalletConnect, registries (Memo or minimal), NFT (Metaplex Core) |
| **New program** | (1) PRO+Radio subscription, (2) PHL sale, (3) Founders/Membership, (4) pool rules, if they don't fit in Token-2022; and (5) Airdrop, if it isn't retired |

---

## 6. Decisions that block the plan

| # | Decision | What it unblocks |
|---|---|---|
| D1 | Token on Solana: PHL or GIVE? | mint, snapshot, give-swap, listings |
| D2 | Balance migration mechanism (snapshot + claim with proof of the Solana address?) | 2.1, holders, CEX |
| D3 | Decimals (max 9) | all 1e18 scales |
| D4 | Retire on-chain Airdrop, StablePool, PHLD? | number of programs |
| D5 | Who pays fees and rent (sponsored fee payer?) | send UX, ATA, operating cost |
| D6 | Pool rules: keep the size-based fee? (decides Token-2022 or custom AMM) | 2.5 |
| D7 | Wallets imported by private key: force a new wallet? | 2.2 |

---

## 7. Questions for the team

- Does `NEXT_PUBLIC_PRO_DASHBOARD_URL` point to phil-defi?
- What are the real flag values in prod (`buy_phl`, `buy_with_card`, `claim_airdrops`, `pro_subscription`)? The repo only has `.env.sample`.
- Where is the code for PHL, the hook and MembershipCertificate?
- Is the NestJS backend (`philcoin-phl/backend`) only for the mobile app?
