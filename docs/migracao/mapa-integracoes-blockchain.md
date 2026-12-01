# Mapa de integrações com blockchain: EVM → Solana

**Escopo:** tudo que toca blockchain no phil-web e no phil-defi, nos backends que os servem e nos contratos on-chain. O app mobile fica de fora (vira Givet Points).

**Data e base:** 23/nov/2026. Código lido em:

| Repositório | Branch / commit |
|---|---|
| philsocial-web (phil-web) | `origin/develop` 86124404 |
| phil-defi | `origin/develop` 12acdc6 |
| philsocial-api | `origin/develop` 5cdc4035 |
| rewards-server | `feat/gp-claims-endpoint` f6da1b1 |
| backoffice-api | `origin/main` f11841d |
| Contratos | phil-contracts, phil-contracts-radio, payment-processor, rewards-contracts, give-swap-contracts |

O estado on-chain (dono, saldo, contagens) foi lido na Polygon com chamadas de leitura em 23/nov.

**Marcas de procedência:**
- **[medido]**: está no arquivo, na linha ou na leitura on-chain citada.
- **[derivado]**: é conta ou inferência feita a partir de algo medido.
- **[externo]**: vem de conhecimento sobre a Solana, não do código.
- **[suposição]**: é suposição.

**Detalhe por camada, com arquivo e linha de cada elo:**
- `inventarios/1-phil-web.md`
- `inventarios/2-phil-defi.md`
- `inventarios/3-backends.md`
- `inventarios/4-contratos.md`

---

## 1. O tamanho da coisa

| Camada | O que toca a chain | Fonte |
|---|---|---|
| Contratos | 29 contratos; 23 com endereço em mainnet; **14 vivos com lógica Philcoin** | [medido] inv. 4 §a |
| phil-web | 32 features (30 com integração real); 12 famílias de contrato; 11 serviços externos; 16 endpoints do backend com dado on-chain | [medido] inv. 1 |
| phil-defi | 31 features (11 precisam de programa novo); `'polygon'` literal **142×** em 32 arquivos; 53 chamadas de approve/allowance | [medido] inv. 2 |
| Backends | 46 fluxos (30 api, 10 rewards-server, 6 backoffice); 5 signers; 16 jobs, webhooks e keepers; 89 endpoints; ~27 colunas com endereço ou hash; 38 `.lower()` em endereço | [medido] inv. 3 |

**Com `GIVET_POINTS` ligado, só desligam:** doação on-chain e os claims de referral, social, mensal e earnings.

**Continuam on-chain:**
- venda de PHL
- pagamento de anúncio, selo e taxa
- embaixador
- assinaturas PRO e Radio
- founders
- airdrop on-chain
- ponte GP→PHL

[medido] inv. 3

---

## 2. Mapa por funcionalidade (cruzando todas as camadas)

Destinos possíveis:
- **Aposentar.**
- **Padrão Solana:** SPL, Jupiter, Metaplex, merkle distributor, indexador.
- **Programa novo:** Anchor.

Esforço: **P** = dias · **M** = 1–3 semanas · **G** = mais de 3 semanas.

### 2.1 Token PHL e liquidez

**On-chain** [medido]:
- Contrato: Polygon `0x24c80D7F…7334`, imutável.
- **Não há código-fonte em nenhum repo**: as funções foram lidas do bytecode.
- Supply de 5B, igual ao teto. Tem mint/burn por papel e `permit`. Sem pause, blacklist ou taxa. O dono é uma EOA `0x1eFE…`.

**Estado a migrar** [medido]:
- os saldos de todos os holders;
- 1,49M PHL no escrow do Airdrop;
- 957k no PHLSale;
- 495k na hot wallet `0xc421…`;
- a liquidez v4: cerca de 600k PHL e 999 USDT, segundo o HANDOFF de agosto.

**Destino:** **Padrão Solana**. Mint SPL, ou Token-2022 se o hook da pool for por esse caminho (ver 2.5).

**Decimais:** no máximo **9**, porque 5e27 não cabe em `u64` [derivado].

