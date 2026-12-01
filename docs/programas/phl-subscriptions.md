# phl_subscriptions

Programa Anchor único com os dois produtos de assinatura recorrente: **PRO** (porte do `PaymentProcessorLibrary.sol` + `Proxy.sol`) e **PhilRadio** (porte do `RadioSubscription.sol`).

- Program id (devnet, não deployado): `9iEcAeYpenj7pBCWpetaTG3rBDWk5zro4zYRcicLgNKd`
- Pasta: `programs/phl-subscriptions`
- Testes: `cargo test -p phl-subscriptions` (LiteSVM, 8 testes)

## Por que um programa só

Uma conta de token SPL aceita **um** delegate. PRO e Radio cobram USDT da mesma carteira. Os dois produtos usam a mesma PDA delegate (`["delegate"]`), então uma aprovação só cobre as duas assinaturas.

## Cobrança recorrente

1. O assinante faz `approve` (SPL) na conta de token dele, com a PDA `["delegate"]` como delegate e o valor que quiser autorizar.
2. O keeper chama `pro_process_payment` / `radio_process_payment`.
3. Quando o pagamento vence, o programa assina como delegate e faz `transfer_checked` direto para as contas de token da carteira executiva e da carteira de desenvolvimento.

"Allowance" vale `delegated_amount` quando o delegate da conta é a PDA, e zero em qualquer outro caso. Os motivos de skip são os mesmos do Solidity (`LowAllowance`, `LowBalance`, `NotDue` etc.). O skip emite o evento `*PaymentSkipped` e a transação **não** reverte.

As cobranças pedidas pelo próprio usuário (registro anual, upgrade, `pay_self`, `radio_subscribe`) também passam pelo delegate. O front monta a transação `approve + instrução`, como no EVM (`approve` → `register`).

Funciona com SPL Token e Token-2022 (`token_interface`).

## PDAs

| Seeds | Conta | Origem no Solidity |
|---|---|---|
| `delegate` | sem dados, autoridade das transferências | `address(this)` do allowance |
| `pro_config` | `ProConfig` (admin, keeper, base_token, recebedores, preços, períodos, circuit breaker, contadores) | `PaymentStorage` |
| `pro_token, mint` | `ProPaymentToken` (status, decimals, is_base, `last_alt_amount`) | `_tokenRegistry` + `_lastAltAmountPerUser` |
| `pro_user, id_le` | `ProUser` (+ `external_user_id`, `wallet_count`) | `_users`, `_externalIds` |
| `pro_uuid, sha256(uuid)` | `ProUuidIndex` | `_uuidToUserId` |
| `pro_wallet, wallet` | `ProWalletLink` (`user_id`, 0 = desvinculada) | `_walletToUserId` + `_userWalletSet` |
| `pro_pending_link, id_le, wallet` | `ProPendingLink` | `_pendingWalletLinks` |
| `pro_free_uuid, sha256(uuid)` / `pro_free_wallet, wallet` | `ProFreeFlag` | `_freeUUID` / `_freeWalletPreApproved` |
| `pro_date_offer, id_le` | `ProDateOffer` | `_dateOffers` |
| `pro_promo_offer, id_le` / `pro_promo_code, sha256(code)` | `ProPromoOffer` / `ProPromoCodeIndex` | `_promoCodeOffers` / `_promoCodeByHash` |
| `pro_promo_usage, id_le, sha256(code)` | `ProPromoUsage` | `_usedPromoCodes` |
| `radio_config` | `RadioConfig` (owner, keeper, mint, recebedores, bps, períodos, preços[tier][plan], paused) | storage do contrato |
| `radio_user, id_le` | `RadioUser` | `_users`, `_externalIds` |
| `radio_uuid, sha256(uuid)` | `RadioUuidIndex` (`user_id`, `free_preapproved`) | `_userIdByUUIDHash` + `_freeUUIDHashes` |

`keccak256` virou `sha256` (syscall nativo da Solana). O hash só serve de seed.

