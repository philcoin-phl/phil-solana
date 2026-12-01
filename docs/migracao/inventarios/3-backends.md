# Inventário de integração blockchain — backends de phil-web / phil-defi (EVM → Solana)

Data: 2026-11-23. Somente leitura, nenhum repo editado.

## Fontes e convenções

| prefixo | repo | ref lida |
|---|---|---|
| `api:` | philsocial-api | export `origin/develop` 5cdc4035 (`scratchpad/api/app/...`). Arquivos fora de `app/` (main.py, `.aws/`, `.github/`, `scripts/`, `ci/prod_schema.sql`, `.env.example`, `docs/`) lidos via `git archive 5cdc4035` do clone local `~/Projects/Phil/philsocial-api` para `scratchpad/api-extra/` |
| `rs:` | rewards-server | export `feat/gp-claims-endpoint` f6da1b1 (`scratchpad/rewards-server/app/...`). `.env.example`, `migrations/`, `.github/`, `Dockerfile` via `git archive f6da1b1` → `scratchpad/rs-extra/` |
| `bo:` | backoffice-api (Go) | **working tree** em `f11841d`, que é igual a `origin/main` (`git status` limpo, `HEAD == origin/main`) |

Marcas: **[medido]** = arquivo:linha lido nesta sessão; **[derivado]** = raciocínio meu sobre algo medido, dito na frase; **[suposição]** = não verificado.
Esforço Solana: **P** ≤ 2 dias (troca de lib/config), **M** de alguns dias a 1 semana (reescrever um serviço), **G** semanas ou depende de programa on-chain novo / redesenho.

Rotas: resolvidas com um script AST (`scratchpad/tools/routes.py`) sobre `main.py` + `include_router`, que gerou `scratchpad/api_routes.tsv` (559 rotas). Todo arquivo `routes.py` com decorator está alcançável a partir de `main.py` [medido: `comm` entre os dois conjuntos de arquivos ficou vazio]. Ou seja, "rota registrada" vale para todas as rotas citadas abaixo.

Flag `GIVET_POINTS` [medido `api: modules/points/deps.py:17-29`]:
- `require_givet_points`: 403 quando a flag está **off** (rotas `/points/*`, `points/routes.py:13-21`).
- `require_legacy_onchain`: 403 quando a flag está **on**. Aplicada em: `POST /rewards/referral(s)/claim` (`reward/referral/routes.py:24`), `POST /rewards/earnings/claim/quote` e `/claim` (`reward/earning/claim/settlement/routes.py:23,38`), `POST /rewards/social/create-ticket` e `/claim` (`reward/social/claim/routes.py:30,49`), e doação com `txHash` (`cause/donation/points/deps.py:41-55`, usada em `cause/donation/routes.py:50` e `community/cause/donation/routes.py:37`).
- Airdrop: sem `id` on-chain e com flag on → financiado em GP; sem `id` e flag off → 400 (`airdrop/funding/service.py:64-86`).
- **Nenhuma outra rota on-chain tem gate de flag** [medido por grep de `require_legacy_onchain|require_givet_points`]: sale, ads, verification, claim-payment, ambassador, subscriptions, founders, airdrop on-chain e wallets continuam ativos com GP ligado.

---

## (a) Fluxos de negócio ponta a ponta (endpoint → serviço → chain)

Rede padrão: `resolve_chain("polygon")` devolve `"amoy"` fora de `ENVIRONMENT == "prod"`, e `"ethereum"` nunca é remapeado [medido `api: modules/founder/kyc/chain_config.py:48-53`]. Logo **Ethereum é sempre mainnet, inclusive em dev** [derivado].