**Esforço:** **G**. Inclui snapshot, re-emissão ou ponte, CEX e listagens.

**Em todas as camadas:** as escalas `1e18` (`price_e18`, `USDT_PHL_SCALE=10**30`, `MAX_DELIVERY_PHL_WEI`, `value_wei`, `parseUnits(…,18)`) mudam [medido] inv. 3 §transversais 3.

### 2.2 Carteira e identidade (chaves, endereço, vínculo)

| Camada | Hoje | Mudança | Esf. |
|---|---|---|---|
| web | seed BIP-39 → EVM + Endless (`slip10.ts`, Ed25519). Chaves em IndexedDB cifradas por PIN | derivar `m/44'/501'/0'/0'` com o mesmo `slip10.ts` [derivado]. **Carteira importada por chave privada secp256k1 não tem endereço Solana**: esses usuários precisam criar carteira nova | P / M |
| web | registro no backend só do EVM (`walletRegistrationService.ts`) | registrar o endereço Solana, com rede | M |
| web→PRO | a ponte via `postMessage` vai para `NEXT_PUBLIC_PRO_DASHBOARD_URL` e leva o endereço EVM e o Endless | incluir Solana. **Que esse destino seja o phil-defi é [suposição]** | P |
| defi | keystore ethers (secp256k1) com PIN de 4 dígitos, gravado uma vez por chain. **Solana recebe o 0x da EVM** (`WalletStore.ts:644-653`, inclusive devnet e testnet). `solana.ts` quebra em `new PublicKey('0x…')` | keystore agnóstico de curva (mnemônico cifrado) e **migração do SQLite dos usuários atuais** | M |
| defi | conectar carteira externa (WalletConnect `eip155`) | Wallet Adapter (Phantom/Solflare) ou namespace `solana:` [externo] | M |
| backend | 38 `.lower()` em endereço; 9 regex `^0x…{40}$` + checksum EIP-55; GSI Dynamo do KYC indexado em minúsculas; Luffa em minúsculas | normalizar **por rede** (base58 diferencia maiúsculas); um validador só | M |
| backend | vínculo de carteira **sem prova de posse**, e o payout GP vai para esse endereço | `signMessage` ed25519 no vínculo [externo] | M |
| backend (NestJS `backend`) | login por assinatura EVM e indexadores para 5 redes | **fora do escopo**: o phil-defi não chama esse backend (0 ocorrências) [medido]. Parece ser do app mobile [suposição] | — |

### 2.3 Leitura: saldos, histórico, preços, explorer

| Camada | Hoje | Destino | Esf. |
|---|---|---|---|
| web/defi | saldo via `ParserBalanceProxy.balancesOf` (contrato **sem fonte**, só leitura) ou `balanceOf` por token; histórico via Etherscan V2 e `getLogs`; links para polygonscan | `getTokenAccountsByOwner`; histórico por `getSignaturesForAddress` ou indexador (Helius) [externo]; links para Solscan. O BalanceProxy é aposentado | M |
| web | preços vêm do backend (`/v2/wallets/tokens/prices`) | trocar os ids na CMC | P |
| defi | preço do PHL lido da pool | Jupiter Price ou leitura da pool | P |
| backend | `PhlTokenClient` sempre na Polygon mainnet; o ledger do backoffice indexa as transferências do tesouro | `getTokenAccountBalance`; indexar o ATA do tesouro | P / M |

### 2.4 Enviar e receber

| Camada | Hoje | Destino | Esf. |
|---|---|---|---|
| web/defi | `transfer` ERC-20, gás EIP-1559, nonce | `transferChecked` + `createAssociatedTokenAccountIdempotent` + blockhash + priority fee [externo]. Taxa paga em SOL (decidir quem patrocina, D5) | M |

### 2.5 Swap e pool PHL