**O cliente passa o hash.** Toda instrução cuja PDA depende de UUID ou código promo recebe `external_user_id_hash: [u8; 32]` ou `promo_code_hash: [u8; 32]`, que é o `sha256` dos bytes UTF-8 da string. O motivo é que o resolvedor de PDA do IDL não avalia chamada de função sobre argumento.
- A string crua só vai junto quando é gravada ou emitida em evento: `pro_register`, `pro_import_user`, `radio_subscribe` e `radio_subscribe_free_for`. Nesses casos o programa confere `sha256(string) == hash` e, se não bater, falha com `ExternalUserIdHashMismatch`.
- `pro_set_free_uuid`, `pro_link_wallet`, `radio_set_free_by_uuid`, `pro_create_promo_offer` e `pro_use_promo_code` recebem só o hash. O texto do código promo não fica on-chain, só o hash dele.

## PaymentProcessor v2 → instruções

| Solidity | Instrução | Quem assina |
|---|---|---|
| `init` | `pro_initialize` | deployer (paga o rent) |
| `updateConfig` | `pro_update_config` (também troca o keeper) | admin |
| `setCircuitBreaker` | `pro_set_circuit_breaker` | admin |
| `addPaymentToken` | `pro_add_payment_token` | admin |
| `setPaymentTokenStatus` | `pro_set_payment_token_status` | admin |
| `setFreeByUUID(string[])` | `pro_set_free_uuid` (1 por UUID) | admin |
| `setFreeByWallets(address[])` | `pro_set_free_wallet` (1 por carteira) | admin |
| `setUserFreeStatus(ids[])` | `pro_set_user_free` (1 por usuário) | admin |
| `batchImport(...)` | `pro_import_user` (1 por usuário) | admin |
| `finalizeImport` | `pro_finalize_import` | admin |
| `setAnnualPlan` | `pro_set_annual_plan` | admin |
| `createDateOffer` / `createPromoCodeOffer` | `pro_create_date_offer` / `pro_create_promo_offer` | admin |
| `setOfferStatus(id, isDate, active)` | `pro_set_date_offer_status` / `pro_set_promo_offer_status` | admin |
| `register` / `registerWithPlan` | `pro_register(uuid_hash, uuid, plan)` (plan 0 = `register`) | usuário |
| `setPaymentToken` | `pro_set_payment_token` | usuário |
| `changeSubscription` | `pro_change_subscription(plan)` (token novo = mint passado) | usuário |
| `approveWalletLink` / `revokeWalletLink` | `pro_approve_wallet_link` / `pro_revoke_wallet_link` | usuário |
| `linkWalletToUUID` | `pro_link_wallet` | carteira nova |
| `setPrimaryWallet` / `unlinkWallet` | `pro_set_primary_wallet` / `pro_unlink_wallet` | usuário |
| `cancel` / `resume` | `pro_cancel` / `pro_resume` | usuário |
| `paySelf` | `pro_pay_self` | usuário |
| `usePromoCode` | `pro_use_promo_code` | usuário |
| `processPayments` / `processPaymentsByIds` | `pro_process_payment(volatile_token, per_user_amount)` (1 por usuário; a carteira pagadora é o dono da conta `source`) | keeper ou admin |
| `Proxy.setImplementation` | upgrade authority do programa (`solana program deploy`) | upgrade authority |

## RadioSubscription → instruções

| Solidity | Instrução | Quem assina |
|---|---|---|
| `initialize` | `radio_initialize` (preços e períodos padrão iguais) | deployer |
| `subscribe` | `radio_subscribe` | usuário |
| `subscribeFreeFor` | `radio_subscribe_free_for` | owner |
| `changeSubscription` / `changeSubscriptionFor` | `radio_change_subscription` | primary wallet |
| `cancel` / `cancelFor` | `radio_cancel` | primary wallet |
| `resume` / `resumeFor` | `radio_resume` | primary wallet |
| `paySelf` / `paySelfFor` | `radio_pay_self` | primary wallet |
| `processPayments(ids[])` | `radio_process_payment` (1 por usuário) | keeper ou owner |
| `setPrices` / `setPeriods` / `setReceivers` / `setKeeper` | `radio_set_prices` / `radio_set_periods` / `radio_set_receivers` / `radio_set_keeper` | owner |
| `setFreeByUUID` / `setUserFreeStatus` | `radio_set_free_by_uuid` / `radio_set_user_free` | owner |
| `pause` / `unpause` | `radio_pause` / `radio_unpause` | owner |
| `transferOwnership` (Ownable) | `radio_transfer_ownership` | owner |
| `upgradeTo` (UUPS) | upgrade authority do programa | upgrade authority |

