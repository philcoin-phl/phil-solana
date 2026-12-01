# Philcoin EVM contract inventory for the Solana migration

Date read: 2026-11-23. Repositories were read without changing anything. There were no deploys and no transactions. On-chain reads were only `cast call`/`cast code`/`cast storage` against `https://polygon-bor-rpc.publicnode.com`, the RPC the repo itself uses in `phil-contracts/script/transfer-nft-to-jerry.sh:6`.

**Provenance tags:**
- **[measured]**: file:line, broadcast read with `jq`, or on-chain response obtained in this session.
- **[derived]**: my reasoning about something measured, with the rule stated.
- **[external]**: Solana/EVM knowledge that does not come from the repo.
- **[assumption]**: hypothesis to be confirmed.

**Branches read in `phil-contracts`:**
- `origin/main` (dddb6f0, 2026-03-04): only `src/mocks/TestnetPriceFeed.sol`, `src/nft/OwnershipCertificate.sol`, `src/shares/UnitSale.sol` and `src/shares/UnitSaleV2.sol` [measured: `git ls-tree origin/main`].
- `origin/feat/dynamic-phl-reward` (75b4c5f, 2026-04-02): the same as main, plus `src/shares/MembershipSale.sol` [measured].
- Local HEAD `feat/radio-subscription` (d1121cb): contains dynamic-phl-reward (`merge-base --is-ancestor` = yes) and adds `src/sale/PHLSale.sol` (commit fbf3340) [measured].
- **Dirty working tree.** Several contracts that are in production were never committed to any branch: `src/pool/*`, `src/nft/MembershipCertificate.sol`, `src/ambassador/*`, `src/givet/*`, `src/shares/MembershipSaleTest.sol` (`git log --all -- <path>` empty) [measured]. Fetching the remote failed (`github-philcoin` does not resolve), so "origin/*" is the last state fetched locally [measured].
- `src/staking` and `src/libraries` contain only `.gitkeep` (commit ea2ebe9, "module structure"). **There is no staking contract** [measured].

---

## (a) Master table

Status legend:
- **LIVE**: address on mainnet, in use or holding relevant state.
- **ORPHAN**: on mainnet, but unused.
- **TESTNET**: only Amoy/Sepolia/BSC-testnet.
- **NOT-DEPLOYED**: source exists, no address.
- **NO SOURCE**: address in use, no code in the repos.

Effort: S = days, M = 1–3 weeks, L = more than 3 weeks [derived: size plus external coupling plus state to migrate].

