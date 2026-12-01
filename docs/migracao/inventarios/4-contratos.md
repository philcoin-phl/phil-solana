# Inventário de contratos EVM da Philcoin para a migração Solana

Data da leitura: 2026-11-23. Repositórios lidos sem alterar nada. Não houve deploy nem transação. As leituras on-chain foram só `cast call`/`cast code`/`cast storage` contra `https://polygon-bor-rpc.publicnode.com`, o RPC que o próprio repo usa em `phil-contracts/script/transfer-nft-to-jerry.sh:6`.

**Marcas de procedência:**
- **[medido]**: arquivo:linha, broadcast lido com `jq`, ou resposta on-chain obtida nesta sessão.
- **[derivado]**: raciocínio meu sobre algo medido, com a regra dita.
- **[externo]**: conhecimento de Solana/EVM que não vem do repo.
- **[suposição]**: hipótese a confirmar.

**Branches lidas em `phil-contracts`:**
- `origin/main` (dddb6f0, 2026-03-04): só `src/mocks/TestnetPriceFeed.sol`, `src/nft/OwnershipCertificate.sol`, `src/shares/UnitSale.sol` e `src/shares/UnitSaleV2.sol` [medido: `git ls-tree origin/main`].
- `origin/feat/dynamic-phl-reward` (75b4c5f, 2026-04-02): o mesmo que main, mais `src/shares/MembershipSale.sol` [medido].
- HEAD local `feat/radio-subscription` (d1121cb): contém dynamic-phl-reward (`merge-base --is-ancestor` = sim) e acrescenta `src/sale/PHLSale.sol` (commit fbf3340) [medido].
- **Working tree sujo.** Vários contratos que estão em produção nunca foram commitados em branch nenhuma: `src/pool/*`, `src/nft/MembershipCertificate.sol`, `src/ambassador/*`, `src/givet/*`, `src/shares/MembershipSaleTest.sol` (`git log --all -- <path>` vazio) [medido]. O fetch do remoto falhou (`github-philcoin` não resolve), então "origin/*" é o último estado buscado localmente [medido].
- `src/staking` e `src/libraries` só contêm `.gitkeep` (commit ea2ebe9, "module structure"). **Não existe contrato de staking** [medido].

---

## (a) Tabela mestre

Legenda de status:
- **LIVE**: endereço em mainnet, em uso ou com estado relevante.
- **ÓRFÃO**: em mainnet, mas sem uso.
- **TESTNET**: só Amoy/Sepolia/BSC-testnet.
- **NÃO-DEPLOYADO**: fonte existe, sem endereço.
- **SEM FONTE**: endereço em uso, sem código nos repos.

Esforço: P = dias, M = 1–3 semanas, G = mais de 3 semanas [derivado: tamanho mais acoplamento externo mais estado a migrar].