## O que mudou do EVM para a Solana, e por quê

- **Lotes viraram uma instrução por item.** Isso vale para `processPayments`, `batchImport`, `setFree*` e `setUserFreeStatus`. Cada usuário exige as próprias contas, e o keeper agrupa várias instruções numa transação. O skip (`NOT_REGISTERED`) virou erro de conta. Usuário inexistente faz a transação falhar, então o keeper deve mandar uma transação por usuário ou simular antes.
- **Variantes `*For` do Radio fundidas.** No Solidity, `cancel` e `cancelFor` (e as outras do par) escolhem o usuário por `msg.sender` ou por UUID, e sempre exigem que o signer seja a primary wallet. Aqui o cliente passa a conta do usuário e o programa confere `primary_wallet == signer`. O índice `userIdByWallet` do Radio não foi portado: a busca por carteira é `getProgramAccounts` com memcmp em `primary_wallet`.
- **PRO ganhou o papel `keeper`.** No Solidity só o admin cobra. Aqui cobram o keeper ou o admin, e o admin troca o keeper via `pro_update_config`.
- **`last_alt_amount` (preço do token volátil).** Só é gravado no registro do token da conta processada (`mint == volatile_token`). No Solidity ele grava `_lastAltAmountPerUser[volatileToken]` mesmo que nenhum usuário do lote use esse token.
- **Desconto da oferta consumido só quando a cobrança acontece.** No Solidity, `_applyDiscountIfEligible` decrementa `remainingDiscountedPayments` antes do teste de allowance e saldo, e o skip não reverte. Resultado: o usuário perde o desconto sem pagar. Isso foi corrigido de propósito.
- **Ofertas como contas.** A conta da oferta ativa do usuário (`date_offer` ou `promo_offer`) é obrigatória na cobrança quando ele tem desconto pendente (`ActiveOfferAccountMissing`). No registro, as ofertas por data candidatas vão em `remaining_accounts`, em ordem de id, e vale a primeira ativa dentro da janela.
- **`init` do PRO não registra o alt token.** `alt_token` é gravado na config. O registro é feito com `pro_add_payment_token(is_base = false)`.
- **Contas de destino.** O programa confere que `executive_destination.owner` e `development_destination.owner` são as carteiras da config, e que o mint é o do pagamento. A carteira pagadora precisa ser o dono da conta `source` (`InvalidWallet`).
- **Erros de conta inexistente.** Exemplos: wallet sem vínculo, código promo inexistente, link pendente nunca aprovado. Saem como `AccountNotInitialized` do Anchor, não com o nome do erro do Solidity.
- **Inicialização.** `pro_initialize` e `radio_initialize` aceitam o primeiro chamador. O script de deploy deve chamá-las logo após o deploy.
- **Views** (`getUser*`, `pageDueUsers`, `isPaymentDue`, `getConfig`...) não viram instrução. São lidas das contas: `fetch` ou `getProgramAccounts`.
- **Eventos.** Ficaram só os de cobrança, registro e mudança de plano (`*UserRegistered`, `*PaymentTaken`, `*PaymentSkipped`, `*SubscriptionChanged`). O resto do estado se lê nas contas.

## O que ficou de fora

- `Proxy.setImplementation` e o `upgradeTo` (UUPS) do Radio: no lugar deles entra a upgrade authority do programa.
- `renounceOwnership` (Ownable): não é usado e deixaria o Radio sem dono.
- `receive()` do Proxy: o programa não recebe SOL.
- Funções só de leitura (views).