| Peça | Hoje | Destino | Esf. |
|---|---|---|---|
| Swap agregado | 1inch (rotas `/api/swap/*` no web; `FEATURES.swap1inch` no defi) | Jupiter [externo] | M |
| **Pool PHL/USDT + hook** | Uniswap v4: `PHLSizedFeeHook` `0xCfF2…` (**fora do git**), UniversalRouter, Permit2, V4Quoter. A fee on-chain hoje é **1% na compra e 25–35% na venda**. O teto diário de 10k PHL **expirou em 02/set** [medido]. O defi mostra outra coisa: 50–70% na config de `phlPool.ts:59-61`, desatualizada [medido] | **Não há equivalente pronto.** Nenhum AMM grande aceita lógica por swap [externo]. Opções: Token-2022 Transfer Hook (pega **toda** transferência; fee variável por tamanho não sai dele), Meteora com fee dinâmica, ou AMM próprio | G |
| Compra no web | atrás da flag `buy_phl` (default false) | idem | — |

### 2.6 Venda de PHL (PHLSale)

**On-chain:** `0x4957…` em Polygon, imutável, com estoque de 957k PHL. A cotação é EIP-712, assinada pela chave local `SALE_SIGNER_PRIVATE_KEY` [medido].

**Backend:**
- `sale/quote`: gera a cotação assinada.
- `sale/webhook/{chain}`: recebe o webhook de pagamento (QuickNode Streams).
- `sale/recovery`: `SaleDeliveryRecoveryMonitor`, que recupera entregas travadas.

**Problema:**
- O comprador paga USDT na **Ethereum**, e o pedido é casado com o pagamento pelo **mesmo endereço nas duas chains** (`sale/webhook/service.py:81`) [medido].
- Um endereço Solana não casa com um endereço Ethereum, então essa regra quebra.

**Destino:** **Programa novo** pequeno. A assinatura vira ed25519, verificada pelo sysvar Instructions [externo]. O casamento passa a ser feito por id do pedido. A entrega vira SPL + ATA.

**Esforço:** **M–G**.

### 2.7 Assinatura PRO (PaymentProcessor v2)

**On-chain:** `0xf754…` em Polygon, com **106 usuários**. É um proxy por seletor cujo dono é a **hot wallet EOA `0xc421…`** [medido].

**Como funciona hoje:**
- O usuário dá `approve(MaxUint256)`.
- Um keeper KMS puxa o pagamento com `transferFrom`.
- Existem carteiras vinculadas, ofertas e promo.

**Onde aparece:**
- **web:** rota `/pro`, atrás da flag `pro_subscription`; o gás é estimado via Etherscan.
- **defi:** toda rota com `requiresPayment` lê o contrato ao navegar (cache de 60 s), o que coloca o contrato no **caminho crítico** da navegação.
- **Backend:** checkout e status; webhook Alchemy/QuickNode; indexador a partir de `last_synced_block`.

**Destino:** **Programa novo**.
- O allowance vira **delegate SPL**. O SPL só aceita **um delegate por conta de token**, e PRO e Radio cobram em USDT da mesma carteira [externo].
- Por isso a proposta é **fundir PRO e Radio num programa de assinatura só**.
- **Os 106 assinantes precisam autorizar de novo** [derivado].

**Esforço:** **G**.

**Legado:** v1 `0xB1d5…` (27 usuários) e o "dev em mainnet" `0xE65a…` (33 usuários) são aposentados.

### 2.8 PhilRadio (RadioSubscription)

**On-chain:** o proxy em uso é o `0x7502…`, com 1 usuário [medido].
- Esse proxy **não aparece em nenhum script de deploy**.
- O proxy que está no broadcast, `0xa110…`, é órfão.

**Keeper:** um cron do GitHub Actions roda a cada hora, aciona uma task ECS `renew_radio_subscriptions.py` e assina com KMS [medido].

**Onde aparece:**
- **defi:** só na web (fora do Capacitor). A "carteira de saque" valida endereço TRC-20 (Tron) e não envia nada [medido].

**Destino:** entra no programa único de assinatura (2.7). O keeper vira crank: o cron atual chamando a instrução do programa.

**Esforço:** **M**, contando junto com 2.7.

### 2.9 Airdrop (AirdropCampaign)