| # | Fluxo | Endpoint(s) / gatilho | Tipo | Arquivo:linha | Contrato.função | Rede | Ativo? | Equivalente Solana | Esf. |
|---|---|---|---|---|---|---|---|---|---|
| A1 | Cotação da venda PHL (preço assinado) | `POST /api/v2/sale/quote`, `GET /api/v2/sale/price` (sale/quote/routes.py:30,45) | assinatura EIP-712 | `api: modules/sale/quote/service.py:53-67` (`Account.sign_typed_data`), domínio `PHLSale` v1 + `chainId=SALE_CHAIN_ID` + `verifyingContract=SALE_CONTRACT_ADDRESS` (`sale/quote/constants.py:1-40`) | PHLSale (struct `Quote{buyer,usdtAmount,priceE18,deadline,nonce}`) | `SALE_CHAIN_ID` (env; `.env.example:68` = 80002) | sim, sem flag [medido] | assinatura ed25519 da cotação verificada no programa via instrução Ed25519 + introspecção do sysvar Instructions, ou backend co-assina a tx (partial sign). `priceE18`/escala 1e18 vira escala com ≤9 decimais | G (programa novo) |
| A2 | Pedido de compra cross-chain (paga USDT na Ethereum, recebe PHL na Polygon) | `POST /api/v2/sale/order`, `GET /api/v2/sale/order/{id}` (sale/order/routes.py:33,51) | persistência + validação | `api: modules/sale/order/service.py:28` (`is_address`), `:41-70` (preço CoinGecko→`price_e18`, `phl_amount` em wei); schema diz "buyer EVM wallet ... same across chains" (`sale/order/schemas.py:12`) | — | pay chain só `ethereum` (`sale/enums.py:4-5`, tipo PG `sale_pay_chain` só `'ethereum'`, prod_schema.sql:981-983) | sim | o casamento pagamento↔pedido usa **o mesmo endereço nas duas chains** (`find_matchable(transfer.sender,…)`, sale/webhook/service.py:81-85). Com Solana o comprador tem endereço Ethereum ≠ endereço Solana → precisa de campo de destino explícito (pubkey base58) no pedido | G |
| A3 | Confirmação de pagamento USDT + entrega de PHL | `POST /api/v2/sale/webhook/{chain}` (QuickNode, HMAC `QUICKNODE_SALE_WEBHOOK_TOKEN`, sale/webhook/deps.py:15-22) | webhook + verificação de pagamento + envio tx | `api: modules/sale/webhook/service.py:68-87` (`fetch_receipt` na Ethereum, `find_transfer_to(…USDT…, TREASURY_PAYMENT_ADDRESS)`), `:30-66` entrega `send_erc20_transfer` de PHL na Polygon, teto `MAX_DELIVERY_PHL_WEI=10**27` (webhook/constants.py) | USDT `Transfer` (Ethereum); PHL `transfer` (Polygon) | Ethereum mainnet (leitura) + Polygon/Amoy (escrita) | sim | entrega = SPL `transferChecked` + criar ATA do destino se não existir; webhook Helius/QuickNode Solana; recebimento USDT pode continuar na Ethereum | M |
| A4 | Recuperação de entregas travadas | monitor no `lifespan` (main.py:116), intervalo 60 s (`sale/recovery/constants.py:1`) | indexação + envio tx | `api: modules/sale/recovery/service.py:54-95` (`w3.eth.get_logs` Transfer do signer), `:107-108` (nonce `pending` vs `latest`), `:162` reenvio `send_erc20_transfer`; janela por `SALE_RECOVERY_POLYGON_BLOCK_SEC=2` + margem 5000 blocos | PHL `Transfer` | Polygon/Amoy | sim | `getSignaturesForAddress` do signer + `getTransaction`; não existe nonce, a idempotência vira "assinatura já confirmada?" + expiração de blockhash | M |
| A5 | Pagamento de anúncio (promoção) | `POST /api/v2/posts/{id}/promote`, `/causes/{id}/promote`, `/communities/{cid}/posts/{id}/promote`, `/communities/{cid}/causes/{id}/promote`; `GET /ads/payment/address`, `POST /ads/payment/quote` | verificação de pagamento por txHash | `api: modules/ad/service.py:87` → `modules/ad/payment/service.py:24-70` (usa `integrations/web3/transfer.py` `fetch_receipt`/`find_transfer_to`), destino `WALLET_PAYMENT_ADDRESS` (`ad/constants.py:12`); txHash validado `^0x[a-fA-F0-9]{64}$` (`ad/schemas.py:58`); `ads.payment_tx_hash` único | ERC-20 `Transfer` do token da cotação (tokens de `chain_config`) | `AdChain` só `polygon` (`ad/enums.py:33-34`) → Polygon/Amoy | sim, sem flag | `getTransaction(sig, finalized)` + diff de `pre/postTokenBalances` no ATA do tesouro (ou instrução `transferChecked` parseada) | M |
| A6 | Selo de verificação pago (US$) | `POST /api/v2/verification/payment`; `GET /verification/payment-info`, `/payment-methods` | verificação de pagamento por txHash | `api: modules/verification/service.py:128-175` (cópia própria de recibo/Transfer, `_fetch_receipt` :230), destino `KYC_PAYMENT_ADDRESS` (:148), tokens USDT/USDC, `SUPPORTED_CHAINS=("polygon","ethereum")` (:29) | ERC-20 `Transfer` | Polygon/Amoy ou Ethereum mainnet | sim | idem A5 | M |
| A7 | Pagamento de taxa do claim de rewards | `POST /api/v2/rewards/claim-payment/verify` (reward/claim/routes.py:13) | verificação de pagamento por txHash | `api: modules/reward/claim/payment_verification/service.py:129-160` (cópia própria; check de formato `len==66` em :34), destino `TREASURY_PAYMENT_ADDRESS` (:144) → tabela `claim_payments` | ERC-20 `Transfer` USDC/USDT | polygon/ethereum (:19) | sim, sem flag | idem A5 | M |
| A8 | Airdrop on-chain: criar/publicar/aprovar | `POST /airdrops` (com `id` = campaign id on-chain), `POST /airdrops/{id}/publish` (chave interna, airdrop/routes.py:171-180), `POST /airdrops/{id}/approve` (usuário), `POST /communities/{cid}/airdrops/{id}/approve` | envio tx + leitura RPC | `api: modules/airdrop/onchain/service.py:147-183` → `integrations/web3/client.py:125` `getCampaign`, `:138` `getUserId`, `:156` `approveCampaign`; signer = chave local `CAMPAIGN_ADMIN_PRIVATE_KEY` (client.py:40); grava `airdrops.approve_tx_hash` | AirdropCampaign (`integrations/web3/abi/AirdropCampaign.json`) | Polygon/Amoy (`campaign_address`: env em prod, hardcoded no Amoy, chain_config.py:28) | sim; GP-funded pula a chain (`airdrop/service.py:117-120`) | programa Anchor de campanha (PDA por campanha), `approve` como instrução assinada pelo admin; `uuid_to_bigint` vira seed de PDA | G |
| A9 | Airdrop on-chain: entrar na whitelist | `POST /airdrops/{id}/whitelist`, `POST /communities/{cid}/airdrops/{id}/whitelist` | envio tx + leitura | `api: modules/airdrop/onchain/service.py:78-145,185-195` → `client.py:147` `getWhitelistedUsers`, `:161` `addToWhitelist`; grava `airdrop_participants.wallet_address/tx_hash` | AirdropCampaign | Polygon/Amoy | sim (`funding == GP` pula, airdrop/service.py:238-240) | instrução `add_to_whitelist` criando PDA (campanha, usuário); custo de rent por participante | G |
| A10 | Confirmação de tx de airdrop | `POST /api/v2/airdrops/webhook` (QuickNode, HMAC `QUICKNODE_AIRDROP_WEBHOOK_TOKEN`, airdrop/webhook/deps.py:37) | webhook | `api: modules/airdrop/webhook/service.py:63-129` (`get_transaction_status`), tópicos `CampaignApproved`/`UserWhitelisted` (webhook/constants.py:9-11) | eventos AirdropCampaign | Polygon/Amoy | sim | webhook Helius filtrando o program id; eventos Anchor saem dos logs `Program data:` | M |
| A11 | Doação on-chain para causa | `POST /causes/{id}/donate` e `/communities/{cid}/causes/{id}/donate` com `txHash` | persistência de dado on-chain **sem verificação** | `api: modules/cause/donation/service.py:21-37` grava `amount`, `chain`, `tx_hash` direto, sem RPC [medido: nenhuma chamada web3 no arquivo]; schema `txHash` `^0x[a-fA-F0-9]{64}$` (`cause/schemas.py:107-113`) | — | `DonationChain` só `POLYGON` (`cause/domain.py:21-22`) | sim enquanto `GIVET_POINTS` off; com flag on → 403 (`require_legacy_onchain`) | se mantida: verificar `getTransaction` (A5). Com GP on já está desligada: provavelmente remover | P |
| A12 | Claim de recompensa de indicação | `POST /rewards/referral/claim` e `/rewards/referrals/claim` | serviço externo → envio tx | `api: modules/reward/referral/service.py:83` → `integrations/rewards_ticket/client.py:49-58` `POST {REWARDS_TICKETS_BASE_URL}/tickets/referrals` → `rs: routers/RewardsTickets.py:227-237` → `rs: services/TicketsServices.py:478-503` `createTicketAndClaim` | Rewards (proxy em `REWARDS_CONTRACT_ADDRESS`, default hardcoded `rs: services/rewardsabi.py:163`) | a do `RPC_URL` do rewards-server | sim, mas 403 com GP on | instrução do programa Rewards em Solana com split 50/40/10 on-chain (`rs: services/contract_config.py`) | G |
| A13 | Recompensa social (ticket com delay) | `POST /rewards/social/create-ticket` | serviço externo → envio tx | `api: modules/reward/social/service.py:120` → client.py:71-80 `POST /tickets` → `rs: RewardsTickets.py:90-106` → `TicketsServices.py:528-554` `requestCustomClaim` (background task :596) | Rewards | idem | sim, 403 com GP on | idem A12 | G |
| A14 | Recompensa mensal | `POST /rewards/social/claim` | serviço externo → envio tx + persistência | `api: modules/reward/social/claim/service.py:49,91` → `social/claim/payout/service.py:58-72` → client.py:93-135 `POST /tickets/monthly` → `rs: RewardsTickets.py:254-268` → `createTicketAndClaim`; grava `donations.tx_hash` e `verified_users.reward_tx_hash` (`social/claim/service.py:107`) e item Dynamo `CLAIM#<mês>` com `txHash` (`metrics/engagement/orm.py:45`) | Rewards | idem | sim, 403 com GP on | idem A12 | G |
| A15 | Claim de earnings (USD→PHL) | `POST /rewards/earnings/claim/quote`, `POST /rewards/earnings/claim`; `POST /rewards/earnings/internal/claims/{id}/settle` (chave interna) | serviço externo → envio tx | `api: modules/reward/earning/claim/settlement/service.py:142` → `social/claim/payout/service.py:167-183` `pay_earnings` → `/tickets/monthly`; settle valida txHash `^0x[a-f0-9]{64}$` (`earning/claim/settle/constants.py:3`) | Rewards | idem | quote/claim: 403 com GP on; settle: sem gate | idem A12 | G |
| A16 | **Ponte GP→PHL** | `POST /api/v2/points/claims`, `GET /points/claims/{id}` | serviço externo → envio tx | `api: modules/points/claim/service.py:83-130` (KYC, carteira do usuário, saldo GP) → `submit/service.py:38` `pay_claim` → client.py:177-227 `POST /claims` (timeout 90 s, sem retry, valida txHash :224) → `rs: RewardsTickets.py:285-299` → `rs: services/gp_claims.py:156-182` ERC-20 `transfer` PHL; finalidade `GP_CLAIM_FINALITY_BLOCKS=64` (:27,133) | PHL ERC-20 (`ERC20_TOKEN_ADDRESS`, default hardcoded `rewardsabi.py:164`) | do `RPC_URL` | sim, exige flag **on** | SPL `transferChecked` + ATA; finalidade = commitment `finalized`; idempotência por `claim_id` continua no DB | M |
| A17 | Reconciliação de claims GP | monitor no `lifespan` (main.py:122), 60 s (`points/claim/reconcile/constants.py`) | job → serviço externo | `api: modules/points/claim/reconcile/service.py:65` (reenvia `pay_claim`) | — (indireto) | — | sim | sem mudança de chain; muda só o formato do hash | P |
| A18 | Founders KYC aprovado/recusado → on-chain | `POST /founders/kyc/didit/webhook` (didit_routes.py:352) e `POST /webhooks/didit` (founder/webhook/routes.py:17) | webhook → envio tx (KMS) | `api: modules/founder/kyc/didit_routes.py:294-345` → `kyc/service.py:100-131` `setKycApproved` / `incrementKycRejection`; `kyc/mint_service.py:164-196` varre `nextMembershipId`/`getMembership` e chama `approveAndMint` (:97-160); reward via rewards-server `/tickets/founders` (`kyc/reward_service.py:56`) → `rs: transfer_erc20` | UnitSale (endereços `UNIT_SALE_POLYGON_ADDRESS`, `UNIT_SALE_ETHEREUM_ADDRESS`) | **todas** as chains de `CHAINS` sem filtro de ambiente (`get_env_chains` devolve `CHAINS`, chain_config.py:38-39) → Polygon **e** Ethereum mainnet; a entrada `amoy` não tem `unit_sale` → `KeyError` capturado por chain [derivado de chain_config.py:25-35 + kyc/service.py:104-113] | sim | programa de membership/NFT (Metaplex Core ou Anchor próprio); signer KMS ed25519 | G |
| A19 | Upgrade de tier founders | `POST /founders/kyc/alchemy/webhook` (alchemy_routes.py:213), aceita assinatura Alchemy **ou** QuickNode, ambas com `ALCHEMY_WEBHOOK_SIGNING_KEY` (:65-88) | webhook + leitura + serviço externo | `alchemy_routes.py:90-101` `getMembership`; `:126-141` atualiza tier no Dynamo `KYC_TABLE`; `:164-190` paga upgrade via `/tickets/founders` | UnitSale | todas de `CHAINS` | sim | webhook Helius no programa de membership | M |
| A20 | Resolver código de indicação founders | `GET /founders/kyc/referral/resolve/{code}` | leitura RPC | `kyc/routes.py:53-66` `activeMembership`, `memberships` em todas as chains | UnitSale | todas de `CHAINS` | sim | `getAccountInfo` da PDA de membership | P (se o programa existir) |
| A21 | Payout de embaixador (USDT) | `POST /api/v2/ambassadors/claim`; `GET /ambassadors/payouts`; `PATCH /ambassadors/recipient-address` (len 42, `ambassador/schemas.py:16`) e `PATCH /users/ambassadors/application/recipient-address` (regex EVM, `ambassador/application/schemas.py:33`) | envio tx (KMS) | `api: modules/ambassador/service.py:157` → `payout/service.py:44-95` → `integrations/ambassador_treasury/client.py:111-132` (`balanceOf`, `decimals` checado :56-64, `transfer`, nonce `pending`, receipt) | token `AMBASSADOR_TREASURY_TOKEN_ADDRESS` (`.env.example:64` = USDT Polygon) | `AMBASSADOR_TREASURY_CHAIN_ID` (env; `.env.example:65` = 137) — **não passa por `resolve_chain`** | sim | USDT/USDC SPL `transferChecked`; o "nonce superseded" (`payout/service.py:34-37`) não tem análogo, vira expiração de blockhash | M |
| A22 | Assinatura PRO em cripto (PaymentProcessor) | `GET /subscription/plans`, `GET /subscription/crypto/checkout`, `GET /subscription/crypto/status`, `POST /subscription/crypto/webhook` (HMAC `PAYMENT_WEBHOOK_SIGNING_KEY`, QuickNode ou Alchemy, `subscription/crypto/signature.py`) | leitura RPC + webhook + indexação | `api: integrations/payment_processor/client.py:130-372` (`getUserById`, `getExternalUserId`, `isPaymentDueFor`, `getUserIdByUUID`, `getConfig`, `getBillingConfig`, `getAnnualPlan`, `getLastAltAmount`, `getPaymentTokenInfo`); `:244-272` `PaymentTaken.get_logs` a partir de `last_synced_block`, máx 9500 blocos (`constants.py:21`); grava `subscription_payments.external_reference = "txhash:logindex"` (`subscription/crypto/service.py:64-90`) | PaymentProcessor (`PAYMENT_PROCESSOR_ADDRESS`) | Polygon/Amoy (`resolve_chain("polygon")`, client.py:96) | sim, sem flag | **pagamento recorrente "pull" (allowance ERC-20 + keeper)**: em Solana, `approve` de delegate SPL + programa de assinatura + crank; reescrita do contrato e do indexador | G |
| A23 | Assinatura PhilRadio | `GET /subscription/radio/plans`, `/checkout`, `/status`, `POST /subscription/radio/webhook` | idem A22 | `client.py:380-483` (`paymentToken`, `getPrices`, `getBillingConfig`, `getUserCount`, `pageDueUsers`, `processPayments`) | RadioSubscription (`RADIO_SUBSCRIPTION_ADDRESS`) | Polygon/Amoy | sim | idem A22 | G |
| A24 | Keeper de renovação da Rádio | GitHub Actions cron `17 * * * *` → ECS task `scripts/renew_radio_subscriptions.py` (`.github/workflows/renew-radio-subscriptions.yml`) | envio tx (KMS) | `api: integrations/payment_processor/client.py:464-480` `processPayments` assinado por `sign_transaction` KMS, `wait_for_transaction_receipt` | RadioSubscription | Polygon/Amoy, roda em dev **e** prod | sim | crank Solana (Clockwork foi descontinuado [suposição]; manter cron + tx assinada) | M |
| A25 | Carteiras do usuário | `POST /wallets`, `GET /wallets`, `DELETE /wallets/{address}`, `POST /wallets/link-requests`, `GET /wallets/link-requests/{code}`, `POST /wallets/link-requests/{code}/accept`, `GET /wallets/current` | validação + persistência | regex EVM em `wallet/account/schemas.py:7`, `link/schemas.py:7`, `unlink/routes.py:17`; `.lower()` em `wallet/account/service.py:21` e `link/service.py:26` | — | — | sim | regex base58 32–44 chars + `PublicKey` válido; **não pode** fazer lowercase. Hoje não há prova de posse da carteira (sem SIWE/`personal_sign`: grep `encode_defunct|recover_message|siwe` vazio [medido]); se for adicionar, é `signMessage` ed25519 | M |
| A26 | Saldo PHL da carteira atual | `GET /wallets/current/balance` | leitura RPC | `api: integrations/phl_token/client.py:22-32` `balanceOf`, sempre `POLYGON_RPC_URL` + PHL mainnet hardcoded (`phl_token/constants.py:1`) → **dev lê mainnet** [derivado] | PHL ERC-20 | Polygon mainnet | sim | `getTokenAccountsByOwner(mint)` / `getTokenAccountBalance` | P |
| A27 | Resolver token / preços / onramp | `POST /wallets/tokens/resolve` (CMC por plataforma `polygon/ethereum/bsc`, `wallet/token/constants.py:6-11`, check `len==42` :9), `GET /wallets/tokens/prices` (CMC, `PHL_CMC_ID=18984`), `POST /wallets/buy-crypto/checkout` (Onramper `networkWallets`, redes `bsc/ethereum/polygon`, `wallet/onramper/constants.py:24-35`, regex EVM `onramper/schemas.py:25`) | serviço externo + validação | idem | — | — | sim | CMC: plataforma Solana; Onramper: rede `solana` e endereço base58 | P |
| A28 | Luffa (carteira pré-reservada) | `POST /luffa/sign-up`, `GET /luffa/phl-code` (API key) | persistência de endereço | Dynamo `WALLET_TABLE`, chave `LUFFA#{wallet.lower()}` (`luffa/repository.py:17`) | — | — | sim | depende de a Luffa emitir carteiras Solana; lowercase quebra base58 | P |
| A29 | Preço PHL (oráculo off-chain) | usado por A1/A2/A15; monitor `earning_price_snapshot` (main.py:121) e `POST /rewards/earnings/internal/price-snapshot` | serviço externo | `api: modules/reward/phl_price/service.py:33-70` (CoinGecko, `phl_price/constants.py:1`) | — | — | sim | trocar id/plataforma se o PHL Solana tiver outro listing | P |
| A30 | KYC de rewards via carteira founders | interno (gate do GP claim) | leitura de dado on-chain persistido | `api: modules/verification/kyc/service.py:15-27` consulta Dynamo `KYC_TABLE` por `address.lower()` | — | — | sim | índice por pubkey case-sensitive | P |