| # | Contract | File (lines) | Type | Upgrade | Admin (type) | Address(es) and source | Status | Suggested Solana | Effort |
|---|---|---|---|---|---|---|---|---|---|
| 1 | **PHL (PHILCOIN)** | **no source in any repo** (bytecode of 14,141 hex chars) [measured] | ERC-20 token | immutable: EIP-1967 slot = 0 [measured] | owner and `DEFAULT_ADMIN_ROLE` = `0x1eFE3E18…5Cde`, EOA (codesize 0) [measured] | Polygon `0x24c80D7F…7334` (HANDOFF.md:67; on-chain) | LIVE | SPL Token or Token-2022 without extensions, plus holder migration | **L** |
| 2 | MembershipSale | `phil-contracts/src/shares/MembershipSale.sol` (622, working tree) | subscription/membership sale + KYC + referral + escrow | UUPS (ERC1967Proxy) [measured] | owner = KMS `0x28f7…61A8` [measured on-chain] | Polygon proxy `0xB4b75276…1DFb`, impl `0x39431a0e…e610` (`broadcast/DeployMainnet.s.sol/137/run-latest.json`; RUNBOOK.md:10) | LIVE | new Anchor program | **L** |
| 3 | MembershipCertificate | `src/nft/MembershipCertificate.sol` (133, **not versioned**) | ERC-721 NFT with transfer lock | UUPS | owner = KMS [measured] | Polygon proxy `0x66f04733…f2d5`, impl `0x2c1f5e0a…b7de` (same broadcast) | LIVE | Metaplex Core + Freeze/PermanentFreeze plugin, or Token-2022 | M |
| 4 | MembershipSaleTest + test Cert | `src/shares/MembershipSaleTest.sol` (23, not versioned) | test copy on mainnet | UUPS | KMS | Polygon proxies `0x5fc7a7b9…cef5` (sale) and `0x465eeee4…63eb` (cert) (`broadcast/DeployMainnetTest.s.sol/137`) | ORPHAN (34 test ids) | retire | — |
| 5 | Prod-test mocks | `SealedMockPriceFeed` and `SealedMockERC20` "USDM" (source not found in `src/`) | mock on mainnet | immutable | KMS | Polygon `0xb7551533…855c`, `0xb9ab1149…927d` (`broadcast/DeployProdTestMocks.s.sol/137`) | ORPHAN: removed from the sale by `CloseProdTestSlot` [measured] | retire | — |
| 6 | **PHLSale** | `src/sale/PHLSale.sol` (165, commit fbf3340) | OTC PHL sale with EIP-712 signed quote | immutable | owner = KMS. `quoteSigner` = `0x784764e2…d8d5`, EOA [measured] | Polygon `0x4957EEDC…8242` (`broadcast/DeployPHLSaleMainnet.s.sol/137`) | LIVE (956,947 PHL in inventory) | small Anchor program with ed25519 verification | S–M |
| 7 | **PHLSizedFeeHook** | `src/pool/PHLSizedFeeHook.sol` (243, **not versioned**) | Uniswap v4 hook (dynamic fee on sell, minimum, daily cap per wallet) | immutable (CREATE2), Ownable2Step | owner = KMS [measured] | Polygon `0xCfF2FB5c…E0C0` (`broadcast/DeployPHLSizedFeePool.s.sol/137`; HANDOFF.md:69). Pool ID `0xd3d066d7…f574` (HANDOFF.md:70) | LIVE | **no direct equivalent**: Token-2022 Transfer Hook or custom AMM | **L** |
| 8 | PHLMinSwapHook | `src/pool/PHLMinSwapHook.sol` (83, not versioned) | v4 hook (minimum per swap) | immutable | — | only dry-run 137: `0x2e99a8c0…e040`, codesize 0 on-chain [measured] | NOT-DEPLOYED | retire | — |
| 9 | V4Quoter (compat) | Uniswap periphery (not Philcoin code) | quoter | immutable | no owner | Polygon `0xE62f48b7…4516` (`broadcast/DeployPHLCompatibleQuoter.s.sol/137`) | LIVE (front end `phlPoolQuoter`) | retire (quote from the chosen AMM / Jupiter) | — |
| 10 | **RadioSubscription** | `phil-contracts-radio/src/radio/RadioSubscription.sol` (512, b8358f3) | recurring USDT subscription (pull + keeper) | UUPS | **live proxy**: owner = KMS, keeper = KMS [measured] | Polygon **live** `0x7502643F…4552` (impl `0x381f43d2…`), used by the front end (`phil-defi-radio-sub/src/config/chain.ts:77`, commit e28fa55 "point … at the live radio contract"), `userCount=1` [measured] | LIVE | Anchor + SPL delegate | M–L |
| 10b | RadioSubscription (old version) | `phil-contracts/src/radio/RadioSubscription.sol` (464, not versioned) | same | UUPS | owner = `0xc421EB…8Ca6`, keeper = KMS [measured] | Polygon `0xa110363e…184e` (`phil-contracts-radio/broadcast/DeployRadioSubscription.s.sol/137/run-latest.json`), `userCount=0` | ORPHAN | retire | — |
| 11 | **PaymentProcessor v2** | `payment-processor/contracts/libraries/PaymentProcessorLibrary.sol` (1,219) + `Proxy.sol` (55) | PRO subscription (multi-token pull, offers, promo, multi-wallet) | selector-based proxy (`setImplementation`), Ownable | owner = `0xc421EB…8Ca6`, EOA [measured] | Polygon `0xf7540C2A…1D9A` (`philsocial-app/.env.prod:26`; `phil-defi-radio-sub/.env.example:86`), 106 users [measured] | LIVE | Anchor + SPL delegate, merged with #10 | **L** |
| 11b | PaymentProcessor v1 | previous version (probably `rewards-contracts/payment-processor`, 1,077) [assumption] | same | selector-based proxy | owner = `0xB8BB42f4…A961`, EOA [measured] | Polygon `0xB1d56960…9FBB` (`phil-defi-onramper-v2/src/config/chain.ts:137`), 27 users [measured] | legacy (already migrated to v2 via `batchImport`?) [assumption] | retire | — |
| 11c | PaymentProcessor "dev on mainnet" | same as v2 | same | same | owner = `0xc421…` | Polygon `0xE65a51Fe…D6E9` (`philsocial-app/.env.dev:27`), 33 users [measured] | ORPHAN/dev | retire | — |
| 12 | **Rewards** (RewardsLibrary V1 + V2.1) | `rewards-contracts/rewards/contracts/libraries/RewardsLibrary.sol` (465) + `RewardsLibraryV2.sol` (181) + `Proxy.sol` (55) | reward distribution (user/charity/dev split) | selector-based proxy | owner = manager = `0xc421EB…8Ca6`, EOA (`UpgradeToV21.s.sol:14`; on-chain) | Polygon proxy `0x3E4144Fc…0F8B` (Readme.md:33; `rewards-server` env). Impl V2.1 `0xd4f90651…eDad` (`broadcast/UpgradeToV21.s.sol/137`) | LIVE | plain SPL transfers or minimal Anchor | S |
| 13 | **AirdropCampaign** | `rewards-contracts/airdrop-campaigns/contracts/libraries/AirdropCampaignLibrary.sol` (409) + Proxy | airdrop campaigns with escrow | selector-based proxy | proxy owner = KMS. Lib admin = `0x6c36729D…909a`, EOA [measured] | Polygon `0xea5838b5…7840` (airdrop-campaigns/Readme.md:33), `lastId=1168`, **1,486,051 PHL in custody** [measured] | LIVE | Anchor (PDA per campaign) or merkle distributor | M |
| 14 | Landing (lending WBTC/WETH/XRP–USDC.e) | `rewards-contracts/wbtc-lending/contracts/libraries/LandingLibrary.sol` (1,491) + Proxy | lending (supply/borrow/liquidate) | selector-based proxy | admin = `0xB8BB42f4…A961`, EOA [measured] | Polygon WBTC `0xef1e01c0…1CdA`, WETH `0x5d20e1e4…805B`, XRP `0x333c4CF3…6449` (`deployments_polygon_prod_*.json`). Test `0x66614bC7…4da6` | LIVE but **empty**: `getTotals` = 0/0/0 on all three prod ones [measured] | retire (Kamino/MarginFi if the product continues) [external] | S |
| 15 | PHLGiveSwapLocked (+ abstract base PHLGiveSwap) | `give-swap-contracts/src/PHLGiveSwapLocked.sol` (63) + `PHLGiveSwap.sol` (270) | PHL→GIVE migration (PHL disposal + locked position) | immutable, AccessControl | admin = KMS (`broadcast/DeployMainnetDemo.s.sol/137` args) | Polygon v3 `0x9dAb3A9C…27E3` (HANDOFF.md:95). v2 `0x2AEE251f…1EeA` and v1 `0xD9F91C2D…BAc2` paused [measured] | LIVE (demo with real PHL), `paused=false`, nonce 5 | reassess (see §e) | M |
| 16 | LockedGiveReceipt (lGIVE-D) | `give-swap-contracts/src/LockedGiveReceipt.sol` (121) | soulbound ERC-20 receipt with positions | immutable | admin = KMS | Polygon `0xECEeeC85…5318` (HANDOFF.md:96), supply 210.6716 [measured] | LIVE | Token-2022 NonTransferable + position account | S |
| 17 | GiveClaim | `give-swap-contracts/src/GiveClaim.sol` (129) | merkle claim with per-leaf unlock | immutable, mutable root | admin/sweepTo = KMS (broadcast args) | **BSC 56** `0xD2E02F11…0E04` (`broadcast/DeployGiveClaim.s.sol/56`; HANDOFF.md:128) | LIVE (demo, TGIVE) | merkle distributor (Jito/Saber) [external] | S |
| 18 | MockGive "TGIVE" | `give-swap-contracts` (mock) | demo token | immutable | KMS | BSC `0x2C1f5E0A…B7De` (HANDOFF.md:127; broadcast 56 without receipt) | demo | retire | — |
| 19 | AgreementRegistry | `give-swap-contracts/src/AgreementRegistry.sol` (40) | signed acceptance registry (EIP-191) | immutable, no admin | — | Polygon `0xa2A4250D…7518` (HANDOFF.md:11; codesize 1,820) | LIVE | minimal Anchor (PDA per wallet) or Memo | S |
| 20 | TermsOfUseRegistry | `give-swap-contracts/src/TermsOfUseRegistry.sol` (44, not versioned) | same, only the names change | immutable | — | Polygon `0x009d5316…9f47` (`broadcast/DeployTermsOfUseRegistry.s.sol/137`) | LIVE | same program as #19 | S |
| 21 | PHLD | **no source** | token (in the Polygon `AssetsMetadata`) | ? | owner = `0x31eb169E…b18E`, EOA with EIP-7702 delegation (`0xef0100…`) [measured] | Polygon `0xA091A656…C864` (`phil-defi-onramper-v2/src/config/chain.ts:81`) | LIVE? | investigate | ? |
| 22 | stablePool | **no source** | pool (15,200 bytes) | ? | owner = `0x31eb169E…` | Polygon `0x95A8399f…0de8` (chain.ts:69) | LIVE? | investigate | ? |
| 23 | swapIntermediate (legacy AMM pair) | **no source** | legacy AMM | ? | owner = `0x31eb169E…` | Polygon `0xFA46C2e6…A6FD` (chain.ts:66) | legacy | retire | — |
| 24 | BalanceProxy | **no source** (only ABI `EVM/balancesProxy.json`) | read multicall | no owner | — | Polygon `0xcDB351B0…E909`, BSC `0xc1398e7d…0D96`, ETH `0x48cdf79f…7a80` (`phil-defi-ambassador/src/services/blockchains/*`) | LIVE (read-only) | retire: `getMultipleAccounts` / `getTokenAccountsByOwner` [external] | S |
| 25 | UnitSale | `src/shares/UnitSale.sol` (597, main) | sale of "units" (Founders) | UUPS | — | only Sepolia/Amoy (broadcast `DeploySepoliaAll`, `UpgradeUnitSale`) | TESTNET | Anchor (if the product launches) | L |
| 26 | UnitSaleV2 | `src/shares/UnitSaleV2.sol` (862, working tree; 767 at HEAD) | same + signed KYC, fee, bonus | UUPS | — | Amoy proxy `0x1fabf4a5…83d1`, Sepolia `0xf947a474…cebf` (`DeployFoundersV2`) | TESTNET | same | L |
| 27 | OwnershipCertificate | `src/nft/OwnershipCertificate.sol` (157, main) | units NFT with lock | UUPS | — | Amoy `0xd8aaa0f2…23ea`, Sepolia `0x09e9a7e4…6035` (`DeployFoundersV2`) | TESTNET | Metaplex Core | M |
| 28 | AmbassadorVault | `src/ambassador/AmbassadorVault.sol` (163, not versioned) | commission vault (credit/claim) | immutable, AccessControl | — | no broadcast. `ambassador-payout-treasury.patch:118` removes `AMBASSADOR_VAULT_ADDRESS=0x000…0` | NOT-DEPLOYED (replaced by treasury payout) | retire | — |
| 29 | GivetFoundingPartner | `src/givet/GivetFoundingPartner.sol` (124, not versioned) | ERC-721 collection of 25 NFTs | immutable, Ownable | — | only Amoy `0xd3ecaa52…1f09` (`broadcast/DeployGivet.s.sol/80002`) | TESTNET | Metaplex Core collection, no program | S |