**On-chain** [medido]:
- Contrato `0xea58…`, com **1.168 campanhas e 1,49M PHL em escrow**.
- **Falha:** `addToWhitelist` não restringe quem chama.

**Onde aparece:**
- **web:** criar (sem flag), whitelist, claim (flag `claim_airdrops`), excluir.
- **defi:** criar, gerir e fazer claim.
- **Backend:**
  - `approveCampaign` / `addToWhitelist` com a chave local `CAMPAIGN_ADMIN_PRIVATE_KEY`;
  - webhook QuickNode;
  - `AirdropTxReconcileMonitor`;
  - o id on-chain é a chave do registro e o `uuid_to_bigint` é o userId.

**Já existe alternativa:** airdrop financiado em GP, que pula a chain (`airdrop/service.py:117-120`) [medido].

**Destino:** **Aposentar?** (decisão D4).
- Se aposentar: devolver o escrow e manter só o airdrop em GP.
- Se continuar: escrow PDA ou merkle distributor [externo].

**Esforço:** **G** se continuar.

### 2.10 Pagamentos conferidos por hash (anúncio, selo de verificação, taxa de claim) e doação

**Web:**
- Assina a transação, guarda os bytes, transmite e recupera depois, usando o **nonce** para detectar substituição [medido].
- Na Solana a tx **expira com o blockhash**, então essa recuperação tem de ser refeita [derivado].

**Backend:**
- `integrations/web3/transfer.py` é o verificador compartilhado (usado por `ad/payment` e pela sale).
- Existem **2 cópias inline**: `reward/claim/payment_verification` e `verification/service.py`.
- A doação grava o txHash **sem conferir**, e a rota responde 403 com GP ligado [medido].

**Destino:** **Padrão Solana**. Um verificador por rede: `getTransaction(finalized)` + diff de `pre/postTokenBalances` [externo]. A doação on-chain é aposentada.

**Esforço:** **M**.

### 2.11 Ponte GP → PHL e payout de embaixador

**Ponte GP → PHL:**
- Caminho: `POST /points/claims` → rewards-server `POST /claims` → `transfer` ERC-20.
- A hot wallet usa a chave local `PRIVATE_KEY`, com `nonce_manager` e lock global.
- A finalidade é de 64 blocos [medido].

**Embaixador:**
- `ambassador_treasury/client.py` transfere USDT com KMS.
- Trata o caso de "nonce superseded".

**Destino:** **Padrão Solana**. SPL `transferChecked` + ATA, assinado por uma chave Ed25519 no KMS (`ECC_NIST_EDWARDS25519` [externo]). O nonce some e entra a gestão de blockhash e priority fee.

**Esforço:** **M**. É **a única ponte GP → chain que sobrevive ao GP**, por isso é o melhor primeiro fluxo para provar a base.

### 2.12 Rewards legado (contrato Rewards)

**On-chain** [medido]:
- Proxy `0x3E41…`, cujo dono é a hot wallet `0xc421…`.
- O contrato faz o split 50/40/10 on-chain.

**Backend:**
- Os claims de referral, social, mensal e earnings já respondem 403 com GP ligado.
- O `ClaimConfirmer` roda como thread no rewards-server.

**Destino:** **Aposentar**. Antes do corte, é preciso liquidar as requests pendentes do V1.

### 2.13 Founders / Membership

**On-chain (mainnet):**
- `MembershipSale` `0xB4b7…`: 4 memberships.
- `MembershipCertificate` `0x66f0…`: 3 NFTs com trava de transferência.
- Os dois são UUPS, com o KMS como dono [medido].
- **Problemas de fonte:**
  - O Certificate está **fora do git**.
  - A impl do Sale em mainnet **não bate com nenhuma revisão do repo** [medido].

**Testnet:** `UnitSale`/`UnitSaleV2` + `OwnershipCertificate` estão só em Amoy e Sepolia.

**Backend:**
- KYC aprovado vira transação on-chain com KMS e Chainlink.
- O KYC e o mint **varrem todas as chains sem filtro de ambiente**, então a Ethereum mainnet é chamada até em dev [medido].
- Há também um webhook do Alchemy.