Código morto encontrado (não chamado em lugar nenhum dos 3 repos lidos) [medido por grep de chamadores]:
- `api: modules/founder/kyc/mint_service.py:198` `refund_purchase` (`refund`), `:277` `reject_all_pending_purchases` (→ `:240` `rejectKYC`).
- `api: modules/founder/kyc/kms_signer.py:109` `sign_digest`.
- `rs: services/BlockchainAccount.py` inteiro (ape, `networks.polygon.mainnet`, endereços hardcoded) — nenhum import.
- `rs: services/TicketsServices.py:428` `request_claim` (`requestClaim`) — sem chamador.
- `rs: POST /tickets/wallet_creation` e `POST /tickets/verification` (RewardsTickets.py:123,156 → `transfer_erc20`) — **sem chamador no philsocial-api** (o client só conhece `/tickets`, `/tickets/referrals`, `/tickets/monthly`, `/tickets/founders`, `/claims`, `integrations/rewards_ticket/client.py`). Se há chamador externo é [suposição].

---

## (b) Signers e chaves

| Signer | Material | Onde é usado | Rede | Arquivo:linha | Equivalente Solana | Esf. |
|---|---|---|---|---|---|---|
| KMS "deployer" | AWS KMS secp256k1, `AWS_KMS_KEY_ID` (`.env.example:13` = alias `philcoin-deployer`), assinatura `ECDSA_SHA_256` + recuperação de `v` | UnitSale `setKycApproved`/`incrementKycRejection`/`approveAndMint`; RadioSubscription `processPayments` (keeper); AmbassadorTreasury `transfer` | Polygon, Ethereum mainnet, Amoy | `api: modules/founder/kyc/kms_signer.py:45` `get_eth_address`, `:64` `sign_transaction`; usos em `kyc/service.py:9`, `kyc/mint_service.py:9`, `integrations/payment_processor/client.py:83`, `integrations/ambassador_treasury/client.py:18` | chave ed25519. AWS KMS com Ed25519 [suposição: verificar disponibilidade na região]; alternativa Turnkey/Fireblocks/HSM | M |
| Admin de campanha | chave local `CAMPAIGN_ADMIN_PRIVATE_KEY` (secret no task-def) | AirdropCampaign `approveCampaign`, `addToWhitelist` | Polygon/Amoy | `api: integrations/web3/client.py:40` (`from_key`), envio `:71-92` (EIP-1559, `fee_history`) | keypair ed25519 (idealmente em KMS/HSM) | P |
| Signer da venda | chave local `SALE_SIGNER_PRIVATE_KEY` (o `.env.example:69` diz literalmente que mainnet deveria usar KMS/HSM) | assina EIP-712 da cotação **e** envia PHL de entrega/recuperação | `SALE_CHAIN_ID` (assinatura) + Polygon/Amoy (envio) | `api: modules/sale/deps.py:11`; usos `sale/quote/service.py:67`, `sale/webhook/deps.py:26`, `sale/recovery/deps.py` | separar: chave de cotação ed25519 (verificada no programa) e hot wallet de entrega | M |
| Treasury de rewards | `PRIVATE_KEY` (+ `PRIVATE_KEY_PASSWORD` só no código morto do ape) via env ou AWS Secrets Manager `AWS_SECRET_NAME` | `createTicketAndClaim`, `requestCustomClaim`, ERC-20 `transfer` (founders, GP claims, wallet_creation, verification) | do `RPC_URL` (chainId lido de `w3.eth.chain_id`, TicketsServices.py:171) | `rs: config/secrets.py`, `services/TicketsServices.py:81`, `services/nonce_manager.py`, `services/gp_claims.py` | keypair ed25519; o `nonce_manager` (lock global + `get_transaction_count`) some, entra gestão de blockhash/priority fee | M |
| Verificação de webhooks | HMAC: `QUICKNODE_SALE_WEBHOOK_TOKEN`, `QUICKNODE_AIRDROP_WEBHOOK_TOKEN`, `ALCHEMY_WEBHOOK_SIGNING_KEY` (Alchemy e QuickNode do founders), `PAYMENT_WEBHOOK_SIGNING_KEY` (cripto/rádio) | rotas de webhook | — | `api: modules/airdrop/webhook/verifier.py:5`, `sale/webhook/deps.py:15-22`, `founder/kyc/alchemy_routes.py:65-88`, `subscription/crypto/signature.py` | mesmo esquema HMAC com provedor Solana (Helius usa header de auth fixo [suposição]) | P |