| # | Contrato | Arquivo (linhas) | Tipo | Upgrade | Admin (tipo) | Endereço(s) e fonte | Status | Solana sugerido | Esforço |
|---|---|---|---|---|---|---|---|---|---|
| 1 | **PHL (PHILCOIN)** | **sem fonte em nenhum repo** (bytecode de 14.141 chars hex) [medido] | token ERC-20 | imutável: slot EIP-1967 = 0 [medido] | owner e `DEFAULT_ADMIN_ROLE` = `0x1eFE3E18…5Cde`, EOA (codesize 0) [medido] | Polygon `0x24c80D7F…7334` (HANDOFF.md:67; on-chain) | LIVE | SPL Token ou Token-2022 sem extensões, mais migração de holders | **G** |
| 2 | MembershipSale | `phil-contracts/src/shares/MembershipSale.sol` (622, working tree) | venda de assinatura/associação + KYC + referral + escrow | UUPS (ERC1967Proxy) [medido] | owner = KMS `0x28f7…61A8` [medido on-chain] | Polygon proxy `0xB4b75276…1DFb`, impl `0x39431a0e…e610` (`broadcast/DeployMainnet.s.sol/137/run-latest.json`; RUNBOOK.md:10) | LIVE | programa Anchor novo | **G** |
| 3 | MembershipCertificate | `src/nft/MembershipCertificate.sol` (133, **não versionado**) | NFT ERC-721 com trava de transferência | UUPS | owner = KMS [medido] | Polygon proxy `0x66f04733…f2d5`, impl `0x2c1f5e0a…b7de` (mesmo broadcast) | LIVE | Metaplex Core + plugin Freeze/PermanentFreeze, ou Token-2022 | M |
| 4 | MembershipSaleTest + Cert de teste | `src/shares/MembershipSaleTest.sol` (23, não versionado) | cópia de teste em mainnet | UUPS | KMS | Polygon proxies `0x5fc7a7b9…cef5` (sale) e `0x465eeee4…63eb` (cert) (`broadcast/DeployMainnetTest.s.sol/137`) | ÓRFÃO (34 ids de teste) | aposentar | — |
| 5 | Mocks de prod-test | `SealedMockPriceFeed` e `SealedMockERC20` "USDM" (fonte não localizada em `src/`) | mock em mainnet | imutável | KMS | Polygon `0xb7551533…855c`, `0xb9ab1149…927d` (`broadcast/DeployProdTestMocks.s.sol/137`) | ÓRFÃO: removido do sale por `CloseProdTestSlot` [medido] | aposentar | — |
| 6 | **PHLSale** | `src/sale/PHLSale.sol` (165, commit fbf3340) | venda OTC de PHL com cotação assinada EIP-712 | imutável | owner = KMS. `quoteSigner` = `0x784764e2…d8d5`, EOA [medido] | Polygon `0x4957EEDC…8242` (`broadcast/DeployPHLSaleMainnet.s.sol/137`) | LIVE (956.947 PHL em estoque) | Anchor pequeno com verificação ed25519 | P–M |
| 7 | **PHLSizedFeeHook** | `src/pool/PHLSizedFeeHook.sol` (243, **não versionado**) | hook Uniswap v4 (fee dinâmica na venda, mínimo, cap diário por carteira) | imutável (CREATE2), Ownable2Step | owner = KMS [medido] | Polygon `0xCfF2FB5c…E0C0` (`broadcast/DeployPHLSizedFeePool.s.sol/137`; HANDOFF.md:69). Pool ID `0xd3d066d7…f574` (HANDOFF.md:70) | LIVE | **sem equivalente direto**: Token-2022 Transfer Hook ou AMM próprio | **G** |
| 8 | PHLMinSwapHook | `src/pool/PHLMinSwapHook.sol` (83, não versionado) | hook v4 (mínimo por swap) | imutável | — | só dry-run 137: `0x2e99a8c0…e040`, codesize 0 on-chain [medido] | NÃO-DEPLOYADO | aposentar | — |
| 9 | V4Quoter (compat) | periferia Uniswap (não é código Philcoin) | quoter | imutável | sem owner | Polygon `0xE62f48b7…4516` (`broadcast/DeployPHLCompatibleQuoter.s.sol/137`) | LIVE (front `phlPoolQuoter`) | aposentar (quote do AMM escolhido / Jupiter) | — |
| 10 | **RadioSubscription** | `phil-contracts-radio/src/radio/RadioSubscription.sol` (512, b8358f3) | assinatura recorrente em USDT (pull + keeper) | UUPS | **proxy live**: owner = KMS, keeper = KMS [medido] | Polygon **live** `0x7502643F…4552` (impl `0x381f43d2…`), usado pelo front (`phil-defi-radio-sub/src/config/chain.ts:77`, commit e28fa55 "point … at the live radio contract"), `userCount=1` [medido] | LIVE | Anchor + delegate SPL | M–G |
| 10b | RadioSubscription (versão antiga) | `phil-contracts/src/radio/RadioSubscription.sol` (464, não versionado) | idem | UUPS | owner = `0xc421EB…8Ca6`, keeper = KMS [medido] | Polygon `0xa110363e…184e` (`phil-contracts-radio/broadcast/DeployRadioSubscription.s.sol/137/run-latest.json`), `userCount=0` | ÓRFÃO | aposentar | — |
| 11 | **PaymentProcessor v2** | `payment-processor/contracts/libraries/PaymentProcessorLibrary.sol` (1.219) + `Proxy.sol` (55) | assinatura PRO (pull multi-token, ofertas, promo, multi-wallet) | proxy por seletor (`setImplementation`), Ownable | owner = `0xc421EB…8Ca6`, EOA [medido] | Polygon `0xf7540C2A…1D9A` (`philsocial-app/.env.prod:26`; `phil-defi-radio-sub/.env.example:86`), 106 usuários [medido] | LIVE | Anchor + delegate SPL, fundido com o #10 | **G** |
| 11b | PaymentProcessor v1 | versão anterior (provável `rewards-contracts/payment-processor`, 1.077) [suposição] | idem | proxy por seletor | owner = `0xB8BB42f4…A961`, EOA [medido] | Polygon `0xB1d56960…9FBB` (`phil-defi-onramper-v2/src/config/chain.ts:137`), 27 usuários [medido] | legado (já migrado para v2 por `batchImport`?) [suposição] | aposentar | — |
| 11c | PaymentProcessor "dev em mainnet" | idem v2 | idem | idem | owner = `0xc421…` | Polygon `0xE65a51Fe…D6E9` (`philsocial-app/.env.dev:27`), 33 usuários [medido] | ÓRFÃO/dev | aposentar | — |
| 12 | **Rewards** (RewardsLibrary V1 + V2.1) | `rewards-contracts/rewards/contracts/libraries/RewardsLibrary.sol` (465) + `RewardsLibraryV2.sol` (181) + `Proxy.sol` (55) | distribuição de recompensas (split usuário/caridade/dev) | proxy por seletor | owner = manager = `0xc421EB…8Ca6`, EOA (`UpgradeToV21.s.sol:14`; on-chain) | Polygon proxy `0x3E4144Fc…0F8B` (Readme.md:33; `rewards-server` env). Impl V2.1 `0xd4f90651…eDad` (`broadcast/UpgradeToV21.s.sol/137`) | LIVE | plain SPL transfers ou Anchor mínimo | P |
| 13 | **AirdropCampaign** | `rewards-contracts/airdrop-campaigns/contracts/libraries/AirdropCampaignLibrary.sol` (409) + Proxy | campanhas de airdrop com escrow | proxy por seletor | proxy owner = KMS. Admin da lib = `0x6c36729D…909a`, EOA [medido] | Polygon `0xea5838b5…7840` (airdrop-campaigns/Readme.md:33), `lastId=1168`, **1.486.051 PHL em custódia** [medido] | LIVE | Anchor (PDA por campanha) ou merkle distributor | M |
| 14 | Landing (lending WBTC/WETH/XRP–USDC.e) | `rewards-contracts/wbtc-lending/contracts/libraries/LandingLibrary.sol` (1.491) + Proxy | lending (supply/borrow/liquidate) | proxy por seletor | admin = `0xB8BB42f4…A961`, EOA [medido] | Polygon WBTC `0xef1e01c0…1CdA`, WETH `0x5d20e1e4…805B`, XRP `0x333c4CF3…6449` (`deployments_polygon_prod_*.json`). Teste `0x66614bC7…4da6` | LIVE mas **vazio**: `getTotals` = 0/0/0 nos três de prod [medido] | aposentar (Kamino/MarginFi se o produto continuar) [externo] | P |
| 15 | PHLGiveSwapLocked (+ base abstrata PHLGiveSwap) | `give-swap-contracts/src/PHLGiveSwapLocked.sol` (63) + `PHLGiveSwap.sol` (270) | migração PHL→GIVE (descarte de PHL + posição travada) | imutável, AccessControl | admin = KMS (`broadcast/DeployMainnetDemo.s.sol/137` args) | Polygon v3 `0x9dAb3A9C…27E3` (HANDOFF.md:95). v2 `0x2AEE251f…1EeA` e v1 `0xD9F91C2D…BAc2` pausados [medido] | LIVE (demo com PHL real), `paused=false`, nonce 5 | reavaliar (ver §e) | M |
| 16 | LockedGiveReceipt (lGIVE-D) | `give-swap-contracts/src/LockedGiveReceipt.sol` (121) | recibo ERC-20 soulbound com posições | imutável | admin = KMS | Polygon `0xECEeeC85…5318` (HANDOFF.md:96), supply 210,6716 [medido] | LIVE | Token-2022 NonTransferable + conta de posição | P |
| 17 | GiveClaim | `give-swap-contracts/src/GiveClaim.sol` (129) | merkle claim com unlock por folha | imutável, root mutável | admin/sweepTo = KMS (args do broadcast) | **BSC 56** `0xD2E02F11…0E04` (`broadcast/DeployGiveClaim.s.sol/56`; HANDOFF.md:128) | LIVE (demo, TGIVE) | merkle distributor (Jito/Saber) [externo] | P |
| 18 | MockGive "TGIVE" | `give-swap-contracts` (mock) | token de demo | imutável | KMS | BSC `0x2C1f5E0A…B7De` (HANDOFF.md:127; broadcast 56 sem receipt) | demo | aposentar | — |
| 19 | AgreementRegistry | `give-swap-contracts/src/AgreementRegistry.sol` (40) | registro de aceite assinado (EIP-191) | imutável, sem admin | — | Polygon `0xa2A4250D…7518` (HANDOFF.md:11; codesize 1.820) | LIVE | Anchor mínimo (PDA por carteira) ou Memo | P |
| 20 | TermsOfUseRegistry | `give-swap-contracts/src/TermsOfUseRegistry.sol` (44, não versionado) | idem, mudam só os nomes | imutável | — | Polygon `0x009d5316…9f47` (`broadcast/DeployTermsOfUseRegistry.s.sol/137`) | LIVE | mesmo programa do #19 | P |
| 21 | PHLD | **sem fonte** | token (no `AssetsMetadata` da Polygon) | ? | owner = `0x31eb169E…b18E`, EOA com delegação EIP-7702 (`0xef0100…`) [medido] | Polygon `0xA091A656…C864` (`phil-defi-onramper-v2/src/config/chain.ts:81`) | LIVE? | investigar | ? |
| 22 | stablePool | **sem fonte** | pool (15.200 bytes) | ? | owner = `0x31eb169E…` | Polygon `0x95A8399f…0de8` (chain.ts:69) | LIVE? | investigar | ? |
| 23 | swapIntermediate (par AMM legado) | **sem fonte** | AMM legado | ? | owner = `0x31eb169E…` | Polygon `0xFA46C2e6…A6FD` (chain.ts:66) | legado | aposentar | — |
| 24 | BalanceProxy | **sem fonte** (só ABI `EVM/balancesProxy.json`) | multicall de leitura | sem owner | — | Polygon `0xcDB351B0…E909`, BSC `0xc1398e7d…0D96`, ETH `0x48cdf79f…7a80` (`phil-defi-ambassador/src/services/blockchains/*`) | LIVE (só leitura) | aposentar: `getMultipleAccounts` / `getTokenAccountsByOwner` [externo] | P |
| 25 | UnitSale | `src/shares/UnitSale.sol` (597, main) | venda de "units" (Founders) | UUPS | — | só Sepolia/Amoy (broadcast `DeploySepoliaAll`, `UpgradeUnitSale`) | TESTNET | Anchor (se o produto for lançado) | G |
| 26 | UnitSaleV2 | `src/shares/UnitSaleV2.sol` (862, working tree; 767 em HEAD) | idem + KYC assinado, fee, bônus | UUPS | — | Amoy proxy `0x1fabf4a5…83d1`, Sepolia `0xf947a474…cebf` (`DeployFoundersV2`) | TESTNET | idem | G |
| 27 | OwnershipCertificate | `src/nft/OwnershipCertificate.sol` (157, main) | NFT de units com trava | UUPS | — | Amoy `0xd8aaa0f2…23ea`, Sepolia `0x09e9a7e4…6035` (`DeployFoundersV2`) | TESTNET | Metaplex Core | M |
| 28 | AmbassadorVault | `src/ambassador/AmbassadorVault.sol` (163, não versionado) | cofre de comissões (crédito/claim) | imutável, AccessControl | — | nenhum broadcast. `ambassador-payout-treasury.patch:118` remove `AMBASSADOR_VAULT_ADDRESS=0x000…0` | NÃO-DEPLOYADO (substituído por payout da tesouraria) | aposentar | — |
| 29 | GivetFoundingPartner | `src/givet/GivetFoundingPartner.sol` (124, não versionado) | coleção ERC-721 de 25 NFTs | imutável, Ownable | — | só Amoy `0xd3ecaa52…1f09` (`broadcast/DeployGivet.s.sol/80002`) | TESTNET | Metaplex Core collection, sem programa | P |