**Count [derived from the table]:**
- **29 entries.** 23 have a mainnet address: Polygon 137, plus GiveClaim and TGIVE on BSC 56. The other 6 are testnet-only or not deployed.
- Of the 23 on mainnet, **14 are LIVE with Philcoin logic**: 1, 2, 3, 6, 7, 10, 11, 12, 13, 14, 15, 16, 17, 19+20.
- **4 are addresses with no source** in any repo: PHL, PHLD, stablePool, swapIntermediate. BalanceProxy also has no source, but it only reads.
- **Ethereum:** only BalanceProxy appears, which is read-only. The BSC and ETH `AssetsMetadata.json` files have neither PHL nor GIVE [measured].

**Other testnet addresses**, from `broadcast/*/80002|11155111`: UnitSaleV2 and OwnershipCertificate in several generations, MembershipSale/Cert Amoy `0x4e0e1a63…`/`0x8aaa0e42…` and `0xe6d66da6…`/`0x22616469…`, Radio Amoy `0x62d873d5…`, PHLSale Amoy `0xc0c6243e…`, Rewards Amoy `0xd9231c8e…`, give-swap Amoy/tBSC. All are retired without migration [derived: testnet holds no state of value].

---

## (b) Write functions × caller

The caller comes from the modifier read in the source [measured] plus the role that the broadcast or the front end assigns to the address [measured/derived]. "Front end" = user wallet via the dApp. "Backend" = server hot wallet. "KMS" = `0x28f7…61A8`, AWS KMS `alias/philcoin-deployer` (`give-swap-contracts/HANDOFF.md:488`).