Observação de segurança [medido `rs: services/rewardsabi.py:167`]: `RPC_URL` tem default hardcoded com URL QuickNode **com token embutido** (valor não reproduzido aqui). É segredo em código-fonte, independente da migração.

---

## (c) Jobs, indexação, webhooks, listeners

Infra no repo: philsocial-api roda em ECS Fargate (`.aws/task-def-*.json`, `fargate-deploy-*.yml`); rewards-server em ECS (`rs-extra/.github/workflows/deploy.yml:54` `aws ecs update-service`); **não há terraform/serverless nesses repos** [medido: árvore de `git ls-tree`]. Webhooks QuickNode/Alchemy são configurados à mão (doc `api-extra/docs/crypto-payment-webhook-setup.md`, Polygon Mainnet chain 137).

| Job / listener | Onde é agendado | Frequência | O que faz na chain | Arquivo:linha | Equivalente Solana | Esf. |
|---|---|---|---|---|---|---|
| SaleDeliveryRecoveryMonitor | `api: main.py:116` (lifespan, lease Redis) | 60 s | `get_logs` + nonce + reenvio PHL | `sale/recovery/*` | `getSignaturesForAddress` | M |
| AirdropTxReconcileMonitor | `api: main.py:117` | 60 s, lease 55 s (`airdrop/webhook/constants.py:13-19`) | `get_transaction_status` de tx pendentes de 2 min a 7 dias | `airdrop/webhook/monitor.py:36-47` | `getSignatureStatuses` | P |
| AirdropRefundMonitor | `api: main.py:118` | 600 s | **só GP** (ledger), sem chain [medido `airdrop/funding/refund/service.py`] | — | n/a | — |
| AmbassadorMonitor | `api: main.py:119` | 60 s (`ambassador/constants.py:26`) | confirma receipts, nonce superseded, alerta de saldo baixo | `ambassador/monitor.py:66-70` | `getSignatureStatuses` + `getTokenAccountBalance` | P |
| EarningPriceSnapshotMonitor | `api: main.py:121` | lease 240 s | preço PHL CoinGecko (off-chain) | `reward/earning/price/snapshot/monitor.py` | n/a (só id do token) | P |
| PointsClaimReconcileMonitor | `api: main.py:122` | 60 s (`points/claim/reconcile/constants.py`) | reenvia `/claims` ao rewards-server | `points/claim/reconcile/service.py:65` | n/a | P |
| Renovação Rádio (keeper) | GitHub Actions cron hourly, dev+prod, ECS task `philsocial-${ENV}-backfill` | 1 h | `pageDueUsers` + `processPayments` (KMS) | `.github/workflows/renew-radio-subscriptions.yml`, `scripts/renew_radio_subscriptions.py:28,66` | crank Solana | M |
| Webhook sale | QuickNode Stream → `POST /sale/webhook/{chain}` | push | recibo Ethereum + entrega Polygon | A3 | Helius/QuickNode Solana | M |
| Webhook airdrop | QuickNode → `POST /airdrops/webhook` | push | tópicos `CampaignApproved`/`UserWhitelisted` | A10 | idem | M |
| Webhook founders | Alchemy ou QuickNode → `POST /founders/kyc/alchemy/webhook` | push | evento de upgrade UnitSale | A19 | idem | M |
| Webhook PaymentProcessor / Radio | Alchemy GraphQL ou QuickNode → `POST /subscription/{crypto,radio}/webhook` | push | `PaymentTaken`, `UserRegistered`, `UserCancelled`, `PaymentSkipped`… (`payment_processor/constants.py:23-53`) | A22/A23 | idem | G (junto com A22) |
| Indexador de pagamentos (pull) | sob demanda (status/webhook) | — | `PaymentTaken.get_logs` de `last_synced_block` até `block_number`, máx 9500 blocos | `payment_processor/client.py:244-272` | cursor por assinatura (`before`/`until`) ou slot | M |
| ClaimConfirmer (rewards-server) | thread no `lifespan` (`rs: main.py` `claim_confirmer.start()`), `CLAIM_CONFIRMER_ENABLED` default true | 20 s (`claim_confirmer.py:16`) | receipts, `get_block("finalized")` com fallback de 60 blocos (:215-219), logs `ClaimExecuted` (`claim_events.py:10,51-60`, chunk 9500) | `rs: services/claim_confirmer.py`, `claim_events.py` | `getTransaction` + logs do programa; commitment `finalized` | M |
| Dedup mensal (rewards-server) | por request `/tickets/monthly` | — | busca `ClaimExecuted` do usuário por janela de blocos (`MONTHLY_DEDUP_*`) | `rs: TicketsServices.py:602` | `getSignaturesForAddress` da PDA do usuário | M |
| Ledger do backoffice | `bo: cmd/server/main.go:150-158` (boot) + antes de cada build diário de marketing (`main.go:183`, `internal/marketing/scheduler.go:165-177`) | diário | Etherscan V2 `getLogs` `chainid=137`, Transfer do PHL **saindo** do tesouro (`topic1 = treasury`) | `bo: internal/ledger/chain.go:16-82`, `ingest.go:62` | Helius enhanced tx API / `getSignaturesForAddress` do ATA do tesouro | M |
| Ingestor de rewards do backoffice | `bo: cmd/server/main.go:141-143` | `REWARDS_INGEST_SECONDS` (default 300) | não toca chain; lê `tx_hash` do PG/Dynamo | `bo: internal/rewards/sources_pg.go:43,99`, `sources_dynamo.go:55` | só formato de hash | P |
| Backfills manuais (one-shot) | `run-backfill.yml` (workflow_dispatch) — só `reconcile_kyc_payments` está na lista de opções; os demais são rodados à mão [medido `.github/workflows/run-backfill.yml:19-47`] | manual | `reconcile_kyc_payments.py:61,84,122` (`get_logs`), `reconcile_donations_onchain.py:139-203` (`get_logs`, `get_block`), `reconcile_monthly_claims_onchain.py:153-167`, `fix_airdrop_wei.py` | `api-extra/scripts/backfill/*` | reescrever se ainda forem necessários | P cada |

