# Blockchain integration inventory — phil-defi (EVM → Solana)

**Source:** read-only export in `scratchpad/defi` (commit `12acdc6` of `origin/develop` as stated by the requester; the export has no `.git`, so the hash was not verified in this session [assumption]). NestJS backend read via `git show origin/develop:<path>` in `~/Projects/Phil/backend` (remote HEAD `04c7fd0`; the local working tree is 15 commits behind [measured: `git status -sb`]). Nothing was edited.

**Provenance tags:** [measured] = I read the file:line or ran the grep in this session · [derived] = my conclusion about something measured, with the reasoning stated in the sentence · [assumption] = not verified.

**Paths:** relative to the export root (`src/...`), unless marked `backend:`.

**Effort definition** [derived, my criterion]: **S** = config/validation/label/HTTP client change, no new on-chain program · **M** = rewrite the chain client with a Solana SDK that already exists (web3.js/spl-token are already in `package.json`), no new program · **L** = requires a new on-chain program (Anchor/native) and/or migration of state/balances/liquidity.

**Flags that decide "Active"** [measured `src/config/chain.ts:434-451`]: a feature turns on by itself when all its addresses resolve. With the presets: **mainnet** → swap1inch, fiatValues, phlPool, phlPrice, lending, stablePool, campaigns, rewards = all `true`; **amoy** → swap1inch=false, fiatValues=false, phlPrice=false (swapIntermediate `null`, chain.ts:102), stablePool=false (chain.ts:105), phlPool/lending/campaigns/rewards=true [derived: presets from chain.ts:51-130 applied to the rules in 434-451]. Real production values are not in the repo; CI injects `VITE_*` from secrets [measured: `.github/workflows/*.yml` reference `VITE_CHAIN_NETWORK`, `VITE_FEATURE_*`, addresses].

---

## 0. Chain path architecture (what every feature goes through)

| Layer | File:line | Note |
|---|---|---|
| Network/contract/token/flag config | `src/config/chain.ts:1-514` | Internal EVM network always called `'polygon'` (`CHAIN_NAME`, chain.ts:177); which Polygon comes from `VITE_CHAIN_NETWORK` mainnet/amoy (160-169) [measured] |
| Metadata for all chains | `src/services/blockchains/metadata.json` | 16 entries: asp, aspire, bitcoin, bitcointestnet, bsc, bsctestnet, counterparty(+testnet), endless(+testnet), ethereum, polygon, sepolia, solana, solana-devnet, solana-testnet [measured: `jq keys`] |
| Chains listed in the selector | `chain.ts:182-195` (`isChainListed`) + `useWallet.ts:57` | mainnet: polygon, ethereum, bsc, solana, endless; testnet: polygon(amoy), sepolia, bsctestnet, solana-devnet, solana-testnet, endless-testnet [derived: rule `TESTNET_CHAIN_NAMES.has(name) === IS_TESTNET` over the metadata keys, minus `NOTallowed` in WalletStore.ts:55 and `delete aspire/asp` in 276-277] |
| Wallet composable | `src/composables/useWallet.ts:361-374` (`sendTransaction`) | every send goes through here → `walletStore.sendRawTransaction` + `useTransactions` + `updateAllAssets` [measured] |
| Central store | `src/stores/WalletStore.ts` (2068 lines) | build (1217-1277), sign+send (1279-1520), eth_call (1522-1548, 1749-1780), allowance/approve (1690-1737), fee (1166-1215), price (1550-1688), wait (1858-1871) [measured] |
| HD facade | `src/services/hdwallet.ts:6-343` | extends the dispatcher; many wrappers with no caller (see §e) [measured] |
| Chain×provider dispatcher | `src/services/connectors/metamask/index.ts:27-74` | `mappedBlockchain` (polygon/ethereum/bsc/bsctestnet/sepolia/solana*/endless*) + `mappedProvider` (Metamask/WalletConnect/NativeProvider) and spreads `{...chain, ...provider}` (67-74) [measured] |
| EVM impl | `src/services/blockchains/ethereum/ethereum.ts` (917) + `polygon/polygon.ts` (136) + `bsc.ts`, `bsctestnet.ts`, `sepolia.ts` | legacy type 0 tx (ethereum.ts:665-675), `unsignedSerialized` (638-658), `eth_sendRawTransaction` (753-759), Polygon gas band 800–5000 gwei (polygon.ts:8-12) [measured] |
| Solana impl | `src/services/blockchains/solana/solana.ts` (770) | see §1 "Send" row and §e [measured] |
| Endless impl | `src/services/blockchains/endless/endless.ts` (717) | ed25519 base58, SDK `@endlesslab/endless-ts-sdk` [measured: endless.ts:28-44, package.json] |
| Local persistence | SQLite via TypeORM + `@capacitor-community/sqlite`/jeep-sqlite (`src/database/source/dataSource.ts:14-16,35-39`) | see §d "Schema" [measured] |

**Argument-order trap** [measured + derived]: the composables call `walletStore.callEncodedViewFunction(from, encoded, contract, chain)` (e.g. usePhlPoolSwap.ts:92-97); the store declares `(encoded, from, ...)` (WalletStore.ts:1749-1754); `hdwallet.callEncodedViewFunction` declares `(from, encoded, ...)` and forwards `(encoded, from, ...)` (hdwallet.ts:186-194); the impl declares `(encoded, from, ...)` (ethereum.ts:785-790). The two swaps cancel each other out [derived: following the positional order through the 3 layers]. Anyone who "fixes" just one layer breaks 31 calls (§d).

---

## (a) Table by user feature