### PHL token (no source; selectors extracted from the bytecode with `cast selectors`) [measured]
- `transfer`, `transferFrom`, `approve`, `permit` (EIP-2612; `DOMAIN_SEPARATOR`, `nonces`, `eip712Domain`): user.
- `burn(uint256)`: the holder itself (the selector exists; the access rule is not read from the bytecode). According to `give-swap-contracts/PLAN.md:14-19`, `burnFrom` requires `BURNER_ROLE` [measured in the doc].
- `mint(address,uint256)` with `MINTER_ROLE` and `cap()` = 5e27, equal to `totalSupply` [measured]. In practice **nothing more can be minted** [derived: supply = cap].
- `grantRole`/`revokeRole`/`renounceRole` and `transferOwnership`/`acceptOwnership` (Ownable2Step): admin `0x1eFE3E18…`.
- **Do not exist:** `pause`, `blacklist`, fee/fee-on-transfer, proxy. `paused()` reverts and the EIP-1967 slot is empty [measured].
- KMS, give-swap v1 and v3 have no role on PHL [measured: `hasRole`].

### MembershipSale (proxy `0xB4b7…`) — `src/shares/MembershipSale.sol`
- **User (front end):** `purchaseMembership`:112, `purchaseMembershipOnChainKyc`:125, `upgradeMembership`:140 (payable, Chainlink, escrow), `selfRefund`:241.
- **owner = KMS:**
  - KYC and mint: `approveKYC`:198, `approveAndMint`:208, `rejectKYC`:220, `mintCertificate`:229, `refund`:237, `setKycApproved`:248, `batchSetKycApproved`:254, `incrementKycRejection`:264.
  - Configuration: `setTreasury`, `add/removePaymentToken`, `setFeeRecipient`, `setProcessFeeUsd`, `setRewardToken`, `setTierReward`, `setTierDuration`:280-311.
  - Withdrawals: `emergencyWithdrawETH/Token`:319-326. Plus `upgradeToAndCall` (UUPS).
- **Divergent source:** the mainnet impl has `setTierDuration`, `isActiveMembership` and `membershipExpiresAt` (which only exist in the working tree), but **does not have** `mintCertificate(uint256,uint256)` or `mintCertificate(uint256)`, which are in the working tree and at HEAD [measured: selector search in the bytecode]. **No version in the repo matches exactly what is deployed** [derived].
- **Mainnet configuration** (decoded calldata from `DeployMainnet.s.sol/137`) [measured]:
  - Payment tokens: native USDC `0x3c49…`, USDT `0xc213…` and native POL with feed `0xab594600…1e20`.
  - Rewards per tier: 50, 125 and 250 PHL.
  - Duration per tier: 1, 2 and 3 years.
  - Processing fee: 5e6.
- **Conflict:** the deploy called `setRewardToken(PHL)`, but on-chain today `rewardToken = 0x0` [measured], which matches the RUNBOOK (`script/prod-test/RUNBOOK.md`, "rewards via rewards-server").

### MembershipCertificate (proxy `0x66f0…`)
- `mint`:53 and `burn`:74: MembershipSale only.
- `setMembershipSale`:80, `setTransferLockDuration`:86 and upgrade: owner (KMS).
- Transfer by the holder, blocked until `transferUnlockTime` (`_update`:91-105) [measured].

### PHLSale (`0x4957…`) — `src/sale/PHLSale.sol`
- **User (front end):** `buy(usdtAmount, priceE18, deadline, nonce, signature)`:85.
  - The quote is signed off-chain by the backend (`quoteSigner`), as EIP-712 `QUOTE_TYPEHASH`.
  - The contract does a `transferFrom` of USDT to the treasury and a `transfer` of PHL from inventory.
