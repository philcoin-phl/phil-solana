# Estudo de migração EVM → Solana — phil-web e phil-defi

*23/nov/2026 · estudo inicial*

**Legenda de procedência:** **[medido]** = lido no código ou em resposta de RPC nesta análise · **[derivado]** = conta feita sobre algo medido · **[externo]** = como a Solana ou um fornecedor funciona, não está no código Phil · **[suposição]** = precisa confirmar.

**O que foi analisado** (para não reler à toa):

| Repo | Versão | Papel |
|---|---|---|
| `philsocial-web` (o "phil-web") | `origin/develop` 86124404, 17/nov | Next.js, carteira embutida e features sociais pagas em cripto |
| `phil-defi` | `origin/develop` 12acdc6, 17/nov | Vue 3 + Ionic + Capacitor: PRO, Radio, swap, airdrop, staking, lending |
| `philsocial-api` | `origin/develop` 5cdc4035, 18/nov | Backend que confere pagamentos, assina com KMS e roda keepers |
| `rewards-server` | `feat/gp-claims-endpoint` f6da1b1, 18/nov | Faz o pagamento do claim GP → PHL |
| `phil-contracts(-radio)`, `rewards-contracts`, `payment-processor`, `give-swap-contracts` | branches locais mais recentes | Contratos Solidity |

O app mobile (`philsocial-app`) ficou fora, porque passa a usar só Givet Points.

---

## 1. Resumo em 6 pontos

1. **A Solana não começa do zero nos frontends.** Os dois apps já têm uma rede que não é EVM funcionando, a **Endless** (chaves Ed25519, igual à Solana), atrás de uma interface por rede **[medido]**: web `ChainClient.ts:25-105`, defi `services/blockchains/*`. O phil-web já tem a derivação SLIP-0010 (`Endless/slip10.ts`); para a Solana basta trocar o caminho para `m/44'/501'/0'/0'` **[externo]**. **A frase-semente atual do usuário serve na Solana**, então ninguém precisa fazer backup novo **[derivado]**.
2. **O código Solana que já existe no phil-defi não serve como base.** Ele só mostra saldo e transfere SOL, e está **quebrado na carteira embutida**: o endereço gravado para a Solana é o `0x` da EVM (`WalletStore.ts:644-653`, conferido) **[medido]**. Não toca em PHL nem em nenhuma feature paga.
3. **O trabalho pesado está nos contratos e no backend, não nas telas.** Sete funcionalidades precisam virar programa Solana ou trocar de padrão: PRO (PaymentProcessor), Radio, pool PHL em Uniswap v4 com hook, airdrop (Campaigns), Founders/UnitSale, Sale, e os pagamentos do backend (claim GP, embaixador).
4. **O PHL precisa de no máximo 9 casas decimais na Solana.** O supply on-chain é 5.000.000.000 com 18 casas **[medido, RPC Polygon]**. O saldo de token SPL é um `u64` **[externo]**: com 18 casas o máximo representável é 18 PHL, com 9 casas é 18,4 bilhões **[derivado]**. Toda conversão de unidades nos três repos depende disso.
5. **O banco hoje quebraria endereços Solana.** Endereços são gravados em minúsculas (`wallet/account/service.py:21`, `GpClaims.py:29`) e algumas colunas são `String(42)` e `String(66)` **[medido]**. Base58 diferencia maiúsculas de minúsculas, o endereço tem 32 a 44 caracteres e a assinatura de transação tem cerca de 88 **[derivado]**.
6. **A custódia do servidor não precisa mudar de modelo.** O AWS KMS aceita chave Ed25519 (`ECC_NIST_EDWARDS25519`) e existe o pacote `@solana/keychain-aws-kms` **[externo, docs AWS]**. O signer KMS secp256k1 atual (`founder/kyc/kms_signer.py`) ganha um irmão; não precisa virar hot wallet.

**Conclusão para "deixar a base pronta":** dá para fazer agora, sem tocar na Solana, uma **Fase 0** que tira as premissas de EVM do banco, das validações e das interfaces (seção 5). Ela custa pouco, não muda nada para o usuário e transforma a migração futura em "escrever os adaptadores Solana" em vez de "caçar `0x` em 60 arquivos".

---

## 2. Decisões que travam o resto (de negócio, não de código)