**Contagem [derivado da tabela]:**
- **29 entradas.** 23 têm endereço em mainnet: Polygon 137, mais GiveClaim e TGIVE na BSC 56. As outras 6 são só testnet ou não deployadas.
- Das 23 em mainnet, **14 são LIVE com lógica Philcoin**: 1, 2, 3, 6, 7, 10, 11, 12, 13, 14, 15, 16, 17, 19+20.
- **4 são endereços sem fonte** em nenhum repo: PHL, PHLD, stablePool, swapIntermediate. BalanceProxy também não tem fonte, mas só faz leitura.
- **Ethereum:** só aparece BalanceProxy, que é de leitura. Os `AssetsMetadata.json` de BSC e ETH não têm PHL nem GIVE [medido].

**Outros endereços de testnet**, de `broadcast/*/80002|11155111`: UnitSaleV2 e OwnershipCertificate em várias gerações, MembershipSale/Cert Amoy `0x4e0e1a63…`/`0x8aaa0e42…` e `0xe6d66da6…`/`0x22616469…`, Radio Amoy `0x62d873d5…`, PHLSale Amoy `0xc0c6243e…`, Rewards Amoy `0xd9231c8e…`, give-swap Amoy/tBSC. Todos aposentam sem migração [derivado: testnet não tem estado de valor].