| # | Feature | Chain screen → store/composable → chain client → contract/API | Network(s) | Contract.function / API | Backend | Active? | Solana equivalent | Eff. |
|---|---|---|---|---|---|---|---|---|
| 1 | **Create wallet (new seed)** | `/seed-length`, `/create-seed/:seedLength` (router/index.ts:56-72) → `CreateSeedWalletView.vue:24-25` → `HdWallet.createMnemonic` (hdwallet.ts:7-11, 16/32-byte entropy) + `addressFromSeed` (hdwallet.ts:18-22, secp256k1 → 0x) → `CreateOrImportWalletView.vue:95` → `WalletStore.createNativeWallet` (WalletStore.ts:617-689) → `HdWallet.encryptHdWallet` = `HDNodeWallet.encrypt` (ethers JSON keystore, hdwallet.ts:13-15) → writes 1 `Wallet` + 1 `EncryptedWallet` **per chain** (WalletStore.ts:638-675) [measured] | all | — | no | yes (public routes after login) [measured router] | derive ed25519 `m/44'/501'/0'/0'` (already exists in solana.ts:507-510) and store the base58 pubkey; curve-agnostic keystore | M |
| 1b | **Solana = 0x bug** | `WalletStore.ts:644-653`: only `endless`/`endless-testnet` get a base58 address (644-648); **everything else, including `solana`, `solana-devnet`, `solana-testnet`, gets the 0x `wallet.address`** (649-653). The comment in WalletStore.ts:1973-1979 claims "Solana: Base58" — the code contradicts it [measured]. Consequence: when switching to Solana the `connectedAddress` becomes the 0x one (WalletStore.ts:1983-1991) [measured]; `new PublicKey('0x…')` throws → sending fails and the receive modal shows 0x as the Solana address (ReceiveAddressModal.vue:95-104) [derived: 0x contains '0', outside the base58 alphabet] | solana* | — | — | active code, wrong output | fix derivation | S |
| 2 | **Import wallet** | `/import-wallet` (router:82-88) → `CreateOrImportWalletView.vue:56,95` → same path as #1 [measured] | all | — | no | yes | same as #1 | M |
| 3 | **Connect external wallet** | `WalletConnector.vue:95` (used in `HeaderDashboard.vue`, `HomeView.vue`) → `WalletStore.createInjectedWallet` (716-819) → MetaMask: `metamask.ts:102-140` (`eth_requestAccounts`), network switch 45-70 (`wallet_switchEthereumChain`/`wallet_addEthereumChain`); WalletConnect: `walletconnect.ts:40-53` (`EthereumProvider`, `chains:[CHAIN_ID]`, optional `[1,56]` or `[11155111,97]`, custom methods `wallet_getAccounts`/`wallet_signAndSubmitTransaction` for Solana/Endless 199-241) [measured]. The non-EVM WC peer is the mobile app (comment WalletStore.ts:1221-1223 "the mobile app") [measured comment] | EVM; Solana/Endless only via WC | eth_requestAccounts, eth_sendTransaction | no | yes | Wallet Adapter (Phantom/Solflare) / WC `solana:` namespace; **the mobile peer is out of scope** [derived from context] | M |
| 4 | **PhilSocial wallet handoff** | `main.ts:36` → `walletBridge.ts:104-144` (postMessage from the opener, origin = BFF) → `ConnectPhilsocialWalletBanner.vue` (App.vue) → `usePhilsocialWalletConnect.ts:96-118`: decrypts AES-GCM/PBKDF2-600k with the PIN (walletBridge.ts:157-186), checks `HdWallet.addressFromSeed` (0x) against `exported.address`, calls `createNativeWallet` [measured] | EVM (+Endless in the payload) | — | phil-web BFF (origin) | only `AUTH_MODE==='bff'` and web (walletBridge.ts:50-51) [measured] | payload today has `address` and `endlessAddress` (walletBridge.ts:31-35), no Solana address; integrity check needs ed25519 | S |
| 5 | **PIN / unlock / auto-lock** | `PinModal.vue:103` (`PIN_LENGTH = 4`) → `WalletStore.unlockWallet` (1140), `migrateToPin` (1090), `lockWallet` (1082); `useWalletAutoLock.ts:24`; every signature decrypts the keystore with `Wallet.fromEncryptedJson` (WalletStore.ts:1352, 1413, 1469, 1828) [measured] | all | — | no | yes | replace keystore format (today ethers/secp256k1 JSON) with an encrypted mnemonic blob; migrate existing SQLite | M |
| 6 | **Balances / asset list** | `MyWalletView` → `useWallet.ts:48-79` → `WalletStore.updateAllAssets` (1929-1935) + auto-refresh every 5 s with a 10 s floor per chain (163-176) → EVM: `BalanceProxy.balancesOf` (parsers/BalanceProxy.ts; ethereum.ts:241-248) with single `balanceOf` fallback (ethereum.ts:44-49, 282-290); Solana: solana.ts:61-105; Endless: endless.ts:151-212 [measured]. Polygon tokens come from `CONFIGURED_TOKENS` (EVM/polygon/assets.ts) [measured] | all | BalanceProxy.balancesOf, ERC20.balanceOf | no | yes | `getTokenAccountsByOwner`/`getMultipleAccounts` (wrapper already exists, unused: solana.ts:307) | S |
| 7 | **Send** | `ButtonGroup.vue:131` `SendTokensFlow` (+ `TokensListTab.vue`, `AddressDetailView.vue:166`; legacy route `/dashboard/transfer/...` deep-link only, ButtonGroup.vue:67) → `sendTokensStore.ts` (validates destination 265 via `walletStore.isValidAddress`; `parseUnits` 275; fee 234/309; send 411) → `useWallet.buildTransferData` (256-304) / `sendTransfer` (348-359) → `WalletStore.buildTransaction` (1217-1277) → `WalletStore.sendRawTransaction` (1279-1520) → EVM: `transferErc20Encode` + `buildTransaction` (ethereum.ts:609-658) + local signing with nonce tracker (WalletStore.ts:1445-1502) + `eth_sendRawTransaction` [measured]. **Solana:** `buildTransaction`/`getTransferEncodedByType` (solana.ts:166-225) serialize without `recentBlockhash`; only the Phantom path (WalletStore.ts:1329-1330) fills the blockhash [measured]; SPL does not create the destination ATA (solana.ts:207-215) [measured] | polygon, ethereum, bsc, solana, endless (+testnets) | ERC20.transfer / native transfer | no | yes (EVM); Solana broken [derived: #1b + no blockhash] | `SystemProgram.transfer`, `transferChecked` + `createAssociatedTokenAccountIdempotent`, blockhash + priority fee | M |
| 8 | **Receive** | `ButtonGroup.vue:150` → `ReceiveAddressModal.vue:95-104` (addresses from the chain's `Wallet` rows) + labels "POL, ERC-20", "SOL, SPL", "EDS, FA" (38-44) [measured] | all | — | no | yes | depends on #1b | S |
| 9 | **Aggregator swap (1inch)** | `ButtonGroup.vue:132` `SwapTokensFlow` → `swapTokensStore.ts` (venue 164; approve 575-593; build/send 615-632) → `services/oneInch.ts` (`/api/swap/{chainId}/quote|swap|approve/spender|tokens`, 95-186; `CHAIN_ID_MAP` polygon/ethereum/bsc 60-66; 1% fee + referrer 0x095c… 46-56, chain.ts:512-514) → nginx `location ~ ^/api/swap/` → `api.1inch.dev/swap/v6.0` with `ONE_INCH_API_KEY` (nginx.conf.template:106-122; dev: vite.config.ts:154-160) [measured] | polygon, ethereum, bsc | 1inch Router (spender via API) + ERC20.approve | no | mainnet only (`FEATURES.swap1inch`, chain.ts:435) | Jupiter Swap API | M |
| 10 | **PHL↔USDT swap (Uniswap v4 pool)** | `swapTokensStore.ts:157-164` (`getPhlPoolDirection`, utils/phlPoolRoute.ts) and `Swap` route (`SwapView.vue`, reached via MyAssetsSlider.vue:349) → `usePhlPoolSwap.ts`: V4Quoter quote (104-111), hook sell rules (123-165), ERC20.approve→Permit2 (351-365), `Permit2.approve` (381-387), `UniversalRouter.execute` (410-426) → `parsers/PhlPool.ts:72-188` (inline ABIs 15-35; commands/actions as bytes 3-6, 74-78, 120-121) → config `EVM/polygon/phlPool.ts` (dynamic fee `8388608`, tickSpacing 60, slippage 300 bps, max 100 USDT per buy, deadline 600 s) [measured] | polygon/amoy | UniversalRouter.execute, V4Quoter.quoteExactInputSingle, Permit2.approve/allowance, Hook.minimumPhlPerSell/dailyCapPhl/capExpiresAt/capActive/soldToday/quoteSellFeePips | no | mainnet and amoy (`FEATURES.phlPool`) [derived §flags] | CLMM pool (Raydium/Orca/Meteora) PHL/USDT; sell limits and 50-70% fee (phlPool.ts:59-61) require a custom program or Token-2022 transfer hook | L |
| 11 | **PHL price / fiat values** | `WalletStore.getPricePHL` (1550-1582) → `polygon.getPricePHL` (polygon.ts:30-50) → `Swap.getPriceFromPair` on `swapIntermediate` 0xFA46… [measured]; natives via CoinGecko (WalletStore.ts:1585-1688); EDS via SliSwap (1593-1640); valuation via backend `GET /api/v2/wallets/tokens/prices?ids=<CMC>` (cryptoPricesStore.ts:59-61; IDs in utils/cryptoPrices.ts:27-38, PHL=18984) [measured] | polygon | SwapIntermediate.getPriceFromPair | apiv2 (CMC proxy) | phlPrice mainnet only; fiat mainnet only [derived §flags] | Jupiter Price API / pool read | S |
| 12 | **Wallet history** | `MyAssetsSlider` → `AllTransactionsHistory` → `useWalletHistoryTransactions.ts:81-91` → `hd.getAllHistoryTx` (hdwallet.ts:34-45) → EVM `getAllAddressTransactions` (ethereum.ts:484-514) → `GET /api/explorer?module=account&action=txlist|tokentx&chainid=…` (113-165) → nginx → `api.etherscan.io/v2/api` with `ETHERSCAN_API_KEY` (nginx.conf.template:136-149); direct fallback with `VITE_ETHERSCAN_API_KEY` in the bundle (ethereum.ts:142) [measured]. Solana: `getSignaturesForAddress` limit 20 (solana.ts:550-598). Home card hardcoded to `'polygon'` (TransactionsCard.vue:74-75). Pending ones in `localStorage.unconfirmedTransactions` (TransactionsStore.ts:31-45) [measured] | all | Etherscan v2 API | no | yes | `getSignaturesForAddress` + `getParsedTransactions` or an indexer (Helius) | M |
| 13 | **Swap / Staking / Lending histories** | `MyAssetsSlider` → `SwapHistoryModal.vue:203-248` (Swap.json events on swapIntermediate), `StakingHistoryModal.vue:169-302` (StablePoolAbi), `LendingTransactionHistory.vue:180-392` (WBTCLanding.json): `new JsonRpcProvider(RPC_URL)` + `getLogs` over a block window, no failover [measured] | polygon | contract events | no | yes (depend on flags) | program logs via `getSignaturesForAddress(programId)` or an indexer | M |
| 14 | **Tx/address detail + global search** | `TransactionDetailView.vue:229-245` (hardcoded EVM list), `AddressDetailView.vue:182`, `useGlobalSearch.ts:185,214,540,771` → `useChainData.ts:73-208` (`getTransaction`, `getTransactionReceipt`, `getBlock`, `getTransactionCount`, `getCode`) [measured] | EVM | JSON-RPC | no | yes | `getTransaction`/`getAccountInfo`; Solscan links | M |
| 15 | **PRO: payment gate** | **every route with `requiresPayment`** (router/index.ts:545-547, guard 746-752) → `useIsPayment.isPayment` (stores/useIsPayment.ts) → `usePayments.getUserByUUID` (618-643) + `isPaymentDueFor` (566-570) → PaymentProcessor via eth_call; 60 s cache [measured] | polygon | PaymentProcessor.getUserIdByUUID/getUserById/isPaymentDueFor/getConfig | no | yes — critical navigation path [derived] | read the subscription program's PDA account | L |
| 16 | **PRO: checkout/subscription** | `/payment` (router:685-689) `PaymentView.vue` (approve MaxUint256 456-468; registerWithPlan, paySelf, paySelfNow, resumeFor, getUserByWallet) + `ManageMySubscriptions.vue` (changeSubscription(For), cancelFor, resume(For)) + `ReapprovalBanner.vue` (DashboardHomeView) → `usePayments.ts` (sendTx 241-275 with `waitForTransaction(…,'polygon',1)` at 266) → `parsers/Payments.ts` + `PaymentsProcessorAbi.json` (2485 lines) [measured]. Recurring billing by a "keeper" that pulls via allowance (comments useIsPayment.ts:27, usePayments.ts:23,428,463) [measured comment] | polygon | register, registerWithPlan, paySelf, changeSubscription(For), cancel(For), resume(For), getLastAltAmount, allowance/approve | no (not in defi) | yes | Anchor subscription program + SPL delegation (`approve` delegate) + keeper crank | L |
| 17 | **Linked wallets (Account Settings › Wallets)** | `/dashboard/account-settings/wallets` → `MyWallet.vue` + `utils/pendingWalletLinks.ts` → `usePayments` linkWalletToUUID, approveWalletLink(For), revokeWalletLink(For), setPrimaryWallet(For), getUserWallets, canCompleteWalletLink [measured grep of consumers] | polygon | PaymentProcessor.* | no | yes | part of the #16 program | L |
| 18 | **PhilRadio: subscription** | `Sidebar.vue`, `PhilRadioSubscriptionModal.vue`, `radio` route guard (router:413-424) → `useRadioSubscription.ts`: `GET /api/v2/subscription/radio/checkout` (79-104, checks contract and USDT against config), `GET …/radio/status` (106-115), allowance/approve MaxUint256 (117-173), `subscribe(string,uint8,uint8)` inline ABI (36-44, 175-219); `'polygon'` literal at 123, 132, 152, 160, 183, 199, 210, 215 [measured] | polygon/amoy (RadioSubscription 0x7502… / 0x62D8…) | RadioSubscription.subscribe + USDT.approve | apiv2 `/api/v2/subscription/radio/*` | web only (`philRadioAvailable = !Capacitor.isNativePlatform()`, utils/radioPlatform.ts:8) | subscription program (may be the same as #16) | L |
| 19 | **PhilRadio: payout wallet** | `WalletChangeModal.vue:22` ("Nothing is sent to a wallet") + `utils/radioEarnings.ts:30-37` validates **TRC-20 (Tron)** [measured] | Tron (mock) | — | — | UI active, no on-chain effect [measured modal text] | decide payout network | S |
| 20 | **Airdrop: create/manage** | `/dashboard/my-airdrops/create` → `MyAirdropForm.vue:463-484` (approve PHL to Campaigns), 571-654 (`proposeCampaign`; discovers the id by comparing `getCampaignsByUser` before/after, 580-654) → `useCampaign.ts` (encode/fee/send, `'polygon'` on 23 lines) → `parsers/Campaigns.ts` + `polygon/CampaignsAbi.json` → backend `POST /api/v2/airdrops {id=onChainId, totalAmount, amountPerUser,…}` (v2-sdk.ts:180-210, useCampaigns.ts:128); `InfoAirdrop.vue:307-388` (updateCampaignEndDate); `useAirdropOwnerActions.ts:45-57` (pause/unpause) [measured] | polygon/amoy | Campaigns.proposeCampaign, updateCampaignAmounts, updateCampaignEndDate, pause/unpause/deleteCampaign, getCampaign(sByUser/ByIds), getWhitelistedUsers, getUserId, isCorrectAmounts, isAbleToWhitelistUser | apiv2 `/api/v2/airdrops*`; whitelist `POST /api/v2/airdrops/{id}/whitelist {walletAddress}` returns `txHash` (v2-sdk.ts:290-316) → backend writes to the chain [derived: response carries txHash] | yes (campaigns on in both) | campaign program with PDA vault + PDA whitelist (or merkle distributor) | L |
| 21 | **Airdrop: participant claim** | `/goal/my-cause/:id`, `/goal/follow-my/:id`, `/goal/new-referral/:id` (router:641-666) → `RepostMyCause.vue:149-177`, `FollowMyAccount.vue:148-175`, `NewReferralCampaign.vue:175-223` → `useCampaign.isClaimable/claim/getCampaign` → `Campaigns.claim` [measured] | polygon/amoy | Campaigns.claim, isClaimable, hasClaimed | apiv2 (detail/participants) | yes | same as #20 | L |
| 22 | **PRO Rewards: claim** | `/dashboard/my-pro-rewards` → `ProTopPanel.vue` / `ProBottomPanel.vue` (require `selectedBlockchain === 'polygon'`, 116-144; error selector `0xe450d38c` at 166) → `useRewards.ts` (claim/claimAll 41-88, reads 98-174, `'polygon'` on 13 lines) → `parsers/Rewards.ts` + `RewardsAbi.json` [measured] | polygon/amoy (0x3E41… / 0xd923…) | Rewards.claim, claimAll, getAllClaimableRequests, getClaimRequests, getSingleClaimRequest, getTotalPendingAmount, isClaimable, getConfig | apiv2 `/api/v2/rewards/*` (summaries); whoever creates the on-chain claim requests does not appear in defi [assumption: backend] | yes | claims program | L |
| 23 | **Referral: claim** | `MyReferralsCard` (HomeRightBlock → DashboardHome; ProMidPanel) → `ModalClaimReward.vue:316-326` → `rewardsStore.fetchReferralClaim` → `POST /api/v2/rewards/referral/claim {wallet_address, indicated, causes}` (rewardsStore.ts:127) [measured] | address from `connectedAddress` | — | apiv2 pays [assumption] | yes | only address format on the front end; backend pays | S (front) |
| 24 | **Ambassador** | `/dashboard/my-referrals` and `/dashboard/ambassador` → `AmbassadorDashboardView.vue:88` → `ambassadorStore.ts`: `POST /api/v2/ambassadors/claim` → `{txHash}` (125-135), `PATCH /api/v2/ambassadors/recipient-address` (145-150); `PayoutAddressCard.vue:36,47` accepts only `/^0x[0-9a-fA-F]{40}$/` [measured] | EVM (paid by the backend) | — | apiv2 `/api/v2/ambassadors/*` | yes (demo seed via `VITE_AMBASSADOR_DEMO_SEED`) | validate base58; backend pays in SPL | S (front) |
| 25 | **StablePool (DeFi tab / staking)** | `MyWalletTabs.vue:23,43` (`FEATURES.stablePool`) → `DefiTab.vue` (approve 161, deposit 155, `'polygon'` on 13 lines), `LockedPositionsModal.vue`, `MyAssetsSlider.vue` → `useStablePool.ts` (deposit/redeem/forceWithdraw/estimateUserRewards/getDepositPositions; approve 350; fee 367; tokens USDT/USDC/PHLD 303-309) → `parsers/StablePool.ts` + `StablePoolAbi.json` [measured] | polygon mainnet (0x95A8…) | StablePool.deposit, redeem, forceWithdraw, estimateUserRewards, getDepositPositions | no | mainnet only [derived §flags] | staking program + SPL vaults | L |
| 26 | **Lending WBTC/WXRP/WETH ↔ USDC** | `MyWalletTabs.vue:31,46` (`FEATURES.lending && selectedBlockchain === 'polygon'`) → `LendingProtocol.vue` + modals (CollateralModal, LiquidationCurrent/Modal, …) → `useLending.ts` (3 pools 26-70; send 117, 199-202; fee 482-487) → `parsers/WBTCLanding.ts` + `WBTCLanding.json` (deposit, withdraw(Shares), addCollateral, removeCollateral, borrow, repay, liquidate + ~40 views incl. `getWBTCPrice`) [measured]. Price comes from the contract's own oracle (parser exposes getOracleFeeds/getOracleMode, but the front end only uses getWBTCPrice) [measured grep] | polygon/amoy (3 pools per network) | WBTCLanding.* | no | mainnet and amoy [derived §flags] | no direct equivalent; Kamino/MarginFi/Save or a custom program + Pyth; wrapped assets differ | L |
| 27 | **Onramp (buy crypto)** | `ButtonGroup.vue:125` → `OnramperBuyModal.vue:13-72` → `GET /api/onramper/sign?walletAddress=0x…` (services/onramperSign.ts:3-16) → nginx → `127.0.0.1:3001/sign` (nginx.conf.template:159-165) → `scripts/onramper-sign.mjs` (HMAC of `networkWallets=bsc:0x…,ethereum:0x…,polygon:0x…`) → iframe `buy.onramper.com?…&onlyCryptoNetworks=<chain>` [measured] | bsc, ethereum, polygon (config/onramper.ts:10) | Onramper widget | no | mainnet and `pk_` key only (config/onramper.ts:5-6) | `networkWallets=solana:<base58>` [assumption: Onramper supports Solana] | S |
| 28 | **Network switch** | `BalanceCard.vue`/`TopSelector.vue` → `selectedBlockchain` watcher (WalletStore.ts:1964-2011) → `switchNetwork` (1937-1952) → MetaMask/WC `wallet_switchEthereumChain` (metamask.ts:45-70, walletconnect.ts:272-279; `utils/addEthereumChain.ts`); `router.afterEach` forces a return to `'polygon'` (router/index.ts:757-763) [measured] | all | — | no | yes | no chainId concept; remove | S |
| 29 | **Causes / GiveBack / Support** | `MyCausesDetailView.vue:259` displays `cause.walletAddress` (read-only); `createSupportTicketV2` sends `walletAddress` (v2-sdk.ts:1242) [measured] | — | — | apiv2 | yes | address format on the backend | S |
| 30 | **Cancel pending txs** | `WalletStore.cancelPendingTransactions` (1792-1856, fixed gas 1500 gwei) — no caller [measured grep] | EVM | 0-value self-tx | — | **dead** | n/a | — |
| 31 | **Phil Ads** | commented-out routes (router/index.ts:203-249) [measured] | — | — | — | **dead** | n/a | — |

Outside the EVM scope, but present: **Endless** (ed25519/base58, FA tokens USDT/USDC, SliSwap) in all the generic flows above [measured: endless.ts, endless/AssetsMetadata.json].

---

## (b) Contracts and addresses by network

### b.1 App contracts (preset in `src/config/chain.ts:51-130`, overridable by `VITE_*` in 264-279) [measured]

| Key | Polygon mainnet (137) | Amoy (80002) | ABI / where it encodes | Functions actually used by the front end |
|---|---|---|---|---|
| paymentProcessor | **no preset**, required via `VITE_PAYMENT_CONTRACT_ADDRESS` (chain.ts:458-463); prod v2 = `0xf7540C2A4b751F9D9FE8FCf2f902606295e51D9A` (.env.example:86); historical `0xB1d5…9FBB`, `0xE65a…D6E9` (chain.ts:136-140) | no preset | `polygon/PaymentsProcessorAbi.json` via `parsers/Payments.ts:2,59` | see #15-17 (40 function names in the parser) |
| balanceProxy | `0xcDB351B06dE5E664D2F39625386958ea1Ba0E909` | `0x987dFCaB822a25B59c5718DBDf3f08E256Fe7435` | `EVM/balancesProxy.json` via `parsers/BalanceProxy.ts` | balancesOf |
| swapIntermediate | `0xFA46C2e68febbebdB45998389Cb5CE823Fe2A6FD` | null | `polygon/Swap.json` via `parsers/Swap.ts` | getPriceFromPair (+ events in SwapHistoryModal) |
| campaigns | `0xea5838b57DEd6FcDA656d5Aa0F88C31B7b477840` | `0x0fBd6b2378E508FE33D8a0c343176DbFf5ABb4Fc` | `polygon/CampaignsAbi.json` via `parsers/Campaigns.ts:2` | 16 functions (#20-21) |
| rewards | `0x3E4144Fc80d18AC54B5A6e080005964896730F8B` | `0xd9231c8e68e2c5d094351696a9b5736a98c82250` | `polygon/RewardsAbi.json` | 8 functions (#22) |
| stablePool | `0x95A8399f7cF8d4007D491b2F4822DA89b19c0de8` | null | `polygon/StablePoolAbi.json` | 5 functions (#25) |
| lendingWbtcUsdc | `0xef1e01c027285592C480ce4BB525cf9be3671CdA` | `0x08E97707C40df6Db6DDB8B548129E880f35dd30D` | `polygon/WBTCLanding.json` | #26 |
| lendingWxrpUsdc | `0x5d20e1e4CD2CC19FFA6BbDA0c407E2e40ec9805B` | `0x9D81673370f49432ae1fE2c7B916C7AA7D7b90f1` | same | #26 |
| lendingWethUsdc | `0x333c4CF3A3c51c53D493DdD61b781F7b15Ae6449` | `0xE84EF5D3F960072Da37d5DFa021A113e0CDb38e4` | same | #26 |
| phlPoolUniversalRouter | `0x8B844f885672f333Bc0042cB669255f93a4C1E6b` | `0xc206cE777F0D34ad4185fa812f6bd5A9919F59F3` | inline ABI PhlPool.ts:15-17 | execute |
| phlPoolQuoter | `0xE62f48b78D76A897E517497be4B944669Bd84516` | `0xca891BAA515ebeC7a3594f4258b77291D0832Ca9` | inline PhlPool.ts:24-26 | quoteExactInputSingle |
| phlPoolHook | `0xCfF2FB5c4f6503375a82F987169fEcc240fCE0C0` | null (pool without hook, 1% fee: chain.ts:129) | inline PhlPool.ts:28-35 | 6 views |
| permit2 | `0x000000000022D473030F116dDEE9F6B43aC78BA3` (both) | same | inline PhlPool.ts:19-22 | approve, allowance |
| radioSubscription | `0x7502643FC8954b327c21FFD265D50f9795324552` | `0x62D873D5eEc47516801a4dA8F936642406d5e4a0` | inline useRadioSubscription.ts:36-44 | subscribe |
| 1inch referrer (not a contract) | `0x095cf7d8EFdb9A120c356d1db97a8657A34D5bD9` | '' (chain.ts:512-514) | — | URL parameter |

### b.2 Tokens (chain.ts:79-88, 118-127, 390-399) [measured]

| Symbol | Polygon mainnet | Amoy | Decimals |
|---|---|---|---|
| PHL | `0x24c80D7F032Bc8D308F10d59e20d5a65b90b7334` | `0xf4DfAB9deE031db1d6351273d5098Cd1c13CB443` | 18 |
| PHLD | `0xA091A65640c4120399e49CB62177786DABbEC864` | null | 18 |
| USDC | `0x2791Bca1f2de4661ED88A30C99A7a9449Aa84174` — **bridged USDC.e** (docs/wallet-divergence-and-cmc-price-unification.md:59; web uses native USDC `0x3c49…3359`) | `0xb755153306bd61e2fb301fb725c9ec8c7409855c` | 6 |
| LUSDC (lending USDC) | null (uses USDC) | `0x79556F14c3470d658EAC4Ca14BcdABA9a7a908DA` | 6 |
| USDT | `0xc2132D05D31c914a87C6611C10748AEb04B58e8F` | `0x343C9BD905B589F022B0592aDFbd84B1891BA9a2` | 6 |
| WBTC | `0x1BFD67037B42Cf73acF2047067bd4F2C47D9BfD6` | `0x029Bb207B09554492bebF5Eb373A970c32072D51` | 8 |
| WETH | `0x7ceB23fD6bC0adD59E62ac25578270cFf1b9f619` | `0x2715639f3c9cbA713dd70F91491d4a379F07028f` | 18 |
| WXRP | `0x66bBB2b243Bda6997dd934b4C814A23D6AbE64f9` | `0xa626718aDE3897e14B80fB53D42C3892a30C9b29` | 18 |
| POL (native) | — | — | 18 (chain.ts:408-412) |

"Known" testnet addresses rejected in a mainnet build: `0x619b…1ab0`, `0x41E9…7582`, `0x06c6…9105` (PHL SALE), `0x8369…ED32` (USDT SALE), `0xC0c6…CDcf` (chain.ts:237-243) [measured].

### b.3 Addresses hardcoded outside chain.ts [measured]

| Where | Network | Address | Use |
|---|---|---|---|
| ethereum.ts:41 | Ethereum | `0x48cdf79f52159b61998F3583810e79eF120f7a80` | balanceProxy |
| bsc/bsc.ts | BSC | `0xc1398e7d4256b698269F39b4F289056737cD0D96` | balanceProxy |
| bsctestnet/bsctestnet.ts:6 | BSC testnet | `0xe0Ab079eC5C1bed4d7512e96808C6fc5FC043D91` | balanceProxy |
| sepolia/sepolia.ts:6-7 | Sepolia | `0xcDB351B0…E909` (same address as the Polygon mainnet proxy) and `wbtcLanding 0xf7D98DA7…7FAd` | proxy / unused [derived: grep 0 uses of `wbtcLanding`] |
| EVM/ethereum/AssetsMetadata.json | Ethereum | USDT `0xdAC17F…1ec7`, BNB `0xb8c774…dd52` | assets |
| EVM/sepolia/AssetsMetadata.json | Sepolia | USDC `0x0260…fC3C`; WBTC/WXRP/WETH **all** `0x5956…2A3f` | assets (same address for 3 tokens) |
| oneInch.ts:59 | all | `0xEeee…EEeE` | native sentinel |
| solana/AssetsMetadata.json | Solana | wSOL `So11111111111111111111111111111111111111112` | only SPL; **there is no PHL SPL** |
| endless/AssetsMetadata.json | Endless | USDT FA `USDTnzE4…kpM9`; testnet USDT `USDH437B…oa1s`, USDC `8iSN2eUj…9WZw` | assets |
| WalletStore.ts:1593-1601 | Endless | SliSwap pools `6ayE94ve…jBp5` / `Gqa7FddA…Q89L` | EDS price |

### b.4 ABIs [measured]

10 JSON files: `EVM/balancesProxy.json`, `EVM/ethereum/ERC20Abi.json`, `EVM/ethereum/campaignsAbi.json` (**0 importers**), `EVM/polygon/CampaignsAbi.json`, `ERC1155XAbi.json`, `PaymentsProcessorAbi.json` (2485 lines), `RewardsAbi.json`, `StablePoolAbi.json`, `Swap.json`, `WBTCLanding.json`. Inline ABIs: RadioSubscription (useRadioSubscription.ts:36-44), UniversalRouter/Permit2/V4Quoter/Hook (PhlPool.ts:15-35), `balanceOf` (ethereum.ts:45-49). All encode via `ethers.Interface.encodeFunctionData`; **there is no hand-concatenated selector**; the only manually assembled bytes are the Universal Router commands/actions (`0x10`, `0x06`, `0x0c`, `0x0f`, PhlPool.ts:3-6, 74-78, 120-121) and selector detection by prefix (`0x095ea7b3` ethereum.ts:557; `0xe450d38c` ProBottomPanel.vue:166).

---

## (c) External services

| Service | Where | How it is called | Secret/key | Solana equivalent |
|---|---|---|---|---|
| Polygon mainnet RPC | chain.ts:54-60 (publicnode, drpc, polygon-rpc, ankr, llamarpc) + `VITE_POLYGON_RPC_URL` (QuickNode) in front (364-373) | `CustomProviderJsonRpc` with failover and 60 s cache (ethereum.ts:76-98; EVM/ethereum/Provider.ts); histories use only `RPC_URL[0]` without failover (Swap/Staking/LendingHistory) [measured] | URL with token in env | Helius/Triton/QuickNode Solana |
| Amoy RPC | chain.ts:93-96 | same | — | devnet |
| Ethereum/BSC/Sepolia/BSC testnet RPC | metadata.json (llamarpc, bsc-dataseed, rpc.sepolia.org, data-seed-prebsc) + QuickNode overrides (WalletStore.ts:293-317) | same | `VITE_*_RPC_URL/WSS_URL` | out of scope |
| Solana RPC | metadata.json: `api.mainnet-beta`/`devnet`/`testnet.solana.com` | `new Connection(nodes[0].url)` without failover, `getVersion` health check on every call (solana.ts:40-52) [measured] | — | dedicated RPC required [assumption: public endpoint has a low rate limit] |
| Endless RPC | `rpc.endless.link/v1`, `rpc-test.endless.link/v1` (endless.ts:47-48, 344-345, 428, 545, 639) | Endless SDK | — | — |
| Bitcoin/Counterparty/Aspire | metadata.json: `nodes.blockvault.ai`, `138.68.49.69`, `http://rpc:rpc@164.90.152.209:4000`, `https://rpc:rpc@classic-api.tokenscan.io:4001/14001` | **not used** (filtered: WalletStore.ts:55, 276-277, 486) — `rpc:rpc` credentials in the bundle [measured] | — | remove |
| Etherscan v2 | `/api/explorer` (nginx.conf.template:136-149; vite.config.ts:163-170) with direct fallback (ethereum.ts:142, 152-165) | history #12 | `ETHERSCAN_API_KEY` server-side; `VITE_ETHERSCAN_API_KEY` ships in the bundle [measured] | `getSignaturesForAddress` / Helius |
| Polygonscan (links) | `EXPLORER_URL` (chain.ts:381-388), utils/blockExplorer.ts:3-38 | "View on Polygonscan" links | — | Solscan/explorer.solana.com (already in blockExplorer.ts:9-11) |
| 1inch v6 | `/api/swap/*` → api.1inch.dev (nginx:106-122) | #9 | `ONE_INCH_API_KEY` server-side | Jupiter |
| Onramper | buy.onramper.com + `/api/onramper/sign` → `127.0.0.1:3001` (scripts/onramper-sign.mjs) | #27 | `VITE_ONRAMPER_API_KEY` (pk_), `ONRAMPER_SECRET_KEY` server-side | same with the solana network |
| WalletConnect | `@walletconnect/ethereum-provider` (walletconnect.ts:40-53) | #3 | `VITE_WALLETCONNECT_PROJECT_ID` | WC solana namespace / wallet adapter |
| MetaMask SDK | `@metamask/sdk` (metamask.ts:9) | #3 | — | Phantom |
| Phantom (`window.solana`) | WalletStore.ts:1315-1336 | signs Solana when provider = Metamask | — | already Solana |
| CoinGecko | WalletStore.ts:1585-1688 (POL/ETH/BNB/SOL) | fiat price | — | keep (SOL) |
| SliSwap | WalletStore.ts:1593-1640 | EDS price | — | — |
| CoinMarketCap (via apiv2) | cryptoPricesStore.ts:59 → `/api/v2/wallets/tokens/prices`; icons `s2.coinmarketcap.com` | valuation | backend | keep |
| Metaplex Token Metadata | solana.ts:23-25 (umi) | SPL metadata | — | already Solana |
| Oracles | inside the lending contracts (getOracleFeeds/getOracleMode/getWBTCPrice in the WBTCLanding parser) | read via eth_call | — | Pyth/Switchboard |
| Indexer | **none** in defi; uses Etherscan + direct `getLogs` [measured: grep with no indexer host] | — | — | own indexer or Helius |
| `verifyRpcChain` | main.ts:62 → utils/verifyRpcChain.ts (`eth_chainId` at boot, Sentry alert) | boot | — | `getGenesisHash` |
| BSCScan | `VITE_BSCSCAN_API_KEY` declared (env.d.ts:16, .env.example:177) and **unused in src** [measured grep] | — | — | remove |

---

## (d) Cross-cutting points (with counts)

Count via `grep -rnE` over `src/**/*.{ts,vue}`, excluding `*.spec.ts`, `*DemoSeed*`, `client/sdk.gen.ts`, `client/types.gen.ts`, `types/client.d.ts` [measured; the regex is the count, not a semantic analysis]:

| Point | Occurrences | Files | Note |
|---|---|---|---|
| `'polygon'` / `"polygon"` literal | **142** | 32 | includes the already-known ones (useRadioSubscription.ts:123,152,199; usePayments.ts:266; useStablePool.ts:350; chain.ts:177) and more: useCampaign.ts (23), useStablePool.ts (19), useRewards.ts (13), DefiTab.vue (13), router/index.ts:761-762, WalletStore.ts:54,258,1562,1568 [measured] |
| `connectedAddress` | 312 | 59 | single address assumed to be EVM in several places [measured] |
| `selectedBlockchain` | 107 | 32 | [measured] |
| `ethers` import | 46 | 40 | [measured] |
| unit conversion (`parseUnits`/`formatUnits`/`toDecimalFromBig`/`*Ether`) | 123 | 27 | EVM decimals; SPL uses the mint's `decimals` [derived] |
| EVM labels/terms (`POL`, `MATIC`, `gwei`, `ERC-20`, `ERC20`, `BEP-20`) | 109 | 34 | includes asset type `'ERC20'` in SQLite [measured] |
| `CHAIN_ID`/`CHAIN_NAME` | 52 | 16 | [measured] |
| approve/allowance (`allowance(`, `approveEncoded(`, `approvedEncoded(`, `sentApprove(`, `calculateFeeToApprove(`) | 53 | 17 | approve+transferFrom model; in SPL becomes a delegate or a direct transfer [derived] |
| `MaxUint256` (infinite approve) | 8 | 4 | usePayments.ts:104-110, useRadioSubscription.ts:62,150,158, PaymentView.vue:184,468, useIsPayment.ts:146 [measured] |
| `callEncodedViewFunction(` | 31 | 9 | see the argument-order trap (§0) |
| `sendTransaction(`/`sendRawTransaction(` | 27 | 13 | |
| `buildTransaction(` | 23 | 13 | |
| `suggestedFee(` | 16 | 11 | Polygon band 800–5000 gwei (polygon.ts:8-12) |
| `waitForTransaction(` | 10 | 8 | |
| `CONTRACTS.*` | 18 | 11 | |
| explorer/polygonscan | 29 | 14 | |
| EVM address validation (regex `0x…{40}`, `isAddress(`, `isEvmAddress(`, `getAddress(`) | 14 | 10 | + `EVM_CHAINS` in utils/address.ts:3-12; `PayoutAddressCard.vue:36`; `config/onramper.ts:8`; `scripts/onramper-sign.mjs` |
| keystore/unlock (`Password.value`, `unlockWallet`, `fromEncryptedJson`) | 48 | 9 | |

Other cross-cutting points [measured unless noted]:
- **On-chain gate in navigation:** `requiresPayment` routes read the PaymentProcessor on every navigation outside the 60 s cache (router/index.ts:746-752; useIsPayment.ts).
- **Polling:** balance auto-refresh every 5 s with a 10 s floor per chain (WalletStore.ts:163-176).
- In-memory **nonce tracker** (WalletStore.ts:62-121) and legacy `type: 0` tx with `gasPrice` (ethereum.ts:665-675).
- **`window.ethereum`** typed globally (env.d.ts:98-100); `vite-plugin-node-polyfills` (vite.config.ts:97).
- **SQLite schema** (migrations/1746438710969-migrations.ts + 1783641600000-add-secret-kind.ts): tables `Assets, Balance, Blockchain, EncryptedWallet, Metadata, Nodes, Transactions, TxHashEntity, Wallet`. Fields with EVM/BTC semantics: `Wallet.nonce/path/pubkey/scriptpubkey/scriptpubkey_asm`, `Blockchain.chainId/derivation/joinUtxos`, `Assets.type` (ERC20/ERC1155/MainCurrency/SPL/FA), `Assets.tokenId`, `EncryptedWallet.encrypted` (ethers JSON keystore) + `secretKind` [measured: entities/*.entity.ts]. The same keystore is written **once per chain** (WalletStore.ts:663-675) [measured].
- **Capacitor:** SQLite encryption on (capacitor.config.ts:9,18); `iosKeychainPrefix: 'angular-sqlite-app-starter'` (template leftover) [measured]. No native chain plugin [measured: package.json].
- **CI/Docker:** ~45 chain/contract/flag `VITE_*` variables, duplicated with a `_DEV` suffix [measured: grep in .github/workflows and Dockerfile].

---

## (e) Dead or no-op code

| Item | Evidence |
|---|---|
| `hdwallet.ts:224-342` — 14 Solana wrappers (ensureAssociatedTokenAccount, buildCreateAtaAndTransfer, getTokenAccountsByOwner, getPrioritizationFee, buildComputeBudget, requestAirdrop, getTokenMetadataJson, wrapSol, unwrapSol, closeEmptyTokenAccount, simulateEncodedDetailed, signMessage, resolveAta, getProgramAccountsLite) | 0 calls outside `src/services/{hdwallet,blockchains}` [measured grep] |
| Also without a caller in hdwallet.ts: `getUnconfirmedHistoryTx` (47), `getMetadata` (69), `getUri` (79), `confirmedNonce` (112), `cancelPendingTransaction` (119), `createAssociatedTokenAccount` (171), `addNetwork` (211) | [measured grep] |
| `WalletStore.cancelPendingTransactions` (1792-1856) and `swapExactUSDTForPHLEncode` (1782-1790) | only defined/exported [measured grep] |
| `EVM/ethereum/campaignsAbi.json` | 0 importers; the live one is `EVM/polygon/CampaignsAbi.json` (Campaigns.ts:2) [measured] |
| `EVM/erc20.ts` | 0 importers [measured] |
| `ERC1155X` parser/ABI + ERC1155 paths in ethereum.ts | no `AssetsMetadata` has type ERC1155/ERC1155X [derived: jq listing of the 5 EVM files] |
| `MetadataApi` (ethereum/metadataApi.ts) | reachable only via `getMetadata`, which has no caller [derived] |
| `sepolia.ts:7` `wbtcLanding` | 0 uses [measured] |
| bitcoin/counterparty/aspire/asp entries in metadata.json (with `rpc:rpc@`) | filtered (WalletStore.ts:55, 276-277, 486) [measured] |
| `VITE_BSCSCAN_API_KEY` | declared, unused [measured] |
| Phil Ads routes | commented out (router/index.ts:203-249) [measured] |
| `MyReferralsView.vue` | not routed (`my-referrals` points to AmbassadorDashboardView, router:125-127) [measured] |
| `usePayments` functions with no consumer outside the file itself: unlinkWallet(For), usePromoCode, paySelfFor, isPaymentDue, getWalletUsers, getUserOfferStatus, isPromoCodeUsedBy, getPaymentTokens, getPaymentTokenInfo, getBillingConfig, getAnnualPlan, isMyWallet | [measured grep; they may be used internally in usePayments.ts — not verified] |
| Lending admin functions in the parser (setAdmin, setCaps, setConfig, setOracleDirect, setOracleRatio, pause/unpause, init, accrue) | do not appear in useLending/component calls [measured grep `WBTCLanding\.`] |
| `WalletChangeModal` (Radio) | UI states "Nothing is sent to a wallet" (WalletChangeModal.vue:22) [measured] |

---

## (f) NestJS backend (`philcoin-phl/backend`)

**phil-defi does not use this backend.** Grep in defi (src, docs, nginx, vite, workflows) for the `phillwallet`/`ideasoft` host and for the Nest routes (`generate-challenge`, `block-pointer`, `/on-ramp`, `token/balances`, `transactions/history|pending`, `staking/add-address|history`, `is-jwt-valid`) = 0 occurrences [measured]. defi talks to apiv2 (API Gateway `*.execute-api.us-east-1.amazonaws.com`, .env.example:2-3), the phil-web BFF and philradio-api [measured]. Nest host: `phillwallet-backend.sre.ideasoft.io` (helm-values.yaml) [measured] — by its name and its signature login + push token, it is the mobile app's backend [assumption].

What it does with the chain (origin/develop `04c7fd0`) [measured unless noted]:

| Module | Evidence | Function |
|---|---|---|
| auth | auth.controller.ts:28-45; auth.service.ts:214 `ethers.verifyMessage` | login via challenge signed by EVM addresses + deviceId/pushToken |
| blockchain | blockchain.service.ts:16-59; constants.ts `Chain {ETH,BNB,POL,OPT,ARB}` | `JsonRpcProvider` per chain, `eth_getBlockReceipts`, receipts, `getCode` |
| indexer + jobs | jobs.service.ts:58-70 (runIndexerLoop for ETH, BNB, OPT, ARB, POL), 85-97 (processor); indexer.service.ts:36-157 (block pointer per chain) | own per-block indexer |
| filter | filter.service.ts:113-235 | filters ERC20 transfers, native transfers, approve to `STABLE_POOL`, calls to `SWAP_CONTRACT`, only for addresses in the wallet table |
| transactions | transactions-processor.service.ts (646 lines), controller `GET history`, `POST pending` | history/pending |
| token/balance/coingecko | token.controller.ts (`add`, `balances`, `info`, `price`); token/constants.ts (17 addresses, chains ETH/ARB/OPT/POL/BNB; PHL commented out on BNB, 162-165) | balances and prices |
| on-ramp | on-ramp.controller.ts `POST /on-ramp`, guards/onramper.guard.ts | Onramper webhook |
| web-staking | web-staking.controller.ts `GET staking/add-address`, `GET staking/history` | tracks web staking wallets |
| notification | firebase-admin (package.json) | transaction push notifications [derived: module + dep] |
| addresses | common/constants.ts:52-69 — `STABLE_POOL` mainnet `0xb739e3f4…6e95` (**≠ the defi StablePool `0x95A8…0de8`**), `SWAP_CONTRACT 0x1111111254…0a65`, `USDC_POLYGON 0xea63…9129`, `USDT_POLYGON 0x8f57…ee78`, `PHIL_COIN_STABLE 0x2ccf…9224` (same on testnet and mainnet, except STABLE_POOL) | [measured]; the backend points to a different StablePool [derived] |
| **feat/btc** (`31b66c7`) | `git diff --stat develop...feat/btc`: 23 files, +1230/−17, new `src/modules/bitcoin/` (indexer 262, processor 250, rpc 77, filter 67) + wallet.service +117 | Bitcoin indexer/processor |

For the migration: if mobile is out of scope, this backend (5 EVM indexers + BTC) has no consumer in defi [derived from the two measurements above]. The backend part that matters for defi is **apiv2** (airdrops/whitelist with `txHash`, rewards/referral claim, ambassadors claim, radio checkout/status, prices) — which **is not in this repo** and was not inventoried [measured: routes in defi; apiv2 code not read].