| # | Decisão | Por que trava | Dado que já temos |
|---|---|---|---|
| D1 | **Qual token vai para a Solana: PHL ou GIVE?** | Já existe uma migração **PHL → GIVE** em curso: escrow na Polygon mais relayer entregando GIVE nativo na "Give Blockchain", uma L1 EVM (`give-swap-contracts/PLAN.md:35-74`) **[medido]**. Duas migrações paralelas para o mesmo holder é risco de produto. | O RPC da Give Blockchain está fora do ar, NXDOMAIN (`PLAN.md:283`) **[medido no doc]** |
| D2 | **Como o saldo atravessa:** burn/escrow na Polygon + mint na Solana via relayer próprio, ou bridge de mercado (Wormhole NTT etc.) | Define se existe um contrato de migração e quem opera o relayer | O padrão "escrow + relayer" **já foi desenhado e auditado** no give-swap (Option A). Pode ser reaproveitado, mudando só o destino. Diferença: o endereço Solana **não é** o mesmo da EVM, então o usuário precisa informar e provar o endereço de destino **[derivado]** |
| D3 | **Casas decimais do PHL SPL:** 9, 8 ou 6 | Toda conversão `parseUnits` / `to_wei` | Teto de 9 casas (ponto 4 do resumo) |
| D4 | **O que morre com o GP em vez de migrar** | Cada contrato aposentado é um programa Solana a menos para escrever e auditar | Lista de candidatos na seção 3 |
| D5 | **A plataforma paga a taxa do usuário (fee payer)?** | Na Solana o pagador da taxa pode ser outra conta **[externo]**. O backend pode patrocinar a transação, e o usuário não precisa ter SOL. Isso substitui toda a UI de gás. | Hoje o defi tem gás em 29 arquivos **[medido]** |

---

## 3. Mapa por funcionalidade: o que existe e o destino

Destinos possíveis: **Reescrever** (programa Anchor novo) · **Padrão pronto** (usar algo que já existe na Solana) · **Aposentar?** (candidato a morrer com o GP; a decisão é do produto).