---

## (d) Dados persistidos (endereço, txHash, chainId, bloco, valor em wei)

Tipos do Postgres do philsocial-api conferidos em `api-extra/ci/prod_schema.sql` (linha indicada) e no ORM. `gp_claims` e `reward_earning_claims` **não estão** no dump de prod → tipo só do ORM.

Regra de tamanho para Solana [derivado]: pubkey base58 = 32–44 chars; assinatura base58 = 87–88 chars; ambos **case-sensitive**. Logo `varchar(42)` e `varchar(64)` não cabem endereço com folga só por sorte (44 ≤ 64 cabe; 44 > 42 não), `varchar(66)` não cabe assinatura, `varchar(128)` cabe.

### philsocial-api (Postgres)

| Tabela.coluna | Tipo (prod_schema.sql:linha) | Conteúdo | Cabe Solana? | Esf. |
|---|---|---|---|---|
| `wallet_accounts.address` | text NOT NULL (:4314) | endereço, gravado lowercase (`wallet/account/service.py:21`) | tamanho sim; lowercase **não** | M (migração + parar de normalizar) |
| `rewards.address` | varchar(256) único (:3926) | endereço legado (sem escritor no api; lido lowercase pelo backoffice `bo: internal/ledger/wallets_pg.go:14`) | sim | P |
| `rewards.wallet_claimed` | boolean (:3925) | flag de reward de criação de carteira | n/a | — |
| `causes.wallet_address` | text (:3054) | carteira de doação da causa | sim | P |
| `donations.tx_hash` | **varchar(66)** (:3289) | hash da doação/payout mensal | **não** | P (ALTER) |
| `donations.donor_address`, `.cause_address`, `.chain` | text (:3290-3292), `chain` default `POLYGON` | | sim | P |
| `referral_reward_claims.tx_hash` | **varchar(66)** (:3893); `amount numeric(38,18)` | | **não** | P |
| `airdrops.approve_tx_hash` | text (:2716); `total_amount/amount_per_user/total_given numeric(38,18)` (orm :52-55, legado em wei corrigido por `fix_airdrop_wei.py`) | | sim | P |
| `airdrop_participants.wallet_address`, `.tx_hash` | text (:2651, :2654); `reward_amount numeric(38,18)` | | sim | P |
| `ads.payment_chain` | enum `ad_chain` = `'polygon'` (:794-796) | | precisa valor `solana` | P |
| `ads.payment_tx_hash` | varchar(128) NOT NULL único (:2573) | | sim | — |
| `ads.payer_address`, `.recipient_address` | varchar(64) (:2574-2575) | | sim (≤44) | — |
| `sale_orders.buyer_address` | varchar(64) (:3985) | | sim | — |
| `sale_orders.pay_chain` | enum `sale_pay_chain` = `'ethereum'` (:981-983) | | — | P |
| `sale_orders.pay_amount`, `.phl_amount` | numeric(78,0) (orm `sale/order/orm.py:40,42`) | valores raw/wei | sim (u64 cabe) | P |
| `sale_orders.price_e18` | numeric(38,0) (:3989) | preço escala 1e18 | sim | P |
| `sale_orders.payment_tx_hash`, `.delivery_tx_hash` | varchar(128) únicos (:3992-3993) | | sim | — |
| `claim_payments.tx_hash` | varchar(128) (:3084); `chain varchar(32)`, `token varchar(16)`, `amount_raw numeric(78,0)`, `payer_address`/`recipient_address varchar(64)` (:3085-3090) | | sim | — |
| `verified_users.payment_tx_hash` | varchar(128) único (:4292); `payment_chain varchar(32)`, `payment_token varchar(16)`, `reward_tx_hash varchar(128)` (:4293-4301) | | sim | — |
| `ambassadors.recipient_address`, `ambassador_applications.recipient_address`, `ambassador_payouts.recipient_address` | varchar(64) (:2898, :2845, :2862) | validados com **len 42 / regex EVM** na API e no backoffice | coluna sim, validação **não** | P |
| `ambassador_payouts.amount_raw` | numeric(78,0) (:2864) | | sim | — |
| `ambassador_payouts.tx_hash` | varchar(128) (:2866) | | sim | — |
| `ambassador_payouts.nonce` | integer (:2867) | **nonce EVM** | conceito não existe | M |
| `crypto_subscriptions.onchain_user_id` | bigint (:3266) | id do usuário no contrato | vira pubkey/PDA | M |
| `crypto_subscriptions.primary_wallet`, `.payment_token` | varchar(64) (:3267-3268) | | sim | — |
| `crypto_subscriptions.last_synced_block` | bigint (:3269) | cursor de bloco | vira slot ou assinatura | M |
| `subscription_payments.external_reference` | varchar(128) (:… tabela `subscription_payments`) | `"{tx_hash}:{log_index}"` (`subscription/crypto/service.py:76`) | 88+1+n cabe; `log_index` não existe (usar índice de instrução) | P |
| `gp_claims.wallet_address`, `.tx_hash` (api) | text (orm `points/claim/orm.py:56,58`); `amount numeric(38,6)` | | sim | — |
| `reward_earning_claims.wallet_address` | varchar(64) (orm `reward/earning/claim/orm.py:50`) | | sim | — |
| `reward_earning_claims.tx_hash` | varchar(128) (orm :53); `phl_amount numeric(36,18)` | | sim | — |