- **owner (KMS):** `setQuoteSigner`, `setTreasury`, `setMinPriceE18`, `setMaxUsdtPerTx`, `pause`/`unpause`, `withdrawPHL`, `recoverToken` (:120-158).
- Treasury = `0x78A37da1…b1F2` = **Gnosis Safe 1.5.0, 2 of 3** (`getOwners`, `getThreshold` = 2) [measured].

### PHLSizedFeeHook (`0xCfF2…`) — `src/pool/PHLSizedFeeHook.sol`
- **PoolManager v4** (on every swap, via user → UniversalRouter): callbacks `beforeInitialize`, `beforeSwap` and `afterSwap` (:99-114).
  - The seller is identified by the `msgSender()` of a trusted router. An untrusted router that is a contract reverts (:235-239).
- **owner (KMS):** `setTrustedRouter`:80, `setCapExpiry`:90, `setFeeCurve`:118, `setLimits`:122. Operated by hand via `script/pool/ManagePHLV4FeeCurve.sh`.
- **Current state** [measured on-chain]:
  - Fee: buy 1%, sell floor 25%, sell at cap 35%. **Diverges from HANDOFF.md:84-86** (35%/45%).
  - Minimum sell: 1,000 PHL. Cap: 10,000 PHL.
  - `capExpiresAt` = 2026-09-02 21:30:18 UTC, i.e. **the cap has already expired** [derived: past date].
- Trusted routers at deploy: UniversalRouter `0x1095692A…` and `0x8B844f88…` (broadcast args).

### RadioSubscription (live `0x7502…`) — `phil-contracts-radio/src/radio/RadioSubscription.sol`
- **User (front end, approves USDT):** `subscribe`, `changeSubscription(For)`, `cancel(For)`, `resume(For)`, `paySelf(For)` (:139-214).
- **owner (KMS):** `subscribeFreeFor`, `setPrices`, `setPeriods`, `setReceivers`, `setKeeper`, `setFreeByUUID`, `setUserFreeStatus`, `pause`/`unpause` (:147, :274-326).
- **keeper (KMS):** `processPayments(uint256[])`:268, which pulls USDT from the subscriber's wallet via allowance.
- Split: executive and development wallets, both = Safe `0x78A3…`, with 1000 bps [measured: initialize calldata].

### PaymentProcessor v2 (`0xf754…`) — `payment-processor/contracts/libraries/PaymentProcessorLibrary.sol`
- **User (app/front end):** `register`:489, `registerWithPlan`:479, `setPaymentToken`:582, `changeSubscription`:603, `approveWalletLink`/`revokeWalletLink`/`linkWalletToUUID`/`setPrimaryWallet`/`unlinkWallet`:629-679, `cancel`:713, `resume`:723, `paySelf`:733, `usePromoCode`:838.
- **admin = backend `0xc421…`** (`if (msg.sender != s._admin) revert`):
  - Configuration: `updateConfig`:311, `setCircuitBreaker`:343, `addPaymentToken`:367, `setPaymentTokenStatus`:373.
  - Free access: `setFreeByUUID`/`setFreeByWallets`/`setUserFreeStatus`.
  - Migration: `batchImport`/`finalizeImport`:417-460.
  - Offers: `setAnnualPlan`:594, `createDateOffer`/`createPromoCodeOffer`/`setOfferStatus`:759-821.
  - Billing: **`processPayments`/`processPaymentsByIds`**:890-912. The volatile token price (`perUserAmount`) **comes from the admin**, not from an oracle; the lib does not import Chainlink [measured].
- **Proxy owner** (`setImplementation`): `0xc421…`.
- Accepted tokens: USDT, PHL, USDC.e and PAI `0x2856Bf5C…` [measured: `getPaymentTokens`].

### Rewards (`0x3E41…`) — RewardsLibrary and V2
- **manager = backend `0xc421…`:** `requestClaim`, `requestCustomClaim`, `cancelClaim`, `claimSingleInstant`, `createTicketAndClaim` (V2.1, zero-persistence, selector `0x866f4ea5` registered by broadcast 137), `updateConfig`.
- **User:** `claim(requestId)`, `claimAll()` (V1).
- Funds **do not stay in the contract**: it does `transferFrom(manager → user/charity/feeReceiver)` (`RewardsLibrary.sol:193-220`; `V2.sol:161-168`). The manager holds 495,159 PHL and the contract only 4 PHL [measured].

### AirdropCampaign (`0xea58…`)
- **Anyone:**
  - `proposeCampaign`:65, which deposits `total` PHL into the contract.
  - `claim`:171 (whitelist).
  - `addToWhitelist`:191, **with no caller check** in :191-215 [measured]. Anyone can enroll any address within the campaign window.
  - The loop over `_whitelistAddresses` (:205-210) is O(n) [measured].
- **lib admin:** `approveCampaign`:93, `updateAdmin`:55.
- **admin or campaign owner:** `updateCampaignAmounts`/`EndDate`, `pause`/`unpause`, `deleteCampaign` (:104-149).