| Funcionalidade | Onde está hoje | Quem usa | Destino sugerido | Tamanho |
|---|---|---|---|---|
| Carteira embutida: criar, importar, enviar, saldo | web `WalletService.ts`, `EVMClient.ts`; defi `WalletStore.ts`, `ethereum.ts` | web, defi | **Padrão pronto**: `SolanaClient` no molde do `EndlessClient`, derivação `m/44'/501'` da mesma frase, SPL + ATA | M |
| Saldos e histórico | BalanceProxy (multicall), Etherscan V2, `getLogs` | web, defi | **Padrão pronto**: `getTokenAccountsByOwner`, `getSignaturesForAddress` ou um indexador (Helius etc.) **[externo]** | M |
| **Assinatura PRO** (PaymentProcessor) | ABI de 2485 linhas; `registerWithPlan`, keeper com `transferFrom` | web, defi (gate de entrada), backend lê | **Reescrever.** Cobrança recorrente vira *delegate* SPL + programa. O SPL só aceita **um delegate por conta de token** **[externo]**, o que conflita com outros approves | G |
| **PhilRadio** (RadioSubscription) | `subscribe(uuid,tier,plan)` + keeper `processPayments` via KMS | defi, backend | **Reescrever.** Mesmo padrão do PRO. Vale juntar os dois num programa só | M |
| **Pool PHL/USDT** (Uniswap v4 + hook: mínimo por venda, teto diário, taxa de venda dinâmica, Permit2) | web `phlPool*`, defi `PhlPool.ts`, `usePhlPoolSwap.ts` | web, defi | **Padrão pronto + regra própria.** Pool numa AMM Solana (Raydium, Orca, Meteora) **[externo]**. As regras do hook precisam de um programa próprio na frente da pool, ou Token-2022 transfer hook (que pega **toda** transferência, não só venda) **[externo]** | G |
| Swap agregado (1inch) | rotas `/api/swap/*`, `oneInch.ts` | web, defi | **Padrão pronto**: Jupiter **[externo]** | P |
| **Airdrop** (Campaigns) | `approve` → `proposeCampaign`; backend `approveCampaign` / `addToWhitelist` | web, defi, backend | **Aposentar?** Já existe airdrop financiado em GP (`airdrop/service.py:117-122`) **[medido]**. Se continuar on-chain: merkle distributor **[externo]** | M |
| **Founders / UnitSale + certificado NFT** | `UnitSaleV2` (Chainlink), `OwnershipCertificate` ERC-721; KYC via KMS | backend (+ front de founders) | **Reescrever** (venda + Metaplex). Oráculo: Pyth/Switchboard no lugar de Chainlink **[externo]** | G |
| **Sale de PHL** (quote EIP-712 + entrega ERC-20) | `sale/quote`, `sale/webhook`, `sale/recovery` | backend, `phl-sale` | **Reescrever**: assinatura Ed25519 no lugar do EIP-712 e entrega SPL | M |
| **Claim GP → PHL** | `rewards-server/gp_claims.py` (`transfer` de PHL da hot wallet) | backend | **Trocar pagador**: transferência SPL assinada por KMS Ed25519. É a **única ponte GP → chain que continua viva** **[medido]** | M |
| Payout de embaixador | `ambassador_treasury/client.py` (`transfer` ERC-20 via KMS) | backend, defi | **Trocar pagador** (mesmo pagador SPL do item acima) | P |
| Pagamento conferido por txHash (anúncios, taxa de KYC, claim-payment) | `integrations/web3/transfer.py`: um padrão copiado 3× | web, backend | **Padrão pronto**: conferir transferência SPL na transação. Fazer **um** verificador por rede | M |
| Doação a causa | grava txHash **sem conferir** (`cause/donation/service.py:20-36`) | web | Já é GP quando a flag está ligada. **Aposentar** o caminho on-chain | P |
| Rewards legado (`createTicketAndClaim`) | rewards-server + `RewardsLibraryV2` | backend | **Aposentar**: já bloqueado pelo `require_legacy_onchain` com GP ligado **[medido]** | — |
| StablePool ("staking" USDC/USDT) e Lending WBTC/WETH/WXRP | defi `StablePool.ts`, `WBTCLanding.ts` | defi | **Aposentar?** Protocolos próprios; reescrever é o item mais caro de todos | G |
| Staking PHL na BSC | só leitura | web | **Aposentar?** ou continua lendo a BSC | P |
| WalletConnect / Reown | só `eip155` | web, defi | **Padrão pronto**: namespace `solana:` (`solana_signTransaction`, `solana_signMessage`) **[externo]** | P |
| Onramper | redes `ethereum`, `bsc`, `polygon`; rota de assinatura recusa endereço que não começa com `0x` | web, defi | **Config**: incluir a rede Solana e tirar a regex `0x` | P |
| Ponte phil-web → phil-defi | envia mnemônico cifrado + endereços EVM/Endless, **sem Solana** | web, defi | **Config**: incluir o endereço Solana | P |

**[derivado]** Se D4 aposentar Airdrop on-chain, StablePool, Lending, Rewards legado e Staking BSC, sobram **4 programas Solana para escrever**: Assinaturas (PRO + Radio), regras da Pool, Founders/UnitSale e Sale. O resto é padrão pronto ou configuração.

---

## 4. O que muda em cada camada

### phil-web (philsocial-web)
- **Já ajuda:** a interface `ChainClient` com `secretType`, a Endless como segunda rede, `slip10.ts`, e as chaves cifradas por PIN (PBKDF2 600k + AES-GCM) já agnósticas de rede **[medido]**.
- **Vazamentos de EVM na interface:** `ChainClient.ts:1-10` importa tipos do `EVMClient` (`gasPrice`, `nonce`, `EtherscanTransaction`). A Endless finge o formato Etherscan (`EndlessClient.ts:401`).
- **19 arquivos de feature chamam `EVMClient` / `createPolygonClient` direto**, sem passar pela interface (ads, airdrop, my-wallet, pro).
- **Identidade:** `POST /v2/wallets` registra **só o endereço EVM** (`walletRegistrationService.ts:11-22`). Carteira importada **por chave privada** não consegue derivar Solana (`WalletService.ts:61-72`). É preciso definir o que acontece com esses usuários.
- Regex de endereço `0x` e de hash em ~8 arquivos; `parseUnits` / `formatUnits` em 15 arquivos; decimais fixos no pagamento de anúncio (`adPaymentService.ts:316-363`).