---

## (b) Funções de escrita × chamador

O chamador sai do modificador lido no fonte [medido] mais o papel que o broadcast ou o front atribui ao endereço [medido/derivado]. "Front" = carteira do usuário via dApp. "Backend" = hot wallet do servidor. "KMS" = `0x28f7…61A8`, AWS KMS `alias/philcoin-deployer` (`give-swap-contracts/HANDOFF.md:488`).

### PHL token (sem fonte; seletores extraídos do bytecode com `cast selectors`) [medido]
- `transfer`, `transferFrom`, `approve`, `permit` (EIP-2612; `DOMAIN_SEPARATOR`, `nonces`, `eip712Domain`): usuário.
- `burn(uint256)`: o próprio holder (o seletor existe; a regra de acesso não é lida no bytecode). Segundo `give-swap-contracts/PLAN.md:14-19`, `burnFrom` exige `BURNER_ROLE` [medido no doc].
- `mint(address,uint256)` com `MINTER_ROLE` e `cap()` = 5e27, igual a `totalSupply` [medido]. Na prática **não dá para emitir mais nada** [derivado: supply = cap].
- `grantRole`/`revokeRole`/`renounceRole` e `transferOwnership`/`acceptOwnership` (Ownable2Step): admin `0x1eFE3E18…`.
- **Não existem:** `pause`, `blacklist`, taxa/fee-on-transfer, proxy. `paused()` reverte e o slot EIP-1967 está vazio [medido].
- KMS, give-swap v1 e v3 não têm role nenhuma no PHL [medido: `hasRole`].

### MembershipSale (proxy `0xB4b7…`) — `src/shares/MembershipSale.sol`
- **Usuário (front):** `purchaseMembership`:112, `purchaseMembershipOnChainKyc`:125, `upgradeMembership`:140 (payable, Chainlink, escrow), `selfRefund`:241.
- **owner = KMS:**
  - KYC e mint: `approveKYC`:198, `approveAndMint`:208, `rejectKYC`:220, `mintCertificate`:229, `refund`:237, `setKycApproved`:248, `batchSetKycApproved`:254, `incrementKycRejection`:264.
  - Configuração: `setTreasury`, `add/removePaymentToken`, `setFeeRecipient`, `setProcessFeeUsd`, `setRewardToken`, `setTierReward`, `setTierDuration`:280-311.
  - Saques: `emergencyWithdrawETH/Token`:319-326. Mais `upgradeToAndCall` (UUPS).
- **Fonte divergente:** a impl em mainnet tem `setTierDuration`, `isActiveMembership` e `membershipExpiresAt` (só existem no working tree), mas **não tem** `mintCertificate(uint256,uint256)` nem `mintCertificate(uint256)`, que estão no working tree e em HEAD [medido: busca de seletor no bytecode]. **Nenhuma versão do repo bate exatamente com o que está deployado** [derivado].
- **Configuração em mainnet** (calldata decodificado de `DeployMainnet.s.sol/137`) [medido]:
  - Tokens de pagamento: USDC nativo `0x3c49…`, USDT `0xc213…` e POL nativo com feed `0xab594600…1e20`.
  - Rewards por tier: 50, 125 e 250 PHL.
  - Duração por tier: 1, 2 e 3 anos.
  - Fee de processamento: 5e6.
- **Conflito:** o deploy chamou `setRewardToken(PHL)`, mas on-chain hoje `rewardToken = 0x0` [medido], o que bate com o RUNBOOK (`script/prod-test/RUNBOOK.md`, "rewards via rewards-server").

### MembershipCertificate (proxy `0x66f0…`)
- `mint`:53 e `burn`:74: só o MembershipSale.
- `setMembershipSale`:80, `setTransferLockDuration`:86 e upgrade: owner (KMS).
- Transferência pelo holder, bloqueada até `transferUnlockTime` (`_update`:91-105) [medido].

### PHLSale (`0x4957…`) — `src/sale/PHLSale.sol`
- **Usuário (front):** `buy(usdtAmount, priceE18, deadline, nonce, signature)`:85.
  - A cotação é assinada fora da cadeia pelo backend (`quoteSigner`), em EIP-712 `QUOTE_TYPEHASH`.
  - O contrato faz `transferFrom` de USDT para a tesouraria e `transfer` de PHL do estoque.