### Landing (lending)
- **User:** `deposit`, `withdraw(Shares)`, `addCollateral`, `removeCollateral`, `borrow`, `repay`, `liquidate`, `accrue` (:237-421).
- **admin `0xB8BB…`:** `setAdmin`, `pause`/`unpause`, `setOracleDirect`/`Ratio`, `setConfig`, `setCaps` (:165-218).
- Uses Chainlink.
- **Front end with swapped labels:** `lendingWxrpUsdc` = `0x5d20…`, but that market uses feed `0xF9680D99…`, which is the same as the "weth" JSON. `lendingWethUsdc` = `0x333c…`, which is the market from the "wxrp" JSON [measured in `chain.ts:72-73` against `getOracleFeeds`].

### give-swap (Polygon v3)
- **PHLGiveSwapLocked**
  - User: `swap(amount)` and `swap(amount, destChainId)`:123-129. The PHL goes to `0xdEaD` (`disposalMode=2`, HANDOFF.md:105) and a receipt is minted.
  - DEFAULT_ADMIN (KMS): `setDestChainSupport`, `setDefaultDestChain`, `setDailySwapLimit`, `setSwapCooldown`, `unpause`, `recoverStuckTokens`.
  - OPERATOR: `pause`.
- **LockedGiveReceipt:** `mint` only with `MINTER_ROLE` (the swap). User: `burn(index)` after `unlockAt`.
- **GiveClaim (BSC):** `claim(...)` by anyone, always paying `account`. Admin (KMS): `setMerkleRoot`, `sweep` (with immutable `sweepTo`).
- **Agreement/TermsOfUseRegistry:** `record(hash, sig)`, once per wallet, called by the user.

### Not deployed or testnet (summary)
- **UnitSale/V2:** user buys (`purchaseUnits*`, `selfRefund`). owner approves KYC, mint, refund and config. KYC is signed by the backend (ECDSA `KYC_APPROVAL_TYPEHASH`, :535).
- **AmbassadorVault:** OPERATOR does `creditBatch`, `debit`, `openClaims`, `claimFor`, `pause`. The ambassador calls `claim`. The admin does `unpause`, `withdrawSurplus`, `recoverToken`.
- **Givet:** owner does `mint`, `mintAll`, `setImages`, `setBaseURI`.

---

## (c) On-chain state to migrate

Counts [measured on-chain 2026-11-23]. Migration need [derived from storage].

| Contract | What is on-chain | Migrate? |
|---|---|---|
| **PHL** | supply 5,000,000,000 (= cap). Balances of all holders (not enumerated here) | **Yes.** Snapshot and re-issuance or a bridge, taking care of balances stuck in contracts (rows below) |
| PHL held in in-house contracts/wallets | AirdropCampaign 1,486,051 · PHLSale 956,947 · rewards manager `0xc421` 495,159 · KMS 12,934 · `0xdEaD` 540.67 | Yes. Decide the destination of each before the snapshot; what is in `0xdEaD` stays out |
| Uniswap v4 PHL/USDT liquidity | KMS NFT positions 132296–132299, ~600k PHL and ~999 USDT on 2026-08-18 (HANDOFF.md:104-117) | Yes. Unwind the positions and seed the new pool on Solana |
| MembershipSale | `nextMembershipId=5`. USDT/USDC/POL escrow = 0. Mappings `memberships`, `activeMembership`, `referrerOf`, `isKycApproved`/`kycApprovedAt`/`kycRejectionCount`, `rewardReceived`, expiry per tier | Yes, low volume: ~4 memberships [derived: ids 1..4]. Export with expiry, referrers and KYC |
| MembershipCertificate | tokens 2, 3 and 4 with an owner. Ids 0 and 1 revert on `ownerOf` [measured]. Each token has `tier`, `purchaseTimestamp` and `transferUnlockTime` | Yes: re-mint 3 NFTs with the same lock |
| PaymentProcessor v2 | 106 users, each with external UUID, linked wallets, plan, last payment, flags and offer/promo state. PHL balance = 0 | **Yes.** Export (`getUserById`) and **every user needs to re-authorize** (new SPL delegate) [derived: EVM allowance is not portable] |
| PaymentProcessor v1 / dev | 27 and 33 users | Only if they are not already in v2 [assumption: v1 → v2 via `batchImport`, CONTRACT_LOGIC.md:249] |
| Radio live | `userCount=1` | Yes, trivial |
| Rewards | V1 stored pending `ClaimRequest`s (count not measured). V2.1 persists nothing | Settle or cancel V1's pending requests before the cutover |
| AirdropCampaign | 1,168 campaigns, 1.486 M PHL in escrow, whitelists and `hasClaimed` flags | Yes, or wind down: return the escrow to each campaign's owner and recreate only the active ones |
| Landing | 3 prod markets with 0/0/0. The test one has 320 supplied and 190 borrowed in test tokens | No: retire |
| PHLSizedFeeHook | configuration only (curve, limits, routers, `_soldToday`) | No: reconfigure at the destination |
| give-swap v3 | 5 positions (`swapNonce=5`), lGIVE 210.6716, 210.6716 PHL disposed of. GiveClaim BSC with 500 TGIVE and root | Depends on the decision in §e. It is a demo, so probably not |
| Agreement/TermsOfUse | one signature per wallet (count not measured) | Optional: the EIP-191 signatures remain verifiable off-chain as historical proof [derived] |
| PHLSale | inventory of 956,947 PHL and `usedNonce` | Only the inventory (via `withdrawPHL`); not the nonces |

---

## (d) Repo map (source of truth × copy)