### phil-defi
- **Já ajuda:** despacho por nome de rede, `AssetsMetadata.json` por rede, tabelas SQLite agnósticas, CSP já liberando `*.solana.com` **[medido]**.
- **Literal `'polygon'` nas features pagas:** `useRadioSubscription.ts:123,152,199`, `usePayments.ts:266`, `useStablePool.ts:350`, e `CHAIN_NAME = 'polygon'` em `chain.ts:177`.
- **Calldata montada à mão** (parsers por contrato) e fluxo "tx hex sem assinatura → assina" é tudo EVM.
- Código Solana existente: **descartar ou corrigir**. Os wrappers de `hdwallet.ts:224-342` não têm chamador; `buildTransaction` monta a transação sem `recentBlockhash` (`solana.ts:166-227`) **[suposição: falha ao enviar; não foi executado]**.

### Backend (philsocial-api + rewards-server)
- **Já ajuda:** ledger GP inteiro off-chain, flag `GIVET_POINTS` desligando os fluxos on-chain legados, login por Cognito (sem login com carteira), e *ports* já desenhados (`Web3Provider`, `PhlTokenProvider`, `AmbassadorTreasuryProvider`, `OnchainSubscriptionProvider`, `RewardsTicketProvider`) **[medido]**. Hoje vazam conceitos EVM (`from_block`, `nonce`, `uuid_to_bigint`).
- **Dados:** lowercase de endereço, `String(42)` / `String(66)`, `last_synced_block` (na Solana vira *slot*), `price_e18`.
- **Signers:** KMS secp256k1 (embaixador, Radio, Founders) e duas chaves locais (`CAMPAIGN_ADMIN_PRIVATE_KEY`, `SALE_SIGNER_PRIVATE_KEY`), além do `PRIVATE_KEY` do rewards-server.
- **Indexação:** webhooks QuickNode/Alchemy com formato de log EVM e `get_logs` por faixa de blocos. Na Solana a fonte vira webhooks de transação (Helius ou similar) e o *commitment* (`confirmed` / `finalized`) substitui o "N confirmações" **[externo]**.

---

## 5. Fase 0: "base pronta", sem tocar na Solana

São mudanças que **não mudam nada para o usuário hoje**, rodam em EVM e removem as premissas de rede. Estão em ordem de valor/custo.

### Backend (fazer primeiro: dado errado gravado agora vira migração de dado depois)
| # | Mudança | Onde |
|---|---|---|
| B1 | Parar de converter endereço para minúsculas. Normalizar **por rede** (EVM: checksum; Solana: como veio) | `wallet/account/service.py:21`, `rs/.../GpClaims.py:29`, `luffa/repository.py:17`, GSI Dynamo do KYC |
| B2 | Aumentar as colunas: endereço → 64, tx_hash → 128 | `gp_claims.user_address` String(42) e `tx_hash` String(66) (`Tickets.py:75,79`); `causes_donations.tx_hash` (`cause/orm.py:136`); `referral.tx_hash` (`referral/orm.py:24`) |
| B3 | Coluna `chain` em todo lugar que guarda endereço ou tx_hash e ainda não tem | `wallet_accounts`, `gp_claims`, airdrops (`onChainId` sem rede), doações. Inclui o índice único `uq_gp_claims_wallet_month` |
| B4 | **Um** módulo de validação de endereço/hash por rede, no lugar das regex espalhadas | `wallet/account/schemas.py:7`, `points/claim/constants.py:35`, `rewards_ticket/constants.py:9`, `payment_verification/service.py:34`, `wallet/token/constants.py:9` |
| B5 | **Um** verificador de pagamento (port + implementação EVM), usado por anúncios, claim-payment e taxa de KYC | hoje é cópia em `ad/payment`, `reward/claim/payment_verification`, `verification/service.py` |
| B6 | Conversão de valores pelo `decimals` do token, nunca `to_wei(...,"ether")` | `rs/gp_claims.py:168` |
| B7 | **Prova de posse ao vincular carteira** (assinatura de mensagem). Já é necessário hoje e o desenho já serve às duas redes (EVM `personal_sign` / Solana `signMessage`) | `wallet/account/routes.py:14-21`, link por QR (`link/service.py:24-40`). Hoje o payout do GP confia num endereço só declarado pelo usuário |

### phil-web
| # | Mudança | Onde |
|---|---|---|
| W1 | Tirar os tipos EVM da interface `ChainClient` (taxa e histórico em formato neutro) | `ChainClient.ts:1-10`, `EVMClient.ts:112-200` |
| W2 | Fazer os fluxos que **vão sobreviver** passarem pela interface, em vez de chamar `EVMClient` direto | os 19 arquivos de feature |
| W3 | Registrar **todos** os endereços do usuário com rede (EVM + Endless hoje, Solana amanhã) | `walletRegistrationService.ts`, `WalletSetupScreen` |
| W4 | Juntar validação de endereço/hash e conversão de unidades num lugar só | ~8 + 15 arquivos |