- **owner (KMS):** `setQuoteSigner`, `setTreasury`, `setMinPriceE18`, `setMaxUsdtPerTx`, `pause`/`unpause`, `withdrawPHL`, `recoverToken` (:120-158).
- Tesouraria = `0x78A37da1…b1F2` = **Gnosis Safe 1.5.0, 2 de 3** (`getOwners`, `getThreshold` = 2) [medido].

### PHLSizedFeeHook (`0xCfF2…`) — `src/pool/PHLSizedFeeHook.sol`
- **PoolManager v4** (em todo swap, via usuário → UniversalRouter): callbacks `beforeInitialize`, `beforeSwap` e `afterSwap` (:99-114).
  - Quem vende é identificado pelo `msgSender()` de um router confiável. Router não confiável que seja contrato reverte (:235-239).
- **owner (KMS):** `setTrustedRouter`:80, `setCapExpiry`:90, `setFeeCurve`:118, `setLimits`:122. Operado à mão por `script/pool/ManagePHLV4FeeCurve.sh`.
- **Estado atual** [medido on-chain]:
  - Fee: buy 1%, sell floor 25%, sell at cap 35%. **Diverge do HANDOFF.md:84-86** (35%/45%).
  - Venda mínima: 1.000 PHL. Cap: 10.000 PHL.
  - `capExpiresAt` = 2026-09-02 21:30:18 UTC, ou seja, **o cap já expirou** [derivado: data passada].
- Routers confiáveis no deploy: UniversalRouter `0x1095692A…` e `0x8B844f88…` (args do broadcast).

### RadioSubscription (live `0x7502…`) — `phil-contracts-radio/src/radio/RadioSubscription.sol`
- **Usuário (front, aprova USDT):** `subscribe`, `changeSubscription(For)`, `cancel(For)`, `resume(For)`, `paySelf(For)` (:139-214).
- **owner (KMS):** `subscribeFreeFor`, `setPrices`, `setPeriods`, `setReceivers`, `setKeeper`, `setFreeByUUID`, `setUserFreeStatus`, `pause`/`unpause` (:147, :274-326).
- **keeper (KMS):** `processPayments(uint256[])`:268, que puxa USDT da carteira do assinante via allowance.
- Split: carteira executiva e de desenvolvimento, as duas = Safe `0x78A3…`, com 1000 bps [medido: calldata do initialize].

### PaymentProcessor v2 (`0xf754…`) — `payment-processor/contracts/libraries/PaymentProcessorLibrary.sol`
- **Usuário (app/front):** `register`:489, `registerWithPlan`:479, `setPaymentToken`:582, `changeSubscription`:603, `approveWalletLink`/`revokeWalletLink`/`linkWalletToUUID`/`setPrimaryWallet`/`unlinkWallet`:629-679, `cancel`:713, `resume`:723, `paySelf`:733, `usePromoCode`:838.
- **admin = backend `0xc421…`** (`if (msg.sender != s._admin) revert`):
  - Configuração: `updateConfig`:311, `setCircuitBreaker`:343, `addPaymentToken`:367, `setPaymentTokenStatus`:373.
  - Gratuidade: `setFreeByUUID`/`setFreeByWallets`/`setUserFreeStatus`.
  - Migração: `batchImport`/`finalizeImport`:417-460.
  - Ofertas: `setAnnualPlan`:594, `createDateOffer`/`createPromoCodeOffer`/`setOfferStatus`:759-821.
  - Cobrança: **`processPayments`/`processPaymentsByIds`**:890-912. O preço do token volátil (`perUserAmount`) **vem do admin**, não de oráculo; a lib não importa Chainlink [medido].
- **Proxy owner** (`setImplementation`): `0xc421…`.
- Tokens aceitos: USDT, PHL, USDC.e e PAI `0x2856Bf5C…` [medido: `getPaymentTokens`].

### Rewards (`0x3E41…`) — RewardsLibrary e V2
- **manager = backend `0xc421…`:** `requestClaim`, `requestCustomClaim`, `cancelClaim`, `claimSingleInstant`, `createTicketAndClaim` (V2.1, zero-persistence, seletor `0x866f4ea5` registrado pelo broadcast 137), `updateConfig`.
- **Usuário:** `claim(requestId)`, `claimAll()` (V1).
- Os fundos **não ficam no contrato**: ele faz `transferFrom(manager → usuário/caridade/feeReceiver)` (`RewardsLibrary.sol:193-220`; `V2.sol:161-168`). O manager guarda 495.159 PHL e o contrato só 4 PHL [medido].

### AirdropCampaign (`0xea58…`)
- **Qualquer um:**
  - `proposeCampaign`:65, que deposita `total` PHL no contrato.
  - `claim`:171 (whitelist).
  - `addToWhitelist`:191, **sem checagem de chamador** em :191-215 [medido]. Qualquer um inscreve qualquer endereço dentro da janela da campanha.
  - O laço sobre `_whitelistAddresses` (:205-210) é O(n) [medido].
- **admin da lib:** `approveCampaign`:93, `updateAdmin`:55.
- **admin ou dono da campanha:** `updateCampaignAmounts`/`EndDate`, `pause`/`unpause`, `deleteCampaign` (:104-149).

### Landing (lending)
- **Usuário:** `deposit`, `withdraw(Shares)`, `addCollateral`, `removeCollateral`, `borrow`, `repay`, `liquidate`, `accrue` (:237-421).
- **admin `0xB8BB…`:** `setAdmin`, `pause`/`unpause`, `setOracleDirect`/`Ratio`, `setConfig`, `setCaps` (:165-218).
- Usa Chainlink.
- **Front com rótulos trocados:** `lendingWxrpUsdc` = `0x5d20…`, mas esse mercado usa o feed `0xF9680D99…`, que é o mesmo do JSON "weth". `lendingWethUsdc` = `0x333c…`, que é o mercado do JSON "wxrp" [medido em `chain.ts:72-73` contra `getOracleFeeds`].