| Repo | What it is | Verdict |
|---|---|---|
| `phil-contracts` (HEAD `feat/radio-subscription`, **dirty working tree**) | Foundry. Source of MembershipSale/Cert, PHLSale, v4 hooks, AmbassadorVault, Givet, UnitSale/V2 and OwnershipCertificate. Has all the Membership, PHLSale and pool broadcasts | **Source of truth** for membership, sale and pool. Caveat: the hook, MembershipCertificate and MembershipSaleTest **are not committed**, and the mainnet MembershipSale impl **does not match any revision in the repo** [measured] |
| `phil-contracts-radio` | **git worktree of the same repo** (`git worktree list`), branch `feat/radio-subscription-contract` | **Source of truth for RadioSubscription**: 512 lines with `subscribeFreeFor`/`*For`, which match the selectors of the live impl `0x381f…` [measured]. The copy in `phil-contracts/src/radio` (464 lines) is the old version, which corresponds to the orphan proxy `0xa110…` |
| `phil-contracts/.worktrees/phl-market-ops` | worktree of the `feat/phl-market-ops` branch (monitor/executor) | No new contracts |
| `payment-processor` (ape/Python, HEAD `77e2757` "update annual plan") | PaymentProcessor v2 | **Source of truth for PP v2** [derived: `getAnnualPlan` and `getLastAltAmount` respond at `0xf754…` and do not exist in the rewards-contracts version] |
| `rewards-contracts/payment-processor` | old copy of PP (1,077 lines) | **Predecessor/duplicate**. Probable source of v1 `0xB1d5…` [assumption] |
| `rewards-contracts/rewards` | Rewards V1/V2.1 (ape plus Foundry, with broadcast 137) | **Source of truth for Rewards** |
| `rewards-contracts/airdrop-campaigns` | AirdropCampaign | **Source of truth** (only location) |
| `rewards-contracts/wbtc-lending` | Landing (lending) | Source of truth (only location); unused product |
| `give-swap-contracts` | PHL→GIVE (v3), GiveClaim, registries | **Source of truth** for give-swap. `README.md` and `PLAN.md` are **obsolete**: they cite `PHLBurnSwap.sol`, which no longer exists, and HANDOFF.md:3-4 says to ignore them. `TermsOfUseRegistry.sol` is untracked but deployed |
| `givet-nft` | no git. `images/` (25), `pin_images_response.json`, empty `metadata/` | **Assets** of the Givet collection, not a contract |
| PHL, PHLD, stablePool, swapIntermediate, BalanceProxy | — | **No repo has the source** [measured: scan of `*.sol` in `~/Projects/Phil`]. For PHL, the reference is PolygonScan, if it is verified there [assumption] |

---

## (e) External dependencies and Solana equivalent

### Dependencies per contract [measured: imports]

| Dependency | Where |
|---|---|
| OpenZeppelin 5.x (ERC20/721, AccessControl, Ownable2Step, Pausable, ReentrancyGuard(Transient), UUPS, SafeERC20, ECDSA, EIP712, MerkleProof) | all Foundry contracts and the ape libs |
| Chainlink `AggregatorV3Interface` | MembershipSale (USDC/USDT/POL, `MAX_PRICE_AGE` of 24 h), UnitSale/V2, Landing |
| Uniswap v4 (PoolManager `0x67366782…`, UniversalRouter, Permit2 `0x000000000022D473…`, PositionManager `0x1Ec2eBf4…`) plus `@openzeppelin/uniswap-hooks` | PHLSizedFeeHook, PHLMinSwapHook, seed scripts |
| Uniswap v3 NFPM `0xC36442b4…` | `SeedPHLUSDTPool` (previous v3 pool) |
| EIP-712 | PHLSale (quote), UnitSaleV2 (KYC) |
| EIP-2612 | PHL token (`permit`) |
| EIP-191 | Agreement/TermsOfUseRegistry |
| AWS KMS (secp256k1) as signer | all deploys and admin operations |
| Gnosis Safe 1.5.0, 2 of 3 | treasury `0x78A3…` |

### What has no direct equivalent on Solana [external, unless noted]

1. **Unlimited allowance and subscription pull.** Affects PaymentProcessor, Radio and Rewards.
   - SPL has **one delegate per token account**, with a fixed amount. PP and Radio both charge USDT from the same wallet: two programs cannot be delegates of the same ATA at the same time.
   - Proposal: **merge PP and Radio into a single subscription program**, with a PDA as delegate, or use prepaid deposit accounts.
   - Rewards pulls from the manager via `transferFrom`. On Solana the manager itself signs the transfer.
2. **Uniswap v4 hooks.** Affects PHLSizedFeeHook.
   - No major AMM (Raydium, Orca, Meteora) accepts arbitrary per-swap logic.
   - Options:
     - (a) Token-2022 **Transfer Hook** on PHL that recognizes the pool vault as the destination and applies the cap or minimum. A size-based variable fee cannot come from the hook; it needs Transfer Fee, which is fixed in bps.
     - (b) Meteora with a volatility-based dynamic fee (not per wallet).
     - (c) Custom AMM.
   - Upside: on Solana the seller is the signer, so the router `msgSender()` problem disappears.
