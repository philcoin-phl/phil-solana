# Inventário de integrações blockchain — phil-defi (EVM → Solana)

**Fonte:** export somente-leitura em `scratchpad/defi` (commit `12acdc6` de `origin/develop` informado pelo solicitante; o export não tem `.git`, então o hash não foi verificado nesta sessão [suposição]). Backend NestJS lido via `git show origin/develop:<path>` em `~/Projects/Phil/backend` (HEAD remoto `04c7fd0`; o working tree local está 15 commits atrás [medido: `git status -sb`]). Nada foi editado.

**Marcas de procedência:** [medido] = li o arquivo:linha ou rodei o grep nesta sessão · [derivado] = conclusão minha sobre algo medido, raciocínio dito na frase · [suposição] = não verificado.

**Caminhos:** relativos à raiz do export (`src/...`), salvo indicação `backend:`.

**Definição de esforço** [derivado, critério meu]: **P** = troca de config/validação/rótulo/cliente HTTP, sem programa on-chain novo · **M** = reescrever o cliente de chain com SDK Solana já existente (web3.js/spl-token já estão no `package.json`), sem programa novo · **G** = exige programa on-chain novo (Anchor/nativo) e/ou migração de estado/saldos/liquidez.

**Flags que decidem "Ativo"** [medido `src/config/chain.ts:434-451`]: a feature liga sozinha quando todos os endereços resolvem. Com os presets: **mainnet** → swap1inch, fiatValues, phlPool, phlPrice, lending, stablePool, campaigns, rewards = todos `true`; **amoy** → swap1inch=false, fiatValues=false, phlPrice=false (swapIntermediate `null`, chain.ts:102), stablePool=false (chain.ts:105), phlPool/lending/campaigns/rewards=true [derivado: presets de chain.ts:51-130 aplicados às regras de 434-451]. Valores reais de produção não estão no repo; o CI injeta `VITE_*` por secret [medido: `.github/workflows/*.yml` referenciam `VITE_CHAIN_NETWORK`, `VITE_FEATURE_*`, endereços].

---

## 0. Arquitetura do caminho de chain (o que toda feature atravessa)

| Camada | Arquivo:linha | Observação |
|---|---|---|
| Config de rede/contratos/tokens/flags | `src/config/chain.ts:1-514` | Rede EVM interna sempre chamada `'polygon'` (`CHAIN_NAME`, chain.ts:177); qual Polygon vem de `VITE_CHAIN_NETWORK` mainnet/amoy (160-169) [medido] |
| Metadata de todas as chains | `src/services/blockchains/metadata.json` | 16 entradas: asp, aspire, bitcoin, bitcointestnet, bsc, bsctestnet, counterparty(+testnet), endless(+testnet), ethereum, polygon, sepolia, solana, solana-devnet, solana-testnet [medido: `jq keys`] |
| Chains listadas no seletor | `chain.ts:182-195` (`isChainListed`) + `useWallet.ts:57` | mainnet: polygon, ethereum, bsc, solana, endless; testnet: polygon(amoy), sepolia, bsctestnet, solana-devnet, solana-testnet, endless-testnet [derivado: regra `TESTNET_CHAIN_NAMES.has(name) === IS_TESTNET` sobre as chaves do metadata, descontando `NOTallowed` em WalletStore.ts:55 e `delete aspire/asp` em 276-277] |
| Composable de carteira | `src/composables/useWallet.ts:361-374` (`sendTransaction`) | todo envio passa aqui → `walletStore.sendRawTransaction` + `useTransactions` + `updateAllAssets` [medido] |
| Store central | `src/stores/WalletStore.ts` (2068 linhas) | build (1217-1277), sign+send (1279-1520), eth_call (1522-1548, 1749-1780), allowance/approve (1690-1737), fee (1166-1215), preço (1550-1688), wait (1858-1871) [medido] |
| Fachada HD | `src/services/hdwallet.ts:6-343` | estende o dispatcher; muitos wrappers sem chamador (ver §e) [medido] |
| Dispatcher chain×provider | `src/services/connectors/metamask/index.ts:27-74` | `mappedBlockchain` (polygon/ethereum/bsc/bsctestnet/sepolia/solana*/endless*) + `mappedProvider` (Metamask/WalletConnect/NativeProvider) e faz spread `{...chain, ...provider}` (67-74) [medido] |
| Impl EVM | `src/services/blockchains/ethereum/ethereum.ts` (917) + `polygon/polygon.ts` (136) + `bsc.ts`, `bsctestnet.ts`, `sepolia.ts` | tx legada type 0 (ethereum.ts:665-675), `unsignedSerialized` (638-658), `eth_sendRawTransaction` (753-759), banda de gas Polygon 800–5000 gwei (polygon.ts:8-12) [medido] |
| Impl Solana | `src/services/blockchains/solana/solana.ts` (770) | ver §1 linha "Enviar" e §e [medido] |
| Impl Endless | `src/services/blockchains/endless/endless.ts` (717) | ed25519 base58, SDK `@endlesslab/endless-ts-sdk` [medido: endless.ts:28-44, package.json] |
| Persistência local | SQLite via TypeORM + `@capacitor-community/sqlite`/jeep-sqlite (`src/database/source/dataSource.ts:14-16,35-39`) | ver §d "Schema" [medido] |

**Armadilha de argumentos** [medido + derivado]: os composables chamam `walletStore.callEncodedViewFunction(from, encoded, contract, chain)` (ex.: usePhlPoolSwap.ts:92-97); o store declara `(encoded, from, ...)` (WalletStore.ts:1749-1754); `hdwallet.callEncodedViewFunction` declara `(from, encoded, ...)` e repassa `(encoded, from, ...)` (hdwallet.ts:186-194); a impl declara `(encoded, from, ...)` (ethereum.ts:785-790). As duas trocas se cancelam [derivado: seguindo a ordem posicional pelas 3 camadas]. Quem "corrigir" uma camada só quebra 31 chamadas (§d).

---

## (a) Tabela por feature de usuário