### phil-defi
| # | Mudança | Onde |
|---|---|---|
| D1 | **Corrigir ou esconder a Solana:** hoje ela aparece no seletor em mainnet com o endereço errado | `WalletStore.ts:644-653`, `TopSelector.vue` |
| D2 | Tirar o `'polygon'` literal das features e ler a rede de config | `useRadioSubscription.ts`, `usePayments.ts`, `useStablePool.ts`, `chain.ts:177` |
| D3 | Validação de endereço centralizada (hoje em 6 arquivos) | `chain.ts:45`, `address.ts`, `onramper.ts`, `PayoutAddressCard.vue`… |
| D4 | Ponte com o phil-web passando a levar o endereço Solana | `walletBridge.ts`, `usePhilsocialWalletConnect.ts` |
| D5 | Limpeza: `bip32` sem uso, `swapExactUSDTForPHL`, wrappers Solana mortos, `campaignsAbi.json` | — |

### Prova de conceito (a única tarefa que toca Solana, em devnet)
| # | O quê | Por quê |
|---|---|---|
| S1 | Mint PHL de teste com 9 casas, chave KMS Ed25519, e o rewards-server pagando um claim GP em SPL na devnet | É o caminho mais simples de ponta a ponta. Valida KMS, decimais, banco (B1-B3) e confirmação por commitment, sem nenhum programa Anchor |

---

## 6. Depois da Fase 0: ordem sugerida da migração

1. **Decisões D1-D5** fechadas.
2. **Carteira + saldo + envio** nos dois fronts (`SolanaClient` no molde do Endless) + WalletConnect `solana:` + Onramper Solana.
3. **Pagadores do backend** (claim GP, embaixador) em SPL via KMS Ed25519.
4. **Verificador de pagamento Solana** (anúncios, KYC, claim-payment).
5. **Programa de Assinaturas** (PRO + Radio), com auditoria. É o gate de entrada do defi, então precisa de convivência com a versão EVM (ler as duas redes até a última assinatura vencer).
6. **Token PHL**: mint + migração de saldos (D2) + **pool** com as regras do hook.
7. **Founders/UnitSale e Sale**, se continuarem.
8. Desligar os caminhos EVM.

---

## 7. Achados colaterais (valem agora, com ou sem Solana)

| Achado | Onde | Severidade |
|---|---|---|
| URLs QuickNode **com chave** embutidas no bundle do navegador | web `shared/wallet/blockchain/metadata.json:5,26,48` | Alta: trocar a chave |
| URL QuickNode com token como **default fixo no código** | `rewards-server/.../rewardsabi.py:167` | Alta: trocar a chave |
| Vínculo de carteira **sem prova de posse**, e o payout do GP paga nesse endereço | `wallet/account/routes.py:14-21` | Alta (ver B7) |
| Doação com txHash gravada **sem conferir** | `cause/donation/service.py:20-36` | Média (bloqueado com GP ligado) |
| Claim-payment e taxa de KYC não ligam o **remetente** ao usuário | `payment_verification/service.py:129-185`, `verification/service.py:128-175` | Média |
| Keystore do defi protegido por **PIN de 4 dígitos** (10 mil combinações) | `hdwallet.ts:13-16` | Média |
| Defi usa **USDC.e** (bridged) e o web usa o **USDC nativo** | `defi chain.ts:79-88` vs web `AssetsMetadata.json:29` | Baixa, mas pesa ao mapear stables para SPL |

---

## 8. Perguntas em aberto

1. A migração PHL → GIVE (give-swap) continua? Se continua, qual token vai para a Solana?
2. StablePool, Lending e Airdrop on-chain continuam existindo depois do GP?
3. O claim GP → PHL continua no app mobile? Se o app "não tem blockchain", quem recebe o PHL e em qual carteira?
4. O que fazer com usuários do phil-web que importaram carteira **só por chave privada**? Sem frase-semente, não dá para derivar o endereço Solana.
5. Onde roda o keeper do Radio (`process_payments`)? Ele não tem chamador dentro de `app/` **[medido]**; **[suposição]** é um job externo.