### give-swap (Polygon v3)
- **PHLGiveSwapLocked**
  - Usuário: `swap(amount)` e `swap(amount, destChainId)`:123-129. O PHL vai para `0xdEaD` (`disposalMode=2`, HANDOFF.md:105) e um recibo é mintado.
  - DEFAULT_ADMIN (KMS): `setDestChainSupport`, `setDefaultDestChain`, `setDailySwapLimit`, `setSwapCooldown`, `unpause`, `recoverStuckTokens`.
  - OPERATOR: `pause`.
- **LockedGiveReceipt:** `mint` só com `MINTER_ROLE` (o swap). Usuário: `burn(index)` depois do `unlockAt`.
- **GiveClaim (BSC):** `claim(...)` por qualquer um, sempre pagando a `account`. Admin (KMS): `setMerkleRoot`, `sweep` (com `sweepTo` imutável).
- **Agreement/TermsOfUseRegistry:** `record(hash, sig)`, uma vez por carteira, chamado pelo usuário.

### Não-deployados ou testnet (resumo)
- **UnitSale/V2:** usuário compra (`purchaseUnits*`, `selfRefund`). owner aprova KYC, mint, refund e config. O KYC é assinado pelo backend (ECDSA `KYC_APPROVAL_TYPEHASH`, :535).
- **AmbassadorVault:** OPERATOR faz `creditBatch`, `debit`, `openClaims`, `claimFor`, `pause`. O embaixador chama `claim`. O admin faz `unpause`, `withdrawSurplus`, `recoverToken`.
- **Givet:** owner faz `mint`, `mintAll`, `setImages`, `setBaseURI`.

---

## (c) Estado on-chain a migrar

Contagens [medido on-chain 2026-11-23]. Necessidade de migração [derivado do storage].

| Contrato | O que está on-chain | Migrar? |
|---|---|---|
| **PHL** | supply 5.000.000.000 (= cap). Saldos de todos os holders (não enumerados aqui) | **Sim.** Snapshot e re-emissão ou ponte, cuidando dos saldos presos em contratos (linhas abaixo) |
| PHL custodiado em contratos/carteiras da casa | AirdropCampaign 1.486.051 · PHLSale 956.947 · manager de rewards `0xc421` 495.159 · KMS 12.934 · `0xdEaD` 540,67 | Sim. Decidir o destino de cada um antes do snapshot; o que está em `0xdEaD` fica de fora |
| Liquidez Uniswap v4 PHL/USDT | posições NFT 132296–132299 do KMS, ~600 mil PHL e ~999 USDT em 2026-08-18 (HANDOFF.md:104-117) | Sim. Desfazer as posições e semear o novo pool na Solana |
| MembershipSale | `nextMembershipId=5`. Escrow USDT/USDC/POL = 0. Mappings `memberships`, `activeMembership`, `referrerOf`, `isKycApproved`/`kycApprovedAt`/`kycRejectionCount`, `rewardReceived`, expiração por tier | Sim, pouco volume: ~4 memberships [derivado: ids 1..4]. Exportar com expiração, referrers e KYC |
| MembershipCertificate | tokens 2, 3 e 4 com dono. Os ids 0 e 1 revertem em `ownerOf` [medido]. Cada token tem `tier`, `purchaseTimestamp` e `transferUnlockTime` | Sim: re-mint de 3 NFTs com a mesma trava |
| PaymentProcessor v2 | 106 usuários, cada um com UUID externo, carteiras ligadas, plano, último pagamento, flags e estado de oferta/promo. Saldo PHL = 0 | **Sim.** Exportar (`getUserById`) e **cada usuário precisa re-autorizar** (novo delegate SPL) [derivado: allowance EVM não é portável] |
| PaymentProcessor v1 / dev | 27 e 33 usuários | Só se não estiverem já no v2 [suposição: v1 → v2 por `batchImport`, CONTRACT_LOGIC.md:249] |
| Radio live | `userCount=1` | Sim, trivial |
| Rewards | V1 guardava `ClaimRequest` pendentes (contagem não medida). V2.1 não persiste nada | Liquidar ou cancelar as requests pendentes do V1 antes do corte |
| AirdropCampaign | 1.168 campanhas, 1,486 M PHL em escrow, whitelists e flags de `hasClaimed` | Sim, ou encerrar: devolver o escrow ao dono de cada campanha e recriar só as ativas |
| Landing | 3 mercados de prod com 0/0/0. O de teste tem 320 de supply e 190 de borrow em tokens de teste | Não: aposentar |
| PHLSizedFeeHook | só configuração (curva, limites, routers, `_soldToday`) | Não: reconfigurar no destino |
| give-swap v3 | 5 posições (`swapNonce=5`), lGIVE 210,6716, 210,6716 PHL descartados. GiveClaim BSC com 500 TGIVE e root | Depende da decisão em §e. É demo, então provavelmente não |
| Agreement/TermsOfUse | uma assinatura por carteira (contagem não medida) | Opcional: as assinaturas EIP-191 continuam verificáveis off-chain como prova histórica [derivado] |
| PHLSale | estoque de 956.947 PHL e `usedNonce` | Só o estoque (via `withdrawPHL`); nonces não |

---

## (d) Mapa de repos (fonte da verdade × cópia)