**Destino:** **Programa novo** (venda + KYC + referral) mais Metaplex Core com Freeze plugin para a trava. Pyth no lugar do Chainlink [externo].

**Esforço:** **G**.

### 2.14 Migração PHL → GIVE (give-swap) e registries

**give-swap** [medido]:
- `PHLGiveSwapLocked` v3 + `lGIVE` na Polygon, e `GiveClaim` na **BSC**.
- É um demo, com 5 posições.
- O `README`/`PLAN.md` estão obsoletos: o HANDOFF do próprio repo manda ignorá-los.

**Registries:** `AgreementRegistry` + `TermsOfUseRegistry` (assinatura EIP-191 por carteira).

**Destino:** depende de **D1 (PHL ou GIVE)**. Os registries viram um programa mínimo, ou ficam off-chain como prova histórica [derivado].

**Esforço:** **P** cada.

### 2.15 StablePool, Lending, PHLD

**Lending WBTC/WETH/XRP:** 3 mercados em prod, **vazios** (0/0/0) [medido]. O front troca os rótulos dos mercados WETH e XRP.

**stablePool e PHLD:** contratos **sem código-fonte**, cujo dono é uma EOA com delegação EIP-7702 [medido]. O NestJS monitora outro StablePool (`0xb739…`), diferente do que o defi usa (`0x95A8…`).

**Destino:** **Aposentar** o lending. StablePool e PHLD: **investigar antes de decidir**.

### 2.16 Onramper e WalletConnect

**Onramper:**
- Hoje só trabalha com ETH, BSC e Polygon.
- A rota de assinatura recusa endereços que não sejam `0x`.
- Destino: config `networkWallets=solana:<addr>` [suposição: o Onramper suporta Solana].
- Esforço: **P**.

**WalletConnect / Reown:**
- Hoje só usa o namespace `eip155`.
- Destino: namespace `solana:` [externo].
- Esforço: **P–M**.

---

## 3. Infraestrutura transversal (afeta todos os fluxos)

| Item | Hoje [medido] | Na Solana |
|---|---|---|
| **Signers** | KMS secp256k1 (MembershipSale, Radio keeper, PP keeper, embaixador, founders); chaves locais `CAMPAIGN_ADMIN_PRIVATE_KEY`, `SALE_SIGNER_PRIVATE_KEY`, `PRIVATE_KEY` (rewards-server); hot wallet `0xc421…` é **dona** do Rewards e do PP v2 | chaves Ed25519 no KMS [externo]; admin dos programas via Squads (multisig) [externo]; separar chave de cotação de hot wallet de entrega |
| **Jobs** | 6 monitores in-process (`main.py:116-122`), cron hourly do Radio no GitHub Actions, ClaimConfirmer, ledger do backoffice, backfills | os mesmos jobs, com `getSignatureStatuses` / `getSignaturesForAddress`; crank = cron chamando instrução |
| **Webhooks** | QuickNode Streams (sale, airdrop), Alchemy (founders, PP/Radio), HMAC por provedor | Helius ou QuickNode Solana [externo]; eventos Anchor saem dos logs `Program data:` |
| **Indexação** | `get_logs` por faixa, `last_synced_block`, 64/60 blocos de finalidade | cursor por assinatura ou slot; commitment `finalized` |
| **Nonce e gás** | `nonce_manager.py`, `gp_claims.nonce`, `ambassador_payouts.nonce`, EIP-1559 `fee_history` | some; entra blockhash recente + priority fee + reenvio idempotente por assinatura |
| **ATA** | não existe | toda transferência para carteira nova cria ATA (rent pago por quem envia): custo operacional novo [externo] |
| **Dados** | ~27 colunas com endereço ou hash; `varchar(42/66)`, `String(42)` no rewards-server; sem coluna de rede; índice único `uq_gp_claims_wallet_month` | coluna `chain` + tamanhos maiores (endereço 44, assinatura 88) + migração dos dados já gravados |
| **Env vars** | 24 obrigatórias de chain no philsocial-api (a app não sobe sem elas) + rewards-server + backoffice | conjunto paralelo Solana (RPC, program ids, mints, chaves) |
| **Config de rede** | defi: `chain.ts` com presets por rede, `CHAIN_NAME='polygon'`, 142 literais; web: `metadata.json` com RPCs (**QuickNode com chave no bundle**) | registry de rede único por app; RPC atrás de proxy |
| **Validação/unidades** | regex `0x` em ~9 lugares no backend + vários no web/defi; `parseUnits` em 15 arquivos no web; decimais fixos no pagamento de anúncio | um módulo por app; decimais lidos do mint |