### philsocial-api (DynamoDB)

| Tabela (env) | Atributo | Arquivo:linha | Nota |
|---|---|---|---|
| `KYC_TABLE` | hash key `wallet_address` (índice `wallet_index` consultado com `.lower()`), `founders_reward_tx_hash`, `tier` | `api: modules/founder/kyc/orm.py:13-31` | chave lowercase → reindexar |
| `WALLET_TABLE` (Luffa) | `PK = LUFFA#{lower(addr)}`, `walletAddress`, `phlCode` | `api: modules/luffa/dynamo_orm.py:21-39`, `repository.py:17` | idem |
| `ENGAGEMENT_TABLE` | `txHash` nos itens `CLAIM#<mês>` | `api: modules/metrics/engagement/orm.py:45`, `reward/social/claim/repository.py:14` | lido pelo backoffice |
| `SUPPORT_TABLE` | `walletAddress` | `api: modules/support/dynamo_orm.py:34` | só exibição |

### rewards-server (Postgres)

| Tabela.coluna | Tipo | Arquivo:linha | Cabe Solana? |
|---|---|---|---|
| `gp_claims.user_address` | **String(42)** / `VARCHAR(42)` | `rs: application/models/Tickets.py:75`, `migrations/003_gp_claims.sql:3` | **não** (44) |
| `gp_claims.tx_hash` | **String(66)** / `VARCHAR(66)` | `Tickets.py:79`, `003_gp_claims.sql:7` | **não** |
| `gp_claims.nonce` | BigInteger | `Tickets.py:80` | conceito EVM |
| `gp_claims.rewards_amount` | Numeric(38,18) | `Tickets.py:76` | sim |
| `gp_claims` índice único `(user_address, claim_month)` | | `003_gp_claims.sql:14` | endereço gravado lowercase (`repository/GpClaims.py:30`) → quebra base58 |
| `tickets.user_address`, `.tx_hash` | String/VARCHAR sem tamanho | `Tickets.py:33,37` | sim |
| `tickets.block_number`, `.claim_id`, `.confirmed_split` | BigInteger, BigInteger, Text | `Tickets.py:41-46` | `block_number` → slot |
| `tickets.rewards_amount`, `.user_amount` | **Float** | `Tickets.py:39,44` | valor monetário em float (já é problema hoje) |
| `wallet_transactions.user_address`, `.tx_hash` | String / VARCHAR | `Tickets.py:52-54` | sim |
| `causes.address` | String | `Tickets.py:13` | sim |

### backoffice-api

| Store | Coluna | Arquivo:linha |
|---|---|---|
| SQLite (cópia durável em S3 `LEDGER_S3_BUCKET`) `payments` | `tx_hash TEXT`, `log_index INTEGER` (PK), `from_addr`, `to_addr`, `value_raw TEXT`, `block_number INTEGER`, `token` | `bo: internal/ledger/schema.go:4-21` |
| `cursors` | `last_block INTEGER` | `schema.go:24-27` |
| `sweep_cursors` | `last_tx_hash` | `schema.go:29-32` |
| `wallets` | `address TEXT PK` | `schema.go:34-39` |

---

## (e) Variáveis de ambiente de chain (nomes apenas; segredos não reproduzidos)

### philsocial-api — todas obrigatórias (`os.environ[...]`, a app não sobe sem elas) [medido `api: config.py:18,62-83,107`]; todas presentes nos task-defs `api` e `backfill` de dev e prod, com valores templated `$VAR` (`.aws/task-def-*.json`)

| Var | Tipo | Uso | Equivalente Solana | Esf. |
|---|---|---|---|---|
| `POLYGON_RPC_URL`, `ETHEREUM_RPC_URL`, `AMOY_RPC_URL` | RPC | `integrations/web3/constants.py:11-15`; `phl_token/client.py:22`; backfill de doações | `SOLANA_RPC_URL` (+ devnet) | P |
| `AWS_KMS_KEY_ID` | signer | `kms_signer.py:51,72` | chave ed25519 | M |
| `CAMPAIGN_ADDRESS` | contrato | `chain_config.py:9` | program id + PDA | P |
| `CAMPAIGN_ADMIN_PRIVATE_KEY` | **segredo** | `web3/client.py:40` | keypair admin | P |
| `TREASURY_PAYMENT_ADDRESS` | endereço | sale webhook, claim-payment | ATA do tesouro | P |
| `WALLET_PAYMENT_ADDRESS` | endereço | ads (`ad/constants.py:12`) | ATA | P |
| `KYC_PAYMENT_ADDRESS` | endereço | verification (`verification/service.py:68,148`) | ATA | P |
| `AMBASSADOR_TREASURY_TOKEN_ADDRESS`, `AMBASSADOR_TREASURY_CHAIN_ID` | token + chainId | `ambassador_treasury/client.py:29-30` | mint USDT/USDC SPL + cluster | P |
| `SALE_CONTRACT_ADDRESS`, `SALE_CHAIN_ID` | contrato + chainId (domínio EIP-712) | `sale/quote/constants.py` | program id | P |
| `SALE_SIGNER_PRIVATE_KEY` | **segredo** | `sale/deps.py:11` | keypair | P |
| `SALE_ETHEREUM_USDT_ADDRESS` | token | `sale/constants.py` | (continua EVM se o pagamento seguir na Ethereum) | — |
| `UNIT_SALE_POLYGON_ADDRESS`, `UNIT_SALE_ETHEREUM_ADDRESS` | contratos | `chain_config.py:7,18` | program id membership | P |
| `PAYMENT_PROCESSOR_ADDRESS`, `RADIO_SUBSCRIPTION_ADDRESS` | contratos | `payment_processor/client.py:276,383` | program ids | P |
| `QUICKNODE_SALE_WEBHOOK_TOKEN`, `QUICKNODE_AIRDROP_WEBHOOK_TOKEN`, `ALCHEMY_WEBHOOK_SIGNING_KEY`, `PAYMENT_WEBHOOK_SIGNING_KEY` | **segredos** HMAC | webhooks | segredos do provedor Solana | P |
| `REWARDS_TICKETS_BASE_URL`, `REWARDS_TICKETS_API_KEY` (segredo) | serviço externo | `rewards_ticket/client.py:45-46` | idem | — |
| `COINMARKETCAP_API_KEY`, `ONRAMPER_API_KEY`/`_SECRET` | serviço externo | tokens/preços/onramp | idem | — |
| `KYC_TABLE`, `WALLET_TABLE` | Dynamo keyed por endereço | | | — |
| `.env.example` lista `BSC_RPC_URL` e `SALE_USDT_ADDRESS_BSC` (`.env.example:70,72`) | — | **não lidas pelo código** [medido: `config.py` não tem essas chaves] | — | — |

Endereços **hardcoded** (não-env) [medido]: `chain_config.py:11-13,21-22,28-32` (USDC/USDT/PHL Polygon; USDC/USDT Ethereum; campanha + PHL/USDT/USDC Amoy); `phl_token/constants.py:1` (PHL Polygon); tópicos de eventos em `web3/constants.py:3`, `airdrop/webhook/constants.py:9-10`, `payment_processor/constants.py:23-53`; `MIN_PRIORITY_FEE_WEI=30 gwei` (`web3/constants.py:4`).