| Repo | O que é | Veredito |
|---|---|---|
| `phil-contracts` (HEAD `feat/radio-subscription`, **working tree sujo**) | Foundry. Fonte de MembershipSale/Cert, PHLSale, hooks v4, AmbassadorVault, Givet, UnitSale/V2 e OwnershipCertificate. Tem todos os broadcasts de Membership, PHLSale e pool | **Fonte da verdade** para membership, venda e pool. Ressalva: hook, MembershipCertificate e MembershipSaleTest **não estão commitados**, e a impl de MembershipSale em mainnet **não bate com nenhuma revisão do repo** [medido] |
| `phil-contracts-radio` | **git worktree do mesmo repo** (`git worktree list`), branch `feat/radio-subscription-contract` | **Fonte da verdade do RadioSubscription**: 512 linhas com `subscribeFreeFor`/`*For`, que batem com os seletores da impl live `0x381f…` [medido]. A cópia em `phil-contracts/src/radio` (464 linhas) é a versão antiga, que corresponde ao proxy órfão `0xa110…` |
| `phil-contracts/.worktrees/phl-market-ops` | worktree da branch `feat/phl-market-ops` (monitor/executor) | Sem contratos novos |
| `payment-processor` (ape/Python, HEAD `77e2757` "update annual plan") | PaymentProcessor v2 | **Fonte da verdade do PP v2** [derivado: `getAnnualPlan` e `getLastAltAmount` respondem em `0xf754…` e não existem na versão de rewards-contracts] |
| `rewards-contracts/payment-processor` | cópia antiga do PP (1.077 linhas) | **Antecessor/duplicata**. Provável fonte do v1 `0xB1d5…` [suposição] |
| `rewards-contracts/rewards` | Rewards V1/V2.1 (ape mais Foundry, com broadcast 137) | **Fonte da verdade do Rewards** |
| `rewards-contracts/airdrop-campaigns` | AirdropCampaign | **Fonte da verdade** (único lugar) |
| `rewards-contracts/wbtc-lending` | Landing (lending) | Fonte da verdade (único lugar); produto sem uso |
| `give-swap-contracts` | PHL→GIVE (v3), GiveClaim, registries | **Fonte da verdade** do give-swap. `README.md` e `PLAN.md` estão **obsoletos**: citam `PHLBurnSwap.sol`, que não existe mais, e HANDOFF.md:3-4 manda ignorá-los. `TermsOfUseRegistry.sol` está untracked mas deployado |
| `givet-nft` | sem git. `images/` (25), `pin_images_response.json`, `metadata/` vazio | **Assets** da coleção Givet, não é contrato |
| PHL, PHLD, stablePool, swapIntermediate, BalanceProxy | — | **Nenhum repo tem a fonte** [medido: varredura de `*.sol` em `~/Projects/Phil`]. Para o PHL, a referência é o PolygonScan, se estiver verificado lá [suposição] |

---

## (e) Dependências externas e equivalente Solana

### Dependências por contrato [medido: imports]

| Dependência | Onde |
|---|---|
| OpenZeppelin 5.x (ERC20/721, AccessControl, Ownable2Step, Pausable, ReentrancyGuard(Transient), UUPS, SafeERC20, ECDSA, EIP712, MerkleProof) | todos os contratos Foundry e as libs ape |
| Chainlink `AggregatorV3Interface` | MembershipSale (USDC/USDT/POL, `MAX_PRICE_AGE` de 24 h), UnitSale/V2, Landing |
| Uniswap v4 (PoolManager `0x67366782…`, UniversalRouter, Permit2 `0x000000000022D473…`, PositionManager `0x1Ec2eBf4…`) mais `@openzeppelin/uniswap-hooks` | PHLSizedFeeHook, PHLMinSwapHook, scripts de seed |
| Uniswap v3 NFPM `0xC36442b4…` | `SeedPHLUSDTPool` (pool v3 anterior) |
| EIP-712 | PHLSale (quote), UnitSaleV2 (KYC) |
| EIP-2612 | token PHL (`permit`) |
| EIP-191 | Agreement/TermsOfUseRegistry |
| AWS KMS (secp256k1) como signer | todos os deploys e operações de admin |
| Gnosis Safe 1.5.0, 2 de 3 | tesouraria `0x78A3…` |

### O que não tem equivalente direto na Solana [externo, salvo indicação]

1. **Allowance ilimitado e pull de assinatura.** Afeta PaymentProcessor, Radio e Rewards.
   - SPL tem **um delegate por token account**, com valor fixo. PP e Radio cobram ambos em USDT da mesma carteira: dois programas não podem ser delegate da mesma ATA ao mesmo tempo.
   - Proposta: **fundir PP e Radio num programa de assinatura único**, com uma PDA como delegate, ou usar contas de depósito pré-pago.
   - O Rewards puxa do manager via `transferFrom`. Na Solana o próprio manager assina a transferência.
2. **Hooks do Uniswap v4.** Afeta PHLSizedFeeHook.
   - Nenhum AMM grande (Raydium, Orca, Meteora) aceita lógica arbitrária por swap.
   - Opções:
     - (a) Token-2022 **Transfer Hook** no PHL que reconhece o vault do pool como destino e aplica cap ou mínimo. Taxa variável por tamanho não sai pelo hook; precisa de Transfer Fee, que é fixa em bps.
     - (b) Meteora com fee dinâmica por volatilidade (não por carteira).
     - (c) AMM próprio.
   - Ponto positivo: na Solana o vendedor é o signer, então o problema do `msgSender()` do router desaparece.