---

## 4. O que precisa ser resolvido antes de migrar (não é código, é governança)

1. **Sem código-fonte:** PHL, PHLD, stablePool, swapIntermediate e BalanceProxy [medido].
2. **Fora do git:** PHLSizedFeeHook, MembershipCertificate, TermsOfUseRegistry, AmbassadorVault, GivetFoundingPartner.
3. **Divergência com o repo:** a impl do MembershipSale em mainnet não bate com nenhuma revisão; o proxy do Radio em uso não está em nenhum broadcast.
4. **Donos que são EOA:** PHL (`0x1eFE…`), Rewards e PP v2 (`0xc421…`, a hot wallet do backend), Lending (`0xB8BB…`), stablePool/PHLD (`0x31eb…`). Na Solana o certo é Squads; aqui já seria Safe.
5. **Furo no AirdropCampaign:** `addToWhitelist` aberto para qualquer chamador.
6. **Segredos expostos:** QuickNode com chave no bundle do web e no default do rewards-server; credenciais `rpc:rpc@` de nós BTC no `metadata.json` do defi.

---

## 5. Resumo por destino

| Destino | Itens |
|---|---|
| **Aposentar** [derivado] | Rewards legado, doação on-chain, Lending, BalanceProxy, V4Quoter, PP v1 e dev, Radio `0xa110…`, mocks e MembershipSaleTest, staking BSC (morto no web), código morto (`hdwallet.ts`, `Provider.ts`, `WalletService.sendTransaction`, cancelar tx, Phil Ads no defi) |
| **Aposentar?** (decisão de produto) | Airdrop on-chain (já existe GP), StablePool, PHLD, give-swap/GIVE |
| **Padrão Solana** | mint SPL, carteira/derivação, saldos/histórico, envio, Jupiter, verificador de pagamento, ponte GP→PHL, embaixador, Onramper, WalletConnect, registries (Memo ou mínimo), NFT (Metaplex Core) |
| **Programa novo** | (1) Assinatura PRO+Radio, (2) Venda PHL, (3) Founders/Membership, (4) regras da pool, se não couber em Token-2022; e (5) Airdrop, se não for aposentado |

---

## 6. Decisões que travam o plano

| # | Decisão | O que destrava |
|---|---|---|
| D1 | Token na Solana: PHL ou GIVE? | mint, snapshot, give-swap, listagens |
| D2 | Mecanismo de migração de saldo (snapshot + claim com prova do endereço Solana?) | 2.1, holders, CEX |
| D3 | Decimais (máximo 9) | todas as escalas 1e18 |
| D4 | Aposentar Airdrop on-chain, StablePool, PHLD? | número de programas |
| D5 | Quem paga taxa e rent (fee payer patrocinado?) | UX de envio, ATA, custo operacional |
| D6 | Regras da pool: manter fee por tamanho? (define Token-2022 ou AMM próprio) | 2.5 |
| D7 | Carteiras importadas por chave privada: forçar carteira nova? | 2.2 |

---

## 7. Perguntas para o time

- O `NEXT_PUBLIC_PRO_DASHBOARD_URL` aponta para o phil-defi?
- Quais são os valores reais das flags em prod (`buy_phl`, `buy_with_card`, `claim_airdrops`, `pro_subscription`)? O repo só tem `.env.sample`.
- Onde está o código do PHL, do hook e do MembershipCertificate?
- O backend NestJS (`philcoin-phl/backend`) é só do app mobile?