3. **UUPS and storage gaps.** Anchor programs are upgradeable by the upgrade authority (upgradeable loader). Layout changes require versioned accounts or `realloc`. Admin via Squads instead of Safe.
4. **EIP-712 / EIP-191 / ECDSA.** Use ed25519 with Ed25519 program introspection (Instructions sysvar). In the registries the signature becomes redundant, because the tx signer is already the wallet.
5. **EIP-2612 `permit`.** Unnecessary: there is no approve separate from the transaction.
6. **Chainlink.** Pyth, Switchboard or Chainlink Data Feeds on Solana. Revalidate the staleness rule.
7. **Native payment (POL `msg.value`).** Becomes SOL in lamports.
8. **Reentrancy.** The runtime limits reentrancy via CPI, but checks-effects logic is still needed.
9. **Strings as keys.** The PP and Radio `externalUserId` (UUID) become a 32-byte hash in the PDA seed (32-byte limit per seed).
10. **O(n) loops on-chain.** The Airdrop whitelist and the `processPayments` batches run into the compute unit limit. Paginate or use merkle.
11. **Soulbound.** LockedGiveReceipt and certificates with a time lock:
    - Token-2022 **NonTransferable** is permanent.
    - A lock until a date requires Metaplex Core with the Freeze plugin (a program or authority does the thaw) or an escrow program.
12. **AWS KMS as signer.** Today it is secp256k1. For Solana ed25519 keys, confirm whether the account's KMS supports Ed25519 [assumption]. Otherwise, admin via Squads with hardware wallets.

### Suggested equivalent per live item [external]

- **PHL:**
  - SPL mint (or Token-2022 without extensions, for maximum compatibility with CEXs and wallets), 18 → **9 decimals** (u64 cannot hold 5e27 base units with 18 decimal places) [derived: 5e9 × 10¹⁸ > 2⁶⁴ ≈ 1.8e19].
  - Mint 5B and revoke the mint authority.
  - Migration: snapshot plus merkle distributor, or Wormhole NTT (burn/lock on Polygon and mint on Solana).
  - Holder burn is native to SPL. There is no `BURNER_ROLE`, and none is needed.
- **MembershipSale and Certificate:** Anchor program (escrow in a PDA, KYC as a flag in a PDA, L1/L2 referral at 15% and 5% — `MembershipSale.sol:32-33` — and expiry per tier) plus Metaplex Core for the certificate.
- **PHLSale:** Anchor program of about 150 lines, with ed25519 verification of the quote, PDA per nonce and an inventory vault.
- **PHL/USDT pool:** Raydium CPMM/CLMM, Orca Whirlpool or Meteora DLMM, routed by Jupiter. Sell protection becomes a Transfer Hook or is dropped.
- **PaymentProcessor and Radio:** one Anchor subscription program with a delegate PDA and a keeper (the backend cron), plus re-onboarding of the 106 + 1 users.
- **Rewards:** no program. The backend signs split transfers in one transaction. Or minimal Anchor, if on-chain auditability of the split is a requirement.
- **AirdropCampaign:** Anchor with a PDA per campaign and a claim PDA per (campaign, user), or a merkle distributor per campaign.
- **give-swap:** the PHL→GIVE migration is Polygon → BSC/ETH. If Philcoin moves to Solana, PHL→GIVE either happens **before**, still on Polygon, or becomes part of the PHL → Solana migration. GiveClaim and merkle become a merkle distributor; the receipt becomes Token-2022 NonTransferable.
- **Registries:** an Anchor program with a `[b"terms", wallet]` PDA holding hash and timestamp, or the Memo program.
- **Landing, mocks, orphans, V4Quoter and BalanceProxy:** retire.
- **PHLD, stablePool and swapIntermediate:** find the source and usage before deciding. The owner is an EOA with EIP-7702 delegation [measured].

### The 5 hardest to port [derived: size × external coupling × state]

1. **PHL token and liquidity:** holders, CEXs, 18 → 9 decimals, no source, ~3 M PHL stuck in in-house contracts.
2. **PaymentProcessor v2:** 1,219 lines, multi-token, offers and promo, multi-wallet, 106 users, and the allowance model is not portable.
3. **PHLSizedFeeHook:** the logic depends on v4 hooks, with no analogue in Solana AMMs.
4. **MembershipSale and Certificate:** Chainlink, KYC, escrow, referral, NFT with lock, and deployed source with no matching revision in git.
5. **RadioSubscription:** same pull/keeper model as PP, and it has to share the USDT delegate with PP.

Next comes AirdropCampaign (1,168 campaigns and 1.49 M PHL in escrow, with an O(n) loop).

---

### Alerts found during the inventory

- [measured] The hook's current fee (1/25/35%) differs from HANDOFF (1/35/45%), and the 10,000 PHL/day cap **expired** on 2026-09-02.
- [measured] There are **two** Radio proxies on mainnet. The front end uses `0x7502…`, which is not in any broadcast. The broadcast points to `0xa110…`, which only appears in `philsocial-api` tests.
- [measured] Hook, MembershipCertificate, TermsOfUseRegistry, AmbassadorVault and Givet are **outside git**. The mainnet MembershipSale impl does not match any revision.
- [measured] The Rewards and PP v2 proxies have as **owner the same backend hot wallet** (`0xc421…`, EOA), which also holds 495k PHL.
- [measured] AirdropCampaign's `addToWhitelist` does not restrict the caller.
- [measured] The front end swaps the labels of the WETH and XRP lending markets (`chain.ts:72-73`).