3. **UUPS e gaps de storage.** Programas Anchor são atualizáveis pela upgrade authority (loader upgradeable). Mudança de layout pede contas versionadas ou `realloc`. Admin via Squads em vez de Safe.
4. **EIP-712 / EIP-191 / ECDSA.** Usar ed25519 com introspecção do Ed25519 program (sysvar Instructions). Nos registries a assinatura fica redundante, porque o signer da tx já é a carteira.
5. **EIP-2612 `permit`.** Desnecessário: não existe approve separado de transação.
6. **Chainlink.** Pyth, Switchboard ou Chainlink Data Feeds na Solana. Revalidar a regra de staleness.
7. **Pagamento nativo (POL `msg.value`).** Vira SOL em lamports.
8. **Reentrância.** O runtime limita a reentrância via CPI, mas a lógica de "checks-effects" continua necessária.
9. **Strings como chave.** Os `externalUserId` (UUID) do PP e do Radio viram hash de 32 bytes na seed da PDA (limite de 32 bytes por seed).
10. **Laços O(n) on-chain.** O whitelist do Airdrop e os batches de `processPayments` esbarram no limite de compute units. Paginar ou usar merkle.
11. **Soulbound.** LockedGiveReceipt e certificados com trava temporal:
    - Token-2022 **NonTransferable** é permanente.
    - Trava até uma data pede Metaplex Core com Freeze plugin (programa ou autoridade faz o thaw) ou um programa de escrow.
12. **AWS KMS como signer.** Hoje é secp256k1. Para chaves ed25519 da Solana, confirmar se o KMS da conta suporta Ed25519 [suposição]. Senão, admin via Squads com hardware wallets.

### Equivalente sugerido por item vivo [externo]

- **PHL:**
  - Mint SPL (ou Token-2022 sem extensão, para máxima compatibilidade com CEX e wallets), 18 → **9 decimais** (u64 não comporta 5e27 unidades de base com 18 casas) [derivado: 5e9 × 10¹⁸ > 2⁶⁴ ≈ 1,8e19].
  - Mintar 5B e revogar a mint authority.
  - Migração: snapshot mais merkle distributor, ou Wormhole NTT (burn/lock na Polygon e mint na Solana).
  - Burn por holder é nativo do SPL. Não existe `BURNER_ROLE`, e nem precisa.
- **MembershipSale e Certificate:** programa Anchor (escrow em PDA, KYC por flag em PDA, referral L1/L2 em 15% e 5% — `MembershipSale.sol:32-33` — e expiração por tier) mais Metaplex Core para o certificado.
- **PHLSale:** programa Anchor de cerca de 150 linhas, com verificação ed25519 da cotação, PDA por nonce e vault de estoque.
- **Pool PHL/USDT:** Raydium CPMM/CLMM, Orca Whirlpool ou Meteora DLMM, roteado por Jupiter. A proteção de venda vira Transfer Hook ou é abandonada.
- **PaymentProcessor e Radio:** um programa Anchor de assinatura com PDA delegate e keeper (o cron do backend), mais re-onboarding dos 106 + 1 usuários.
- **Rewards:** sem programa. O backend assina transferências split numa transação. Ou Anchor mínimo, se a auditoria on-chain do split for requisito.
- **AirdropCampaign:** Anchor com PDA por campanha e PDA de claim por (campanha, usuário), ou merkle distributor por campanha.
- **give-swap:** a migração PHL→GIVE é Polygon → BSC/ETH. Se a Philcoin for para a Solana, o PHL→GIVE ou acontece **antes**, ainda na Polygon, ou vira parte da migração PHL → Solana. GiveClaim e merkle viram merkle distributor; o recibo vira Token-2022 NonTransferable.
- **Registries:** um programa Anchor com PDA `[b"terms", wallet]` contendo hash e timestamp, ou Memo program.
- **Landing, mocks, órfãos, V4Quoter e BalanceProxy:** aposentar.
- **PHLD, stablePool e swapIntermediate:** levantar fonte e uso antes de decidir. O owner é uma EOA com delegação EIP-7702 [medido].

### Os 5 mais difíceis de portar [derivado: tamanho × acoplamento externo × estado]

1. **PHL token e liquidez:** holders, CEX, 18 → 9 decimais, sem fonte, ~3 M PHL presos em contratos da casa.
2. **PaymentProcessor v2:** 1.219 linhas, multi-token, ofertas e promo, multi-wallet, 106 usuários, e o modelo de allowance não é portável.
3. **PHLSizedFeeHook:** a lógica depende de hooks v4, sem análogo nos AMMs da Solana.
4. **MembershipSale e Certificate:** Chainlink, KYC, escrow, referral, NFT com trava, e fonte deployada sem revisão correspondente no git.
5. **RadioSubscription:** mesmo modelo de pull/keeper do PP, e tem de dividir delegate de USDT com o PP.

Em seguida vem o AirdropCampaign (1.168 campanhas e 1,49 M PHL em escrow, com laço O(n)).

---

### Alertas encontrados durante o inventário

- [medido] A fee atual do hook (1/25/35%) difere do HANDOFF (1/35/45%), e o cap de 10.000 PHL/dia **expirou** em 2026-09-02.
- [medido] Existem **dois** proxies de Radio em mainnet. O front usa `0x7502…`, que não está em nenhum broadcast. O broadcast aponta para `0xa110…`, que só aparece em testes de `philsocial-api`.
- [medido] Hook, MembershipCertificate, TermsOfUseRegistry, AmbassadorVault e Givet estão **fora do git**. A impl de MembershipSale em mainnet não corresponde a nenhuma revisão.
- [medido] Os proxies de Rewards e PP v2 têm como **owner a mesma hot wallet do backend** (`0xc421…`, EOA), que também guarda 495 mil PHL.
- [medido] `addToWhitelist` do AirdropCampaign não restringe o chamador.
- [medido] O front troca os rótulos dos mercados de lending WETH e XRP (`chain.ts:72-73`).