| # | Feature | Cadeia tela → store/composable → cliente de chain → contrato/API | Rede(s) | Contrato.função / API | Backend | Ativo? | Equivalente Solana | Esf. |
|---|---|---|---|---|---|---|---|---|
| 1 | **Criar carteira (seed nova)** | `/seed-length`, `/create-seed/:seedLength` (router/index.ts:56-72) → `CreateSeedWalletView.vue:24-25` → `HdWallet.createMnemonic` (hdwallet.ts:7-11, entropia 16/32 bytes) + `addressFromSeed` (hdwallet.ts:18-22, secp256k1 → 0x) → `CreateOrImportWalletView.vue:95` → `WalletStore.createNativeWallet` (WalletStore.ts:617-689) → `HdWallet.encryptHdWallet` = `HDNodeWallet.encrypt` (keystore JSON do ethers, hdwallet.ts:13-15) → grava 1 `Wallet` + 1 `EncryptedWallet` **por chain** (WalletStore.ts:638-675) [medido] | todas | — | não | sim (rotas públicas pós-login) [medido router] | derivar ed25519 `m/44'/501'/0'/0'` (já existe em solana.ts:507-510) e gravar pubkey base58; keystore agnóstico de curva | M |
| 1b | **Bug Solana = 0x** | `WalletStore.ts:644-653`: só `endless`/`endless-testnet` recebem endereço base58 (644-648); **todo o resto, inclusive `solana`, `solana-devnet`, `solana-testnet`, recebe `wallet.address` 0x** (649-653). O comentário em WalletStore.ts:1973-1979 afirma "Solana: Base58" — o código contradiz [medido]. Consequência: ao trocar para Solana o `connectedAddress` vira o 0x (WalletStore.ts:1983-1991) [medido]; `new PublicKey('0x…')` lança → envio falha e o modal de receber mostra 0x como endereço Solana (ReceiveAddressModal.vue:95-104) [derivado: 0x contém '0', fora do alfabeto base58] | solana* | — | — | código ativo, saída errada | corrigir derivação | P |
| 2 | **Importar carteira** | `/import-wallet` (router:82-88) → `CreateOrImportWalletView.vue:56,95` → mesmo caminho do #1 [medido] | todas | — | não | sim | idem #1 | M |
| 3 | **Conectar carteira externa** | `WalletConnector.vue:95` (usado em `HeaderDashboard.vue`, `HomeView.vue`) → `WalletStore.createInjectedWallet` (716-819) → MetaMask: `metamask.ts:102-140` (`eth_requestAccounts`), troca de rede 45-70 (`wallet_switchEthereumChain`/`wallet_addEthereumChain`); WalletConnect: `walletconnect.ts:40-53` (`EthereumProvider`, `chains:[CHAIN_ID]`, opcionais `[1,56]` ou `[11155111,97]`, métodos custom `wallet_getAccounts`/`wallet_signAndSubmitTransaction` para Solana/Endless 199-241) [medido]. O par do WC não-EVM é o app mobile (comentário WalletStore.ts:1221-1223 "the mobile app") [medido comentário] | EVM; Solana/Endless só via WC | eth_requestAccounts, eth_sendTransaction | não | sim | Wallet Adapter (Phantom/Solflare) / WC namespace `solana:`; **o par mobile sai do escopo** [derivado do contexto] | M |
| 4 | **Handoff da carteira PhilSocial** | `main.ts:36` → `walletBridge.ts:104-144` (postMessage do opener, origem = BFF) → `ConnectPhilsocialWalletBanner.vue` (App.vue) → `usePhilsocialWalletConnect.ts:96-118`: decifra AES-GCM/PBKDF2-600k com o PIN (walletBridge.ts:157-186), confere `HdWallet.addressFromSeed` (0x) contra `exported.address`, chama `createNativeWallet` [medido] | EVM (+Endless no payload) | — | BFF phil-web (origem) | só `AUTH_MODE==='bff'` e web (walletBridge.ts:50-51) [medido] | payload hoje tem `address` e `endlessAddress` (walletBridge.ts:31-35), sem endereço Solana; checagem de integridade precisa de ed25519 | P |
| 5 | **PIN / desbloqueio / auto-lock** | `PinModal.vue:103` (`PIN_LENGTH = 4`) → `WalletStore.unlockWallet` (1140), `migrateToPin` (1090), `lockWallet` (1082); `useWalletAutoLock.ts:24`; cada assinatura decifra o keystore com `Wallet.fromEncryptedJson` (WalletStore.ts:1352, 1413, 1469, 1828) [medido] | todas | — | não | sim | trocar formato do keystore (hoje JSON ethers/secp256k1) por blob de mnemônico cifrado; migrar SQLite existente | M |
| 6 | **Saldos / lista de ativos** | `MyWalletView` → `useWallet.ts:48-79` → `WalletStore.updateAllAssets` (1929-1935) + auto-refresh a cada 5 s com piso de 10 s por chain (163-176) → EVM: `BalanceProxy.balancesOf` (parsers/BalanceProxy.ts; ethereum.ts:241-248) com fallback `balanceOf` unitário (ethereum.ts:44-49, 282-290); Solana: solana.ts:61-105; Endless: endless.ts:151-212 [medido]. Tokens Polygon vêm de `CONFIGURED_TOKENS` (EVM/polygon/assets.ts) [medido] | todas | BalanceProxy.balancesOf, ERC20.balanceOf | não | sim | `getTokenAccountsByOwner`/`getMultipleAccounts` (wrapper já existe, sem uso: solana.ts:307) | P |
| 7 | **Enviar** | `ButtonGroup.vue:131` `SendTokensFlow` (+ `TokensListTab.vue`, `AddressDetailView.vue:166`; rota legada `/dashboard/transfer/...` só deep-link, ButtonGroup.vue:67) → `sendTokensStore.ts` (valida destino 265 via `walletStore.isValidAddress`; `parseUnits` 275; fee 234/309; envio 411) → `useWallet.buildTransferData` (256-304) / `sendTransfer` (348-359) → `WalletStore.buildTransaction` (1217-1277) → `WalletStore.sendRawTransaction` (1279-1520) → EVM: `transferErc20Encode` + `buildTransaction` (ethereum.ts:609-658) + assinatura local com nonce tracker (WalletStore.ts:1445-1502) + `eth_sendRawTransaction` [medido]. **Solana:** `buildTransaction`/`getTransferEncodedByType` (solana.ts:166-225) serializam sem `recentBlockhash`; só o caminho Phantom (WalletStore.ts:1329-1330) preenche blockhash [medido]; SPL não cria ATA do destino (solana.ts:207-215) [medido] | polygon, ethereum, bsc, solana, endless (+testnets) | ERC20.transfer / transferência nativa | não | sim (EVM); Solana quebrado [derivado: #1b + sem blockhash] | `SystemProgram.transfer`, `transferChecked` + `createAssociatedTokenAccountIdempotent`, blockhash + priority fee | M |
| 8 | **Receber** | `ButtonGroup.vue:150` → `ReceiveAddressModal.vue:95-104` (endereços das linhas `Wallet` da chain) + rótulos "POL, ERC-20", "SOL, SPL", "EDS, FA" (38-44) [medido] | todas | — | não | sim | depende de #1b | P |
| 9 | **Swap agregador (1inch)** | `ButtonGroup.vue:132` `SwapTokensFlow` → `swapTokensStore.ts` (venue 164; approve 575-593; build/send 615-632) → `services/oneInch.ts` (`/api/swap/{chainId}/quote|swap|approve/spender|tokens`, 95-186; `CHAIN_ID_MAP` polygon/ethereum/bsc 60-66; fee 1% + referrer 0x095c… 46-56, chain.ts:512-514) → nginx `location ~ ^/api/swap/` → `api.1inch.dev/swap/v6.0` com `ONE_INCH_API_KEY` (nginx.conf.template:106-122; dev: vite.config.ts:154-160) [medido] | polygon, ethereum, bsc | 1inch Router (spender via API) + ERC20.approve | não | só mainnet (`FEATURES.swap1inch`, chain.ts:435) | Jupiter Swap API | M |
| 10 | **Swap PHL↔USDT (pool Uniswap v4)** | `swapTokensStore.ts:157-164` (`getPhlPoolDirection`, utils/phlPoolRoute.ts) e rota `Swap` (`SwapView.vue`, alcançada por MyAssetsSlider.vue:349) → `usePhlPoolSwap.ts`: cotação V4Quoter (104-111), regras de venda do hook (123-165), ERC20.approve→Permit2 (351-365), `Permit2.approve` (381-387), `UniversalRouter.execute` (410-426) → `parsers/PhlPool.ts:72-188` (ABIs inline 15-35; comandos/ações em bytes 3-6, 74-78, 120-121) → config `EVM/polygon/phlPool.ts` (fee dinâmica `8388608`, tickSpacing 60, slippage 300 bps, máx 100 USDT por compra, deadline 600 s) [medido] | polygon/amoy | UniversalRouter.execute, V4Quoter.quoteExactInputSingle, Permit2.approve/allowance, Hook.minimumPhlPerSell/dailyCapPhl/capExpiresAt/capActive/soldToday/quoteSellFeePips | não | mainnet e amoy (`FEATURES.phlPool`) [derivado §flags] | pool CLMM (Raydium/Orca/Meteora) PHL/USDT; limites de venda e taxa 50-70% (phlPool.ts:59-61) exigem programa próprio ou Token-2022 transfer hook | G |
| 11 | **Preço PHL / valores fiat** | `WalletStore.getPricePHL` (1550-1582) → `polygon.getPricePHL` (polygon.ts:30-50) → `Swap.getPriceFromPair` no `swapIntermediate` 0xFA46… [medido]; nativos via CoinGecko (WalletStore.ts:1585-1688); EDS via SliSwap (1593-1640); valuation via backend `GET /api/v2/wallets/tokens/prices?ids=<CMC>` (cryptoPricesStore.ts:59-61; IDs em utils/cryptoPrices.ts:27-38, PHL=18984) [medido] | polygon | SwapIntermediate.getPriceFromPair | apiv2 (CMC proxy) | phlPrice só mainnet; fiat só mainnet [derivado §flags] | Jupiter Price API / leitura do pool | P |
| 12 | **Histórico da carteira** | `MyAssetsSlider` → `AllTransactionsHistory` → `useWalletHistoryTransactions.ts:81-91` → `hd.getAllHistoryTx` (hdwallet.ts:34-45) → EVM `getAllAddressTransactions` (ethereum.ts:484-514) → `GET /api/explorer?module=account&action=txlist|tokentx&chainid=…` (113-165) → nginx → `api.etherscan.io/v2/api` com `ETHERSCAN_API_KEY` (nginx.conf.template:136-149); fallback direto com `VITE_ETHERSCAN_API_KEY` no bundle (ethereum.ts:142) [medido]. Solana: `getSignaturesForAddress` limit 20 (solana.ts:550-598). Card da home fixo em `'polygon'` (TransactionsCard.vue:74-75). Pendentes em `localStorage.unconfirmedTransactions` (TransactionsStore.ts:31-45) [medido] | todas | Etherscan v2 API | não | sim | `getSignaturesForAddress` + `getParsedTransactions` ou indexador (Helius) | M |
| 13 | **Históricos de Swap / Staking / Lending** | `MyAssetsSlider` → `SwapHistoryModal.vue:203-248` (eventos do Swap.json no swapIntermediate), `StakingHistoryModal.vue:169-302` (StablePoolAbi), `LendingTransactionHistory.vue:180-392` (WBTCLanding.json): `new JsonRpcProvider(RPC_URL)` + `getLogs` numa janela de blocos, sem failover [medido] | polygon | eventos dos contratos | não | sim (dependem das flags) | logs de programa via `getSignaturesForAddress(programId)` ou indexador | M |
| 14 | **Detalhe de tx/endereço + busca global** | `TransactionDetailView.vue:229-245` (lista EVM fixa), `AddressDetailView.vue:182`, `useGlobalSearch.ts:185,214,540,771` → `useChainData.ts:73-208` (`getTransaction`, `getTransactionReceipt`, `getBlock`, `getTransactionCount`, `getCode`) [medido] | EVM | JSON-RPC | não | sim | `getTransaction`/`getAccountInfo`; links Solscan | M |
| 15 | **PRO: gate de pagamento** | **toda rota com `requiresPayment`** (router/index.ts:545-547, guard 746-752) → `useIsPayment.isPayment` (stores/useIsPayment.ts) → `usePayments.getUserByUUID` (618-643) + `isPaymentDueFor` (566-570) → PaymentProcessor via eth_call; cache 60 s [medido] | polygon | PaymentProcessor.getUserIdByUUID/getUserById/isPaymentDueFor/getConfig | não | sim — caminho crítico de navegação [derivado] | ler conta PDA do programa de assinatura | G |
| 16 | **PRO: checkout/assinatura** | `/payment` (router:685-689) `PaymentView.vue` (approve MaxUint256 456-468; registerWithPlan, paySelf, paySelfNow, resumeFor, getUserByWallet) + `ManageMySubscriptions.vue` (changeSubscription(For), cancelFor, resume(For)) + `ReapprovalBanner.vue` (DashboardHomeView) → `usePayments.ts` (sendTx 241-275 com `waitForTransaction(…,'polygon',1)` em 266) → `parsers/Payments.ts` + `PaymentsProcessorAbi.json` (2485 linhas) [medido]. Cobrança recorrente por "keeper" que puxa via allowance (comentários useIsPayment.ts:27, usePayments.ts:23,428,463) [medido comentário] | polygon | register, registerWithPlan, paySelf, changeSubscription(For), cancel(For), resume(For), getLastAltAmount, allowance/approve | não (no defi) | sim | programa Anchor de assinatura + delegação SPL (`approve` delegate) + crank do keeper | G |
| 17 | **Carteiras vinculadas (Account Settings › Wallets)** | `/dashboard/account-settings/wallets` → `MyWallet.vue` + `utils/pendingWalletLinks.ts` → `usePayments` linkWalletToUUID, approveWalletLink(For), revokeWalletLink(For), setPrimaryWallet(For), getUserWallets, canCompleteWalletLink [medido grep de consumidores] | polygon | PaymentProcessor.* | não | sim | parte do programa de #16 | G |
| 18 | **PhilRadio: assinatura** | `Sidebar.vue`, `PhilRadioSubscriptionModal.vue`, guard da rota `radio` (router:413-424) → `useRadioSubscription.ts`: `GET /api/v2/subscription/radio/checkout` (79-104, confere contrato e USDT contra config), `GET …/radio/status` (106-115), allowance/approve MaxUint256 (117-173), `subscribe(string,uint8,uint8)` ABI inline (36-44, 175-219); literal `'polygon'` em 123, 132, 152, 160, 183, 199, 210, 215 [medido] | polygon/amoy (RadioSubscription 0x7502… / 0x62D8…) | RadioSubscription.subscribe + USDT.approve | apiv2 `/api/v2/subscription/radio/*` | só web (`philRadioAvailable = !Capacitor.isNativePlatform()`, utils/radioPlatform.ts:8) | programa de assinatura (pode ser o mesmo de #16) | G |
| 19 | **PhilRadio: carteira de saque** | `WalletChangeModal.vue:22` ("Nothing is sent to a wallet") + `utils/radioEarnings.ts:30-37` valida **TRC-20 (Tron)** [medido] | Tron (mock) | — | — | UI ativa, sem efeito on-chain [medido texto do modal] | decidir rede de saque | P |
| 20 | **Airdrop: criar/gerir** | `/dashboard/my-airdrops/create` → `MyAirdropForm.vue:463-484` (approve PHL ao Campaigns), 571-654 (`proposeCampaign`; descobre o id comparando `getCampaignsByUser` antes/depois, 580-654) → `useCampaign.ts` (encode/fee/send, `'polygon'` em 23 linhas) → `parsers/Campaigns.ts` + `polygon/CampaignsAbi.json` → backend `POST /api/v2/airdrops {id=onChainId, totalAmount, amountPerUser,…}` (v2-sdk.ts:180-210, useCampaigns.ts:128); `InfoAirdrop.vue:307-388` (updateCampaignEndDate); `useAirdropOwnerActions.ts:45-57` (pause/unpause) [medido] | polygon/amoy | Campaigns.proposeCampaign, updateCampaignAmounts, updateCampaignEndDate, pause/unpause/deleteCampaign, getCampaign(sByUser/ByIds), getWhitelistedUsers, getUserId, isCorrectAmounts, isAbleToWhitelistUser | apiv2 `/api/v2/airdrops*`; whitelist `POST /api/v2/airdrops/{id}/whitelist {walletAddress}` devolve `txHash` (v2-sdk.ts:290-316) → backend escreve na chain [derivado: resposta traz txHash] | sim (campaigns on em ambas) | programa de campanha com vault PDA + whitelist PDA (ou merkle distributor) | G |
| 21 | **Airdrop: claim do participante** | `/goal/my-cause/:id`, `/goal/follow-my/:id`, `/goal/new-referral/:id` (router:641-666) → `RepostMyCause.vue:149-177`, `FollowMyAccount.vue:148-175`, `NewReferralCampaign.vue:175-223` → `useCampaign.isClaimable/claim/getCampaign` → `Campaigns.claim` [medido] | polygon/amoy | Campaigns.claim, isClaimable, hasClaimed | apiv2 (detalhe/participantes) | sim | idem #20 | G |
| 22 | **PRO Rewards: claim** | `/dashboard/my-pro-rewards` → `ProTopPanel.vue` / `ProBottomPanel.vue` (exigem `selectedBlockchain === 'polygon'`, 116-144; seletor de erro `0xe450d38c` em 166) → `useRewards.ts` (claim/claimAll 41-88, leituras 98-174, `'polygon'` em 13 linhas) → `parsers/Rewards.ts` + `RewardsAbi.json` [medido] | polygon/amoy (0x3E41… / 0xd923…) | Rewards.claim, claimAll, getAllClaimableRequests, getClaimRequests, getSingleClaimRequest, getTotalPendingAmount, isClaimable, getConfig | apiv2 `/api/v2/rewards/*` (resumos); quem cria os claim requests on-chain não aparece no defi [suposição: backend] | sim | programa de claims | G |
| 23 | **Indicação (referral): claim** | `MyReferralsCard` (HomeRightBlock → DashboardHome; ProMidPanel) → `ModalClaimReward.vue:316-326` → `rewardsStore.fetchReferralClaim` → `POST /api/v2/rewards/referral/claim {wallet_address, indicated, causes}` (rewardsStore.ts:127) [medido] | endereço do `connectedAddress` | — | apiv2 paga [suposição] | sim | só formato de endereço no front; backend paga | P (front) |
| 24 | **Embaixador** | `/dashboard/my-referrals` e `/dashboard/ambassador` → `AmbassadorDashboardView.vue:88` → `ambassadorStore.ts`: `POST /api/v2/ambassadors/claim` → `{txHash}` (125-135), `PATCH /api/v2/ambassadors/recipient-address` (145-150); `PayoutAddressCard.vue:36,47` aceita só `/^0x[0-9a-fA-F]{40}$/` [medido] | EVM (pago pelo backend) | — | apiv2 `/api/v2/ambassadors/*` | sim (seed demo via `VITE_AMBASSADOR_DEMO_SEED`) | validar base58; backend paga em SPL | P (front) |
| 25 | **StablePool (aba DeFi / staking)** | `MyWalletTabs.vue:23,43` (`FEATURES.stablePool`) → `DefiTab.vue` (approve 161, depósito 155, `'polygon'` em 13 linhas), `LockedPositionsModal.vue`, `MyAssetsSlider.vue` → `useStablePool.ts` (deposit/redeem/forceWithdraw/estimateUserRewards/getDepositPositions; approve 350; fee 367; tokens USDT/USDC/PHLD 303-309) → `parsers/StablePool.ts` + `StablePoolAbi.json` [medido] | polygon mainnet (0x95A8…) | StablePool.deposit, redeem, forceWithdraw, estimateUserRewards, getDepositPositions | não | só mainnet [derivado §flags] | programa de staking + vaults SPL | G |
| 26 | **Lending WBTC/WXRP/WETH ↔ USDC** | `MyWalletTabs.vue:31,46` (`FEATURES.lending && selectedBlockchain === 'polygon'`) → `LendingProtocol.vue` + modais (CollateralModal, LiquidationCurrent/Modal, …) → `useLending.ts` (3 pools 26-70; envio 117, 199-202; fee 482-487) → `parsers/WBTCLanding.ts` + `WBTCLanding.json` (deposit, withdraw(Shares), addCollateral, removeCollateral, borrow, repay, liquidate + ~40 views incl. `getWBTCPrice`) [medido]. Preço vem do oráculo do próprio contrato (parser expõe getOracleFeeds/getOracleMode, mas o front só usa getWBTCPrice) [medido grep] | polygon/amoy (3 pools por rede) | WBTCLanding.* | não | mainnet e amoy [derivado §flags] | sem equivalente direto; Kamino/MarginFi/Save ou programa próprio + Pyth; ativos embrulhados diferem | G |
| 27 | **Onramp (comprar cripto)** | `ButtonGroup.vue:125` → `OnramperBuyModal.vue:13-72` → `GET /api/onramper/sign?walletAddress=0x…` (services/onramperSign.ts:3-16) → nginx → `127.0.0.1:3001/sign` (nginx.conf.template:159-165) → `scripts/onramper-sign.mjs` (HMAC de `networkWallets=bsc:0x…,ethereum:0x…,polygon:0x…`) → iframe `buy.onramper.com?…&onlyCryptoNetworks=<chain>` [medido] | bsc, ethereum, polygon (config/onramper.ts:10) | Onramper widget | não | só mainnet e chave `pk_` (config/onramper.ts:5-6) | `networkWallets=solana:<base58>` [suposição: Onramper suporta Solana] | P |
| 28 | **Troca de rede** | `BalanceCard.vue`/`TopSelector.vue` → watcher `selectedBlockchain` (WalletStore.ts:1964-2011) → `switchNetwork` (1937-1952) → MetaMask/WC `wallet_switchEthereumChain` (metamask.ts:45-70, walletconnect.ts:272-279; `utils/addEthereumChain.ts`); `router.afterEach` força volta a `'polygon'` (router/index.ts:757-763) [medido] | todas | — | não | sim | sem conceito de chainId; remover | P |
| 29 | **Causas / GiveBack / Suporte** | `MyCausesDetailView.vue:259` exibe `cause.walletAddress` (somente leitura); `createSupportTicketV2` envia `walletAddress` (v2-sdk.ts:1242) [medido] | — | — | apiv2 | sim | formato de endereço no backend | P |
| 30 | **Cancelar tx pendentes** | `WalletStore.cancelPendingTransactions` (1792-1856, gas fixo 1500 gwei) — sem chamador [medido grep] | EVM | 0-value self-tx | — | **morto** | n/a | — |
| 31 | **Phil Ads** | rotas comentadas (router/index.ts:203-249) [medido] | — | — | — | **morto** | n/a | — |

Fora do escopo EVM, mas presente: **Endless** (ed25519/base58, FA tokens USDT/USDC, SliSwap) em todos os fluxos genéricos acima [medido: endless.ts, endless/AssetsMetadata.json].

---

## (b) Contratos e endereços por rede

### b.1 Contratos do app (preset em `src/config/chain.ts:51-130`, sobrescrevíveis por `VITE_*` em 264-279) [medido]

| Chave | Polygon mainnet (137) | Amoy (80002) | ABI / onde codifica | Funções efetivamente usadas pelo front |
|---|---|---|---|---|
| paymentProcessor | **sem preset**, obrigatório via `VITE_PAYMENT_CONTRACT_ADDRESS` (chain.ts:458-463); prod v2 = `0xf7540C2A4b751F9D9FE8FCf2f902606295e51D9A` (.env.example:86); históricos `0xB1d5…9FBB`, `0xE65a…D6E9` (chain.ts:136-140) | sem preset | `polygon/PaymentsProcessorAbi.json` via `parsers/Payments.ts:2,59` | ver #15-17 (40 nomes de função no parser) |
| balanceProxy | `0xcDB351B06dE5E664D2F39625386958ea1Ba0E909` | `0x987dFCaB822a25B59c5718DBDf3f08E256Fe7435` | `EVM/balancesProxy.json` via `parsers/BalanceProxy.ts` | balancesOf |
| swapIntermediate | `0xFA46C2e68febbebdB45998389Cb5CE823Fe2A6FD` | null | `polygon/Swap.json` via `parsers/Swap.ts` | getPriceFromPair (+ eventos em SwapHistoryModal) |
| campaigns | `0xea5838b57DEd6FcDA656d5Aa0F88C31B7b477840` | `0x0fBd6b2378E508FE33D8a0c343176DbFf5ABb4Fc` | `polygon/CampaignsAbi.json` via `parsers/Campaigns.ts:2` | 16 funções (#20-21) |
| rewards | `0x3E4144Fc80d18AC54B5A6e080005964896730F8B` | `0xd9231c8e68e2c5d094351696a9b5736a98c82250` | `polygon/RewardsAbi.json` | 8 funções (#22) |
| stablePool | `0x95A8399f7cF8d4007D491b2F4822DA89b19c0de8` | null | `polygon/StablePoolAbi.json` | 5 funções (#25) |
| lendingWbtcUsdc | `0xef1e01c027285592C480ce4BB525cf9be3671CdA` | `0x08E97707C40df6Db6DDB8B548129E880f35dd30D` | `polygon/WBTCLanding.json` | #26 |
| lendingWxrpUsdc | `0x5d20e1e4CD2CC19FFA6BbDA0c407E2e40ec9805B` | `0x9D81673370f49432ae1fE2c7B916C7AA7D7b90f1` | idem | #26 |
| lendingWethUsdc | `0x333c4CF3A3c51c53D493DdD61b781F7b15Ae6449` | `0xE84EF5D3F960072Da37d5DFa021A113e0CDb38e4` | idem | #26 |
| phlPoolUniversalRouter | `0x8B844f885672f333Bc0042cB669255f93a4C1E6b` | `0xc206cE777F0D34ad4185fa812f6bd5A9919F59F3` | ABI inline PhlPool.ts:15-17 | execute |
| phlPoolQuoter | `0xE62f48b78D76A897E517497be4B944669Bd84516` | `0xca891BAA515ebeC7a3594f4258b77291D0832Ca9` | inline PhlPool.ts:24-26 | quoteExactInputSingle |
| phlPoolHook | `0xCfF2FB5c4f6503375a82F987169fEcc240fCE0C0` | null (pool sem hook, fee 1%: chain.ts:129) | inline PhlPool.ts:28-35 | 6 views |
| permit2 | `0x000000000022D473030F116dDEE9F6B43aC78BA3` (ambas) | idem | inline PhlPool.ts:19-22 | approve, allowance |
| radioSubscription | `0x7502643FC8954b327c21FFD265D50f9795324552` | `0x62D873D5eEc47516801a4dA8F936642406d5e4a0` | inline useRadioSubscription.ts:36-44 | subscribe |
| 1inch referrer (não é contrato) | `0x095cf7d8EFdb9A120c356d1db97a8657A34D5bD9` | '' (chain.ts:512-514) | — | parâmetro de URL |

### b.2 Tokens (chain.ts:79-88, 118-127, 390-399) [medido]

| Símbolo | Polygon mainnet | Amoy | Decimais |
|---|---|---|---|
| PHL | `0x24c80D7F032Bc8D308F10d59e20d5a65b90b7334` | `0xf4DfAB9deE031db1d6351273d5098Cd1c13CB443` | 18 |
| PHLD | `0xA091A65640c4120399e49CB62177786DABbEC864` | null | 18 |
| USDC | `0x2791Bca1f2de4661ED88A30C99A7a9449Aa84174` — **USDC.e bridged** (docs/wallet-divergence-and-cmc-price-unification.md:59; o web usa o USDC nativo `0x3c49…3359`) | `0xb755153306bd61e2fb301fb725c9ec8c7409855c` | 6 |
| LUSDC (USDC do lending) | null (usa USDC) | `0x79556F14c3470d658EAC4Ca14BcdABA9a7a908DA` | 6 |
| USDT | `0xc2132D05D31c914a87C6611C10748AEb04B58e8F` | `0x343C9BD905B589F022B0592aDFbd84B1891BA9a2` | 6 |
| WBTC | `0x1BFD67037B42Cf73acF2047067bd4F2C47D9BfD6` | `0x029Bb207B09554492bebF5Eb373A970c32072D51` | 8 |
| WETH | `0x7ceB23fD6bC0adD59E62ac25578270cFf1b9f619` | `0x2715639f3c9cbA713dd70F91491d4a379F07028f` | 18 |
| WXRP | `0x66bBB2b243Bda6997dd934b4C814A23D6AbE64f9` | `0xa626718aDE3897e14B80fB53D42C3892a30C9b29` | 18 |
| POL (nativo) | — | — | 18 (chain.ts:408-412) |

Endereços de testnet "conhecidos" rejeitados em build mainnet: `0x619b…1ab0`, `0x41E9…7582`, `0x06c6…9105` (PHL SALE), `0x8369…ED32` (USDT SALE), `0xC0c6…CDcf` (chain.ts:237-243) [medido].

### b.3 Endereços hardcoded fora de chain.ts [medido]

| Onde | Rede | Endereço | Uso |
|---|---|---|---|
| ethereum.ts:41 | Ethereum | `0x48cdf79f52159b61998F3583810e79eF120f7a80` | balanceProxy |
| bsc/bsc.ts | BSC | `0xc1398e7d4256b698269F39b4F289056737cD0D96` | balanceProxy |
| bsctestnet/bsctestnet.ts:6 | BSC testnet | `0xe0Ab079eC5C1bed4d7512e96808C6fc5FC043D91` | balanceProxy |
| sepolia/sepolia.ts:6-7 | Sepolia | `0xcDB351B0…E909` (mesmo endereço do proxy Polygon mainnet) e `wbtcLanding 0xf7D98DA7…7FAd` | proxy / sem uso [derivado: grep 0 usos de `wbtcLanding`] |
| EVM/ethereum/AssetsMetadata.json | Ethereum | USDT `0xdAC17F…1ec7`, BNB `0xb8c774…dd52` | ativos |
| EVM/sepolia/AssetsMetadata.json | Sepolia | USDC `0x0260…fC3C`; WBTC/WXRP/WETH **todos** `0x5956…2A3f` | ativos (mesmo endereço p/ 3 tokens) |
| oneInch.ts:59 | todas | `0xEeee…EEeE` | sentinela de nativo |
| solana/AssetsMetadata.json | Solana | wSOL `So11111111111111111111111111111111111111112` | único SPL; **não há PHL SPL** |
| endless/AssetsMetadata.json | Endless | USDT FA `USDTnzE4…kpM9`; testnet USDT `USDH437B…oa1s`, USDC `8iSN2eUj…9WZw` | ativos |
| WalletStore.ts:1593-1601 | Endless | pools SliSwap `6ayE94ve…jBp5` / `Gqa7FddA…Q89L` | preço EDS |

### b.4 ABIs [medido]

10 arquivos JSON: `EVM/balancesProxy.json`, `EVM/ethereum/ERC20Abi.json`, `EVM/ethereum/campaignsAbi.json` (**0 importadores**), `EVM/polygon/CampaignsAbi.json`, `ERC1155XAbi.json`, `PaymentsProcessorAbi.json` (2485 linhas), `RewardsAbi.json`, `StablePoolAbi.json`, `Swap.json`, `WBTCLanding.json`. ABIs inline: RadioSubscription (useRadioSubscription.ts:36-44), UniversalRouter/Permit2/V4Quoter/Hook (PhlPool.ts:15-35), `balanceOf` (ethereum.ts:45-49). Todos codificam via `ethers.Interface.encodeFunctionData`; **não há seletor concatenado à mão**; os bytes montados manualmente são só os comandos/ações do Universal Router (`0x10`, `0x06`, `0x0c`, `0x0f`, PhlPool.ts:3-6, 74-78, 120-121) e a detecção de seletor por prefixo (`0x095ea7b3` ethereum.ts:557; `0xe450d38c` ProBottomPanel.vue:166).

---

## (c) Serviços externos

| Serviço | Onde | Como é chamado | Segredo/chave | Equivalente Solana |
|---|---|---|---|---|
| RPC Polygon mainnet | chain.ts:54-60 (publicnode, drpc, polygon-rpc, ankr, llamarpc) + `VITE_POLYGON_RPC_URL` (QuickNode) na frente (364-373) | `CustomProviderJsonRpc` com failover e cache 60 s (ethereum.ts:76-98; EVM/ethereum/Provider.ts); históricos usam só `RPC_URL[0]` sem failover (Swap/Staking/LendingHistory) [medido] | URL com token no env | Helius/Triton/QuickNode Solana |
| RPC Amoy | chain.ts:93-96 | idem | — | devnet |
| RPC Ethereum/BSC/Sepolia/BSC testnet | metadata.json (llamarpc, bsc-dataseed, rpc.sepolia.org, data-seed-prebsc) + overrides QuickNode (WalletStore.ts:293-317) | idem | `VITE_*_RPC_URL/WSS_URL` | sai do escopo |
| RPC Solana | metadata.json: `api.mainnet-beta`/`devnet`/`testnet.solana.com` | `new Connection(nodes[0].url)` sem failover, health check `getVersion` a cada chamada (solana.ts:40-52) [medido] | — | RPC dedicado obrigatório [suposição: endpoint público tem rate-limit baixo] |
| RPC Endless | `rpc.endless.link/v1`, `rpc-test.endless.link/v1` (endless.ts:47-48, 344-345, 428, 545, 639) | SDK Endless | — | — |
| Bitcoin/Counterparty/Aspire | metadata.json: `nodes.blockvault.ai`, `138.68.49.69`, `http://rpc:rpc@164.90.152.209:4000`, `https://rpc:rpc@classic-api.tokenscan.io:4001/14001` | **não usados** (filtrados: WalletStore.ts:55, 276-277, 486) — credenciais `rpc:rpc` no bundle [medido] | — | remover |
| Etherscan v2 | `/api/explorer` (nginx.conf.template:136-149; vite.config.ts:163-170) com fallback direto (ethereum.ts:142, 152-165) | histórico #12 | `ETHERSCAN_API_KEY` server-side; `VITE_ETHERSCAN_API_KEY` vai no bundle [medido] | `getSignaturesForAddress` / Helius |
| Polygonscan (links) | `EXPLORER_URL` (chain.ts:381-388), utils/blockExplorer.ts:3-38 | links "View on Polygonscan" | — | Solscan/explorer.solana.com (já em blockExplorer.ts:9-11) |
| 1inch v6 | `/api/swap/*` → api.1inch.dev (nginx:106-122) | #9 | `ONE_INCH_API_KEY` server-side | Jupiter |
| Onramper | buy.onramper.com + `/api/onramper/sign` → `127.0.0.1:3001` (scripts/onramper-sign.mjs) | #27 | `VITE_ONRAMPER_API_KEY` (pk_), `ONRAMPER_SECRET_KEY` server-side | idem com rede solana |
| WalletConnect | `@walletconnect/ethereum-provider` (walletconnect.ts:40-53) | #3 | `VITE_WALLETCONNECT_PROJECT_ID` | WC solana namespace / wallet adapter |
| MetaMask SDK | `@metamask/sdk` (metamask.ts:9) | #3 | — | Phantom |
| Phantom (`window.solana`) | WalletStore.ts:1315-1336 | assina Solana quando provider = Metamask | — | já é Solana |
| CoinGecko | WalletStore.ts:1585-1688 (POL/ETH/BNB/SOL) | preço fiat | — | manter (SOL) |
| SliSwap | WalletStore.ts:1593-1640 | preço EDS | — | — |
| CoinMarketCap (via apiv2) | cryptoPricesStore.ts:59 → `/api/v2/wallets/tokens/prices`; ícones `s2.coinmarketcap.com` | valuation | backend | manter |
| Metaplex Token Metadata | solana.ts:23-25 (umi) | metadata SPL | — | já é Solana |
| Oráculos | dentro dos contratos de lending (getOracleFeeds/getOracleMode/getWBTCPrice no parser WBTCLanding) | leitura via eth_call | — | Pyth/Switchboard |
| Indexador | **nenhum** no defi; usa Etherscan + `getLogs` direto [medido: grep sem host de indexador] | — | — | indexador próprio ou Helius |
| `verifyRpcChain` | main.ts:62 → utils/verifyRpcChain.ts (`eth_chainId` no boot, alerta Sentry) | boot | — | `getGenesisHash` |
| BSCScan | `VITE_BSCSCAN_API_KEY` declarada (env.d.ts:16, .env.example:177) e **sem uso em src** [medido grep] | — | — | remover |

---

## (d) Pontos transversais (com contagem)

Contagem por `grep -rnE` em `src/**/*.{ts,vue}`, excluindo `*.spec.ts`, `*DemoSeed*`, `client/sdk.gen.ts`, `client/types.gen.ts`, `types/client.d.ts` [medido; a regex é a contagem, não uma análise semântica]:

| Ponto | Ocorrências | Arquivos | Nota |
|---|---|---|---|
| literal `'polygon'` / `"polygon"` | **142** | 32 | inclui os já sabidos (useRadioSubscription.ts:123,152,199; usePayments.ts:266; useStablePool.ts:350; chain.ts:177) e mais: useCampaign.ts (23), useStablePool.ts (19), useRewards.ts (13), DefiTab.vue (13), router/index.ts:761-762, WalletStore.ts:54,258,1562,1568 [medido] |
| `connectedAddress` | 312 | 59 | endereço único assumido EVM em vários pontos [medido] |
| `selectedBlockchain` | 107 | 32 | [medido] |
| import de `ethers` | 46 | 40 | [medido] |
| conversão de unidades (`parseUnits`/`formatUnits`/`toDecimalFromBig`/`*Ether`) | 123 | 27 | decimais EVM; SPL usa `decimals` do mint [derivado] |
| rótulos/termos EVM (`POL`, `MATIC`, `gwei`, `ERC-20`, `ERC20`, `BEP-20`) | 109 | 34 | inclui tipo de ativo `'ERC20'` no SQLite [medido] |
| `CHAIN_ID`/`CHAIN_NAME` | 52 | 16 | [medido] |
| approve/allowance (`allowance(`, `approveEncoded(`, `approvedEncoded(`, `sentApprove(`, `calculateFeeToApprove(`) | 53 | 17 | modelo approve+transferFrom; em SPL vira delegate ou transferência direta [derivado] |
| `MaxUint256` (approve infinito) | 8 | 4 | usePayments.ts:104-110, useRadioSubscription.ts:62,150,158, PaymentView.vue:184,468, useIsPayment.ts:146 [medido] |
| `callEncodedViewFunction(` | 31 | 9 | ver armadilha da ordem de args (§0) |
| `sendTransaction(`/`sendRawTransaction(` | 27 | 13 | |
| `buildTransaction(` | 23 | 13 | |
| `suggestedFee(` | 16 | 11 | banda Polygon 800–5000 gwei (polygon.ts:8-12) |
| `waitForTransaction(` | 10 | 8 | |
| `CONTRACTS.*` | 18 | 11 | |
| explorer/polygonscan | 29 | 14 | |
| validação de endereço EVM (regex `0x…{40}`, `isAddress(`, `isEvmAddress(`, `getAddress(`) | 14 | 10 | + `EVM_CHAINS` em utils/address.ts:3-12; `PayoutAddressCard.vue:36`; `config/onramper.ts:8`; `scripts/onramper-sign.mjs` |
| keystore/unlock (`Password.value`, `unlockWallet`, `fromEncryptedJson`) | 48 | 9 | |

Outros transversais [medido salvo indicação]:
- **Gate on-chain na navegação:** rotas `requiresPayment` leem o PaymentProcessor a cada navegação fora do cache de 60 s (router/index.ts:746-752; useIsPayment.ts).
- **Polling:** auto-refresh de saldos a cada 5 s com piso de 10 s por chain (WalletStore.ts:163-176).
- **Nonce tracker** em memória (WalletStore.ts:62-121) e tx legada `type: 0` com `gasPrice` (ethereum.ts:665-675).
- **`window.ethereum`** tipado globalmente (env.d.ts:98-100); `vite-plugin-node-polyfills` (vite.config.ts:97).
- **Schema SQLite** (migrations/1746438710969-migrations.ts + 1783641600000-add-secret-kind.ts): tabelas `Assets, Balance, Blockchain, EncryptedWallet, Metadata, Nodes, Transactions, TxHashEntity, Wallet`. Campos com semântica EVM/BTC: `Wallet.nonce/path/pubkey/scriptpubkey/scriptpubkey_asm`, `Blockchain.chainId/derivation/joinUtxos`, `Assets.type` (ERC20/ERC1155/MainCurrency/SPL/FA), `Assets.tokenId`, `EncryptedWallet.encrypted` (keystore JSON ethers) + `secretKind` [medido: entities/*.entity.ts]. O mesmo keystore é gravado **uma vez por chain** (WalletStore.ts:663-675) [medido].
- **Capacitor:** criptografia do SQLite ligada (capacitor.config.ts:9,18); `iosKeychainPrefix: 'angular-sqlite-app-starter'` (sobra de template) [medido]. Nenhum plugin nativo de chain [medido: package.json].
- **CI/Docker:** ~45 variáveis `VITE_*` de chain/contrato/flag, duplicadas com sufixo `_DEV` [medido: grep em .github/workflows e Dockerfile].

---

## (e) Código morto ou sem efeito

| Item | Evidência |
|---|---|
| `hdwallet.ts:224-342` — 14 wrappers Solana (ensureAssociatedTokenAccount, buildCreateAtaAndTransfer, getTokenAccountsByOwner, getPrioritizationFee, buildComputeBudget, requestAirdrop, getTokenMetadataJson, wrapSol, unwrapSol, closeEmptyTokenAccount, simulateEncodedDetailed, signMessage, resolveAta, getProgramAccountsLite) | 0 chamadas fora de `src/services/{hdwallet,blockchains}` [medido grep] |
| Também sem chamador em hdwallet.ts: `getUnconfirmedHistoryTx` (47), `getMetadata` (69), `getUri` (79), `confirmedNonce` (112), `cancelPendingTransaction` (119), `createAssociatedTokenAccount` (171), `addNetwork` (211) | [medido grep] |
| `WalletStore.cancelPendingTransactions` (1792-1856) e `swapExactUSDTForPHLEncode` (1782-1790) | só definidos/exportados [medido grep] |
| `EVM/ethereum/campaignsAbi.json` | 0 importadores; o vivo é `EVM/polygon/CampaignsAbi.json` (Campaigns.ts:2) [medido] |
| `EVM/erc20.ts` | 0 importadores [medido] |
| `ERC1155X` parser/ABI + caminhos ERC1155 em ethereum.ts | nenhum `AssetsMetadata` tem tipo ERC1155/ERC1155X [derivado: listagem jq dos 5 arquivos EVM] |
| `MetadataApi` (ethereum/metadataApi.ts) | alcançável só via `getMetadata`, sem chamador [derivado] |
| `sepolia.ts:7` `wbtcLanding` | 0 usos [medido] |
| Entradas bitcoin/counterparty/aspire/asp do metadata.json (com `rpc:rpc@`) | filtradas (WalletStore.ts:55, 276-277, 486) [medido] |
| `VITE_BSCSCAN_API_KEY` | declarada, sem uso [medido] |
| Rotas Phil Ads | comentadas (router/index.ts:203-249) [medido] |
| `MyReferralsView.vue` | não roteada (`my-referrals` aponta para AmbassadorDashboardView, router:125-127) [medido] |
| Funções de `usePayments` sem consumidor fora do próprio arquivo: unlinkWallet(For), usePromoCode, paySelfFor, isPaymentDue, getWalletUsers, getUserOfferStatus, isPromoCodeUsedBy, getPaymentTokens, getPaymentTokenInfo, getBillingConfig, getAnnualPlan, isMyWallet | [medido grep; podem ser usadas internamente em usePayments.ts — não verifiquei] |
| Funções admin do lending no parser (setAdmin, setCaps, setConfig, setOracleDirect, setOracleRatio, pause/unpause, init, accrue) | não aparecem nas chamadas de useLending/componentes [medido grep `WBTCLanding\.`] |
| `WalletChangeModal` (Radio) | UI declara "Nothing is sent to a wallet" (WalletChangeModal.vue:22) [medido] |

---

## (f) Backend NestJS (`philcoin-phl/backend`)

**O phil-defi não usa este backend.** Grep no defi (src, docs, nginx, vite, workflows) por host `phillwallet`/`ideasoft` e pelas rotas do Nest (`generate-challenge`, `block-pointer`, `/on-ramp`, `token/balances`, `transactions/history|pending`, `staking/add-address|history`, `is-jwt-valid`) = 0 ocorrências [medido]. O defi fala com apiv2 (API Gateway `*.execute-api.us-east-1.amazonaws.com`, .env.example:2-3), BFF phil-web e philradio-api [medido]. Host do Nest: `phillwallet-backend.sre.ideasoft.io` (helm-values.yaml) [medido] — pelo nome e pelo login por assinatura + push token, é o backend do app mobile [suposição].

O que ele faz com chain (origin/develop `04c7fd0`) [medido salvo indicação]:

| Módulo | Evidência | Função |
|---|---|---|
| auth | auth.controller.ts:28-45; auth.service.ts:214 `ethers.verifyMessage` | login por desafio assinado por endereços EVM + deviceId/pushToken |
| blockchain | blockchain.service.ts:16-59; constants.ts `Chain {ETH,BNB,POL,OPT,ARB}` | `JsonRpcProvider` por chain, `eth_getBlockReceipts`, receipts, `getCode` |
| indexer + jobs | jobs.service.ts:58-70 (runIndexerLoop p/ ETH, BNB, OPT, ARB, POL), 85-97 (processor); indexer.service.ts:36-157 (block pointer por chain) | indexador próprio por bloco |
| filter | filter.service.ts:113-235 | filtra transfers ERC20, nativas, approve para `STABLE_POOL`, chamadas ao `SWAP_CONTRACT`, só para endereços na tabela wallet |
| transactions | transactions-processor.service.ts (646 linhas), controller `GET history`, `POST pending` | histórico/pendentes |
| token/balance/coingecko | token.controller.ts (`add`, `balances`, `info`, `price`); token/constants.ts (17 endereços, chains ETH/ARB/OPT/POL/BNB; PHL comentado na BNB, 162-165) | saldos e preços |
| on-ramp | on-ramp.controller.ts `POST /on-ramp`, guards/onramper.guard.ts | webhook Onramper |
| web-staking | web-staking.controller.ts `GET staking/add-address`, `GET staking/history` | rastreia carteiras do staking web |
| notification | firebase-admin (package.json) | push de transações [derivado: módulo + dep] |
| endereços | common/constants.ts:52-69 — `STABLE_POOL` mainnet `0xb739e3f4…6e95` (**≠ do StablePool do defi `0x95A8…0de8`**), `SWAP_CONTRACT 0x1111111254…0a65`, `USDC_POLYGON 0xea63…9129`, `USDT_POLYGON 0x8f57…ee78`, `PHIL_COIN_STABLE 0x2ccf…9224` (iguais em testnet e mainnet, exceto STABLE_POOL) | [medido]; o backend aponta para outro StablePool [derivado] |
| **feat/btc** (`31b66c7`) | `git diff --stat develop...feat/btc`: 23 arquivos, +1230/−17, novo `src/modules/bitcoin/` (indexer 262, processor 250, rpc 77, filter 67) + wallet.service +117 | indexador/processador Bitcoin |

Para a migração: se o mobile sai do escopo, este backend (5 indexadores EVM + BTC) não tem consumidor no defi [derivado das duas medições acima]. A parte de backend que importa para o defi é a **apiv2** (airdrops/whitelist com `txHash`, rewards/referral claim, ambassadors claim, radio checkout/status, prices) — que **não está neste repo** e não foi inventariada [medido: rotas no defi; código da apiv2 não lido].