### rewards-server [medido `rs-extra/.env.example` + grep `get_secret|getenv`]
`RPC_URL` (default com token, ver (b)), `REWARDS_CONTRACT_ADDRESS` (default `rewardsabi.py:163`), `ERC20_TOKEN_ADDRESS` (default `:164`), `PRIVATE_KEY` (segredo), `PRIVATE_KEY_PASSWORD` (segredo; só código morto), `API_KEY` (segredo), `AWS_SECRET_NAME`; gás: `REWARDS_PRIORITY_FEE_GWEI`, `REWARDS_FALLBACK_*_GWEI`, `REWARDS_SAFETY_CAP_GWEI`, `REWARDS_DYNAMIC_*_PRIORITY_GWEI`, `REWARDS_USE_FEE_HISTORY`, `REWARDS_FEE_HISTORY_*`, `REWARDS_MAX_SEND_ATTEMPTS`; confirmação: `CLAIM_CONFIRMER_*` (11 vars), `CLAIM_EVENTS_LOG_CHUNK_BLOCKS`, `MONTHLY_DEDUP_*`, `MONTHLY_VERIFY_GRACE_SECONDS`. Equivalente: priority fee em micro-lamports (`ComputeBudgetProgram`), cursores por slot. Esf. M.

### backoffice-api [medido `bo: internal/config/config.go:185-193`]
`CHAIN_API_KEY` (segredo, Etherscan), `CHAIN_API_BASE_URL` (default Etherscan V2), `PHL_TOKEN_ADDRESS`, `PHL_TREASURY_ADDRESS`, `PHL_INFRA_ADDRESS`, `LEDGER_S3_BUCKET`/`_KEY`/`LEDGER_DB_PATH`; `chainid` 137 é **constante** (`internal/ledger/chain.go:20`). Equivalente: API Helius/Solscan + mint/ATA do tesouro. Esf. M.

---

## (f) Endpoints HTTP que recebem ou devolvem dado on-chain

Todas com prefixo `/api/v2` (philsocial-api). "R" = recebe, "D" = devolve.

| Endpoint | R/D | Dado | Gate |
|---|---|---|---|
| `POST /sale/quote`, `GET /sale/price` | R endereço; D assinatura EIP-712, `priceE18`, nonce, deadline | A1 | — |
| `POST /sale/order`, `GET /sale/order/{id}` | R endereço + `payAmount` raw; D `payment/delivery tx_hash` | A2 | — |
| `POST /sale/webhook/{chain}` | R payload QuickNode | A3 | HMAC |
| `POST /posts/{id}/promote`, `/causes/{id}/promote`, `/communities/{cid}/posts/{id}/promote`, `/communities/{cid}/causes/{id}/promote` | R `txHash`, chain, token | A5 | — |
| `GET /ads/payment/address`, `POST /ads/payment/quote` | D endereço de recebimento, valor em token | A5 | — |
| `POST /verification/payment`, `GET /verification/payment-info`, `GET /verification/payment-methods`, `GET /users/verification-status` | R `txHash`; D endereço, rede | A6 | — |
| `POST /rewards/claim-payment/verify` | R `txHash`, chain; D token/valor | A7 | — |
| `POST /airdrops`, `/airdrops/{id}/publish` (chave interna), `/airdrops/{id}/approve`, `/airdrops/{id}/whitelist`, `/communities/{cid}/airdrops` (+ `/approve`, `/whitelist`) | R campaign id, wallet; D `txHash` | A8/A9 | GP-funded pula chain |
| `GET /airdrops/{id}/participants`, `GET /communities/{cid}/airdrops/{id}/participants` | D wallet/tx dos participantes [suposição: o mapper expõe esses campos; não abri o mapper] | — | — |
| `POST /airdrops/webhook` | R payload QuickNode | A10 | HMAC |
| `POST /causes/{id}/donate`, `/communities/{cid}/causes/{id}/donate` | R `txHash`, chain | A11 | 403 com GP on |
| `GET /causes/{id}/donors`, `GET /communities/{cid}/causes/{id}/donors` | D doadores (cause tem `walletAddress`, `cause/schemas.py:23`) | — | — |
| `POST /rewards/referral(s)/claim`, `/rewards/social/create-ticket`, `/rewards/social/claim`, `/rewards/earnings/claim/quote`, `/rewards/earnings/claim` | R `walletAddress`; D `txHash` | A12–A15 | 403 com GP on |
| `POST /rewards/earnings/internal/claims/{id}/settle` | R `txHash` | A15 | chave interna |
| `GET /rewards/social/claim`, `GET /rewards/wallet/progress` | D status/tx do claim | — | — |
| `POST /points/claims`, `GET /points/claims/{id}` | R `walletAddress` (regex + checksum EIP-55, `points/claim/schemas.py:20-29`); D `txHash`, `phlAmount` | A16 | exige GP on |
| `POST /founders/kyc/didit/webhook`, `POST /webhooks/didit`, `POST /founders/kyc/didit/session` | R wallet em `vendor_data` (regex `WALLET_RE`, `founder/kyc/schemas.py:6`) | A18 | assinatura Didit |
| `POST /founders/kyc/alchemy/webhook` | R logs on-chain | A19 | HMAC |
| `GET /founders/kyc/referral/resolve/{code}` | D `wallet_address` | A20 | — |
| `POST /ambassadors/claim`, `GET /ambassadors/payouts`, `PATCH /ambassadors/recipient-address`, `POST /ambassadors/applications`, `PATCH /users/ambassadors/application/recipient-address` | R endereço; D `txHash` | A21 | — |
| `GET /subscription/plans`, `GET /subscription/crypto/checkout`, `GET /subscription/crypto/status`, `GET /subscription/radio/plans|checkout|status` | D `contractAddress`, `chain`, token, `chargeNowRaw`, `renewAmountRaw` (`subscription/crypto/checkout/domain.py:9-20`, `radio/domain.py:10-17`, `crypto/domain.py:29-34`) | A22/A23 | — |
| `POST /subscription/crypto/webhook`, `POST /subscription/radio/webhook` | R eventos | A22/A23 | HMAC |
| `GET /users/subscription/payments` | D `external_reference` = `txhash:logindex` | A22 | — |
| `POST/GET/DELETE /wallets…`, `/wallets/link-requests…`, `GET /wallets/current` | R/D endereços | A25 | — |
| `GET /wallets/current/balance` | D saldo PHL on-chain | A26 | — |
| `POST /wallets/tokens/resolve`, `GET /wallets/tokens/prices`, `POST /wallets/buy-crypto/checkout` | R chain + contrato / endereço | A27 | — |
| `POST /luffa/sign-up`, `GET /luffa/phl-code` | R/D endereço | A28 | API key |

rewards-server (todas com `x-api-key`, `rs: routers/RewardsTickets.py:45`): `POST /claims`, `POST /tickets`, `POST /tickets/referrals`, `POST /tickets/monthly`, `POST /tickets/founders`, `POST /tickets/wallet_creation`, `POST /tickets/verification`, `GET /tickets/{user_address}` (lê `getClaimRequests` on-chain, TicketsServices.py:741-749), `GET /tickets`, `GET /tickets/{id}/status`.

**Contagem [derivado, contagem manual das rotas acima, todas presentes em `api_routes.tsv`]: 73 endpoints no philsocial-api (dos 559 registrados) + 10 no rewards-server + 6 no backoffice-api = 89.** Destes, 7 são webhooks de chain/KYC (sale, airdrop, founders alchemy, 2× didit, crypto, radio) e 2 são internos por chave (`/airdrops/{id}/publish`, `/rewards/earnings/internal/claims/{id}/settle`).

---

## (g) backoffice-api (Go, `f11841d`)

Não tem cliente RPC, não assina e não envia transação [medido: grep `ethclient|go-ethereum|private_key|kms` vazio em `bo:`; `go.mod` sem libs de chain]. O que toca chain:

| Ponto | Tipo | Arquivo:linha | Rede | Ativo? | Equivalente Solana | Esf. |
|---|---|---|---|---|---|---|
| Ledger de pagamentos do tesouro | indexação via serviço externo (Etherscan V2 `logs/getLogs`, `topic0` Transfer, `topic1` = tesouro) | `bo: internal/ledger/chain.go:16-82`; cursores `schema.go:24-32`; ingest `ingest.go:62-226` | Polygon 137 constante | só se `LEDGER_S3_BUCKET` setado (`config.go` `Enabled()`) | Helius parsed tx / `getSignaturesForAddress` do ATA | M |
| Atribuição pagamento→usuário | persistência de endereço | `bo: internal/ledger/wallets_pg.go:13-16` (`lower(address) FROM rewards`), `ingest.go:276-337` (`PHL_INFRA_ADDRESS`) | — | idem | sem `lower()` | P |
| Ingestor de rewards | lê `tx_hash` | `bo: internal/rewards/sources_pg.go:43` (`referral_reward_claims`), `:99` (`verified_users.reward_tx_hash`), `sources_dynamo.go:55` (`txHash` do engagement) | — | se `REWARDS_TABLE_NAME` setado (`main.go:123`) | formato de hash | P |
| Marketing / relatórios | SQL com `tx_hash IS NOT NULL` e endereços | `bo: internal/marketing/sources.go:27-37,53,102-105`, `internal/reports/repo_pg.go:28-33`, relatório "every wallet address" (`marketing/reports.go:159`) | — | se marketing habilitado | só formato | P |
| Nomear embaixador | grava `ambassadors.recipient_address` | `bo: internal/philsocial/writer.go:40-44,72`; validação `len=42` (`internal/philsocial/handler.go:104`); rota `POST /ambassadors` (`cmd/server/router.go:267`) | — | sim (escopo `philsocial admin`) | validação base58 | P |
| Monetização | lê `verified_users` (pagamentos de verificação) | `bo: internal/monetization/repo_pg.go:189,206` | — | sim | n/a | — |

Endpoints do backoffice que devolvem dado on-chain (6): `GET /rewards`, `/rewards/user/{userId}`, `/rewards/{id}` (txHash), `GET /marketing/users`, `/marketing/users/{id}`, `/marketing/wallets/shared` (`cmd/server/router.go:165-170,245-247`).

---

## Pontos transversais (valem para todos os fluxos)

1. **Lowercase de endereço** [medido] em `api: wallet/account/service.py:21`, `wallet/account/link/service.py:26`, `luffa/repository.py:17`, `founder/kyc/*` (KYC Dynamo indexado lowercase), `verification/kyc/service.py:24`, `points/claim/service.py:76,87-88`, `sale/order/repository.py`, `ad/service.py`; `rs: repository/GpClaims.py:30`, `services/gp_claims.py:63`; `bo: internal/ledger/wallets_pg.go:14`. Total de 38 ocorrências de `.lower()` sobre endereço/carteira no api [medido por grep]. Base58 é case-sensitive: lowercase corrompe o endereço [derivado]. Esf. M (código + migração de dados já gravados).
2. **Validação EVM** [medido]: 9 regexes `^0x…{40}$` no api (`wallet/account/schemas.py:7`, `wallet/account/link/schemas.py:7`, `wallet/account/unlink/routes.py:17`, `wallet/onramper/schemas.py:25`, `points/claim/constants.py:35` + checksum EIP-55 em `points/claim/schemas.py:29`, `founder/kyc/schemas.py:6`, `ambassador/application/schemas.py:33`, `reward/earning/claim/settlement/schemas.py:20`), mais `len 42` (`ambassador/schemas.py:16`, `wallet/token/constants.py:9`, `bo: handler.go:104`) e `is_address` (`sale/order/service.py:28`, `sale/quote/service.py:32`). TxHash `^0x…{64}$`: `ad/schemas.py:58`, `cause/schemas.py:111`, `community/cause/schemas.py:150`, `verification/service.py:26`, `reward/earning/claim/settle/constants.py:3`, `rewards_ticket/constants.py:9`, `reward/claim/payment_verification/service.py:34` (`len==66`). Esf. P (um validador compartilhado).
3. **Decimais** [derivado]: PHL tem 18 decimais (`chain_config.py:13`) e o código usa escalas 1e18 (`price_e18`, `PRICE_E18_SCALE`, `USDT_PHL_SCALE=10**30`, `MAX_DELIVERY_PHL_WEI=10**27`, `value_wei` no rewards-server). SPL guarda saldo em `u64` (máx ≈1,8·10^19); com 18 decimais isso daria só ~18 PHL por conta, então o PHL em Solana terá ≤9 decimais e todas essas conversões mudam. Esf. M.
4. **Nonce/gás EVM** some: `nonce_manager.py`, `ambassador_payouts.nonce`, `gp_claims.nonce`, "superseded nonce", EIP-1559 `fee_history`, `MIN_PRIORITY_FEE_WEI`. Entra: blockhash recente (expira em ~60–90 s [suposição]), priority fee em micro-lamports, retry com reenvio idempotente por assinatura. Esf. M.
5. **ATA**: toda transferência SPL para carteira nova exige criar a Associated Token Account (rent pago pelo remetente) — afeta A3, A16, A21, rewards-server. Esf. P por ponto, mas muda custo operacional.

---

## Conferência do "já sabemos"

| Item informado | Resultado |
|---|---|
| verificação por txHash "copiada 3×" em `ad/payment`, `reward/claim/payment_verification`, `verification/service.py` | **Parcial.** `ad/payment/service.py` não tem cópia: usa o helper compartilhado `integrations/web3/transfer.py` (`fetch_receipt`/`find_transfer_to`), que o `sale/webhook` também usa. As cópias inline são 2: `reward/claim/payment_verification/service.py:43-127` e `verification/service.py:230-289` [medido] |
| regex de endereço em `rewards_ticket/constants.py:9`, `payment_verification/service.py:34`, `wallet/token/constants.py:9` | **Errado para esses 3.** `:9` do rewards_ticket é regex de **txHash**; `:34` é checagem `len==66` de txHash; `wallet/token/constants.py:9` é `EVM_ADDRESS_LENGTH = 42`, não regex. Regex de endereço existe em 9 lugares (lista no item 2 dos pontos transversais) |
| `GpClaims.py:29` lowercase | O `.lower()` está na **linha 30** (`:29` é `claim_id=claim_id`) |
| `String(42)` | Só existe no rewards-server (`Tickets.py:75`). No philsocial-api endereço é `text` ou `varchar(64)`; `varchar(66)` aparece em `donations.tx_hash` e `referral_reward_claims.tx_hash` |
| "campaigns `approveCampaign`/`addToWhitelist`" | Confirmado, mas o módulo é **airdrop** (contrato `AirdropCampaign`, `integrations/web3/client.py:156,161`), não um módulo "campaigns" |
| 64 blocos de finalidade | Confirmado só para GP claims (`rs: gp_claims.py:27`). O `claim_confirmer` dos tickets usa o tag `finalized` com fallback de **60** blocos (`claim_confirmer.py:17,215-219`) |
| doação sem conferir txHash | Confirmado (`cause/donation/service.py:21-37`), mas com GP ligado a rota já responde 403 (`require_legacy_onchain`) |
| ports | Confirmados, e há mais dois: `PaymentProcessorProvider` e `RadioSubscriptionProvider` (subclasses de `OnchainSubscriptionProvider`, `payment_processor/port.py:65,73`) |
| Não estava na lista | Ethereum mainnet é usada até em dev (`resolve_chain` só remapeia polygon); KYC/mint de founders varre **todas** as chains de `CHAINS` sem filtro de ambiente; `PhlTokenClient` lê sempre Polygon mainnet; o recorrente PaymentProcessor/Radio é pull-payment com keeper; o `RPC_URL` default do rewards-server tem token embutido; `POST /tickets/wallet_creation` e `/tickets/verification` não têm chamador no api |
