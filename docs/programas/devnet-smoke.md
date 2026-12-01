# Smoke test na devnet

Inicialização e teste ponta a ponta de `phl_airdrop`, `phl_sale`, `phl_pool`, `phl_membership` e `phl_subscriptions` na devnet, em 30/nov/2026. Endereços em `deployments/devnet.json`.

## O que foi inicializado

Admin/owner de tudo: carteira dev `9zaDnB5GBfWdrLFijnxMM6AhgFkdJdUEq5EvaTiohRYd` (`~/.config/solana/id.json`).

- **USDT de teste**: `3xLsk4gbTkwRwRhX4of16Nx2bJXV72VbChHPnZUERQ69` (SPL Token clássico, 6 decimais, authority = carteira dev), 1.000.000 USDT na ATA da carteira dev.
- **phl_airdrop**: config `9MjBgFbZtsDbV8S69pfyYpWPvD4e5pMKh7zGPFqzgFYi`, admin = carteira dev, mint = PHL.
- **phl_sale**: config `9DRZ9jUcEun5bZuEApDf71m4Ytq6ykwXjmV1U8LjUCRd`, vault PHL `BMGu5V93AXNA8qStHN8xKX2w3QDD9FfJ3a5Uunwf5xdP`. Owner e treasury = carteira dev. Quote signer `HgWPFCteTPZQJhr2dPzpbMJpNWDUu1USdVKJy7Ui6NgV` (keypair em `~/.config/solana/phl-sale-quote-signer.json`, fora do repo, só devnet). `min_price_e18` = 0,001 USDT/PHL, `max_usdt_per_tx` = 10.000 USDT.
- **phl_pool**: pool PHL/USDT `Gi5kEUpj9ff5hXn1xSQtp6wk3tjZh82qKmW88dJR6agz`, vaults `83a3HJAoVNoJtuadDrsWBFySuLwVzT3TtXDPy5CB9s27` (PHL) e `JL4Vv2DAPm3JQE1t3dqdgbScxfr6wyWhA58cSePq8An` (USDT). Parâmetros do hook: buy 1%, floor 25%, at-cap 35%, mínimo 1.000 PHL por venda, cap diário 10.000 PHL, cap ativo por 30 dias a partir do initialize.
- **phl_membership**: config `5VDJkYwVqiJE5Jtnd9GgTnPeDFXdXwUTqUhVatvTcwQw`. Owner, treasury e fee recipient = carteira dev (process fee 0). KYC signer `14ScdPk2kzNgFcGbYvCf1snzsXfcfHaSwEBHSXMejjFf` (keypair em `~/.config/solana/phl-membership-kyc-signer.json`, fora do repo). USDT de teste como token de pagamento a 1:1 (`price_usd_e8 = 0`). Tiers default 200/500/1000 USD, trava de transferência de 30 dias.
- **phl_subscriptions**: delegate `4CfgiJ8Ey8cqkFWXaejXSJ78MvmFH82ruEJt8FdC1EKb`. Admin/owner e keeper = carteira dev nos dois produtos.
  - PRO: config `Armo7QSC46qGYhMtCHfVHzeedbx8UEo7dQUDBidx48i1`, base USDT, alt token PHL (registrado com `pro_add_payment_token(is_base = false)`), mensal de 10 USDT (1 USDT executiva, 9 desenvolvimento), período de 30 dias. Sem plano anual.
  - Radio: config `9sphS9iNBrtP2vWbRwNynoDpLyp43Nb775ZfDTs5XmW`, USDT, preços e períodos default (Starter 99,99/mês), 10% para a executiva.
  - As duas carteiras recebedoras são a carteira dev. Como o Anchor rejeita a mesma conta mutável duas vezes, a executiva recebe na ATA USDT da carteira dev (`J8jMaP5H…`) e a de desenvolvimento numa segunda conta USDT da carteira dev, `62H74pnUZZGNBbRtaBWqDtePHfViLkz4yqpUN2B9Lntf` (`dev_usdt_secondary` no `deployments/devnet.json`).

## Como rodar de novo

O cliente fica em `scripts/devnet-smoke` (membro do workspace). Lê a URL do RPC de `~/.config/solana/devnet-rpc.txt` (nunca entra no repo) e os mints de `deployments/devnet.json`.

```sh
cargo run -p devnet-smoke -- init    # idempotente: pula o que já existe
cargo run -p devnet-smoke -- smoke
```

`smoke` faz, conferindo saldos depois de cada passo:

- **airdrop**: propõe a próxima campanha (100 PHL, início em +20 s), aprova, espera o início, coloca a carteira dev na whitelist e faz o claim.
- **sale**: manda 100.000 PHL para o vault, cria um comprador efêmero (o treasury é a carteira dev, e o Anchor rejeita a mesma conta USDT como `buyer_usdt` e `treasury_usdt`), assina a quote com Ed25519 e compra 5 USDT a 0,01.
- **pool**: adiciona 1.000.000 PHL + 10.000 USDT, `quote_buy` e `buy` de 10 USDT, `quote_sell` e `sell` de 1.000 PHL (o mínimo).
- **membership + subscriptions**, com um assinante efêmero (0,05 SOL + 309,99 USDT; o SOL que sobra volta para a carteira dev no fim):
  - `purchase_membership_with_kyc` tier 1 com atestação Ed25519 do KYC signer: 200 USDT para a tesouraria, certificado Token-2022 com saldo 1. Um `transfer_checked` direto do certificado é simulado e falha com `Transfer is disabled for this mint` (Token-2022 `Custom(37)`).
  - PRO: `approve` do delegate + `pro_register` mensal na mesma transação. O registro mensal não cobra (`paid_cycles = 0`). O `pro_process_payment` do keeper logo depois não reverte: emite `ProPaymentSkipped` com motivo `NotDue` e não move saldo.
  - Radio: `radio_subscribe` Starter mensal cobra o primeiro período na hora (99,99 USDT: 9,999 executiva, 89,991 desenvolvimento, `paid_cycles = 1`). O `radio_process_payment` do keeper emite `RadioPaymentSkipped` com `NotDue` e não move saldo.

**Limite da devnet:** não há como avançar o relógio. O smoke prova só a primeira cobrança (Radio no subscribe; o PRO mensal não cobra no registro) e o caminho "ainda não venceu". A renovação do keeper depois de 30 dias está coberta pelos testes LiteSVM (`programs/phl-subscriptions/tests`), não por este smoke.

Cada rodada custa cerca de 0,014 SOL (0,007 dos três primeiros programas + rent das contas do assinante efêmero de membership/subscriptions, que fica nas PDAs). O cap diário de 10.000 PHL por carteira permite 10 rodadas por dia UTC.

## Transações

| Passo | Tx |
|---|---|
| USDT de teste: criar mint (6 decimais) | [`bYBX4Xiu…`](https://explorer.solana.com/tx/bYBX4XiurRfp7nbZagtza3FfReCn8fKwWCgE5mzYVWQufQRAcZNoQyzTtseMomZSdPui3WBXHJtmX37rcWj27v4?cluster=devnet) |
| USDT de teste: criar ATA da carteira dev | [`4iZKi7hm…`](https://explorer.solana.com/tx/4iZKi7hm6vwXBB8SxLPKqQTq8euGwG8mPYyioQQw8KZK1zfsMG4XrvjnQBV1RuJon4KvpqApXiVv5RTs6gfk18LD?cluster=devnet) |
| USDT de teste: mint 1.000.000 USDT | [`3rozAmGY…`](https://explorer.solana.com/tx/3rozAmGYss59fE56VbGGJxm3YPdJSnfSaUWXAFj5tkWYMYcWqXjpxXuLYYvFb1p87XeACtWZWpXwqmn2A9o7vKoo?cluster=devnet) |
| phl_airdrop initialize | [`4kX7NwiU…`](https://explorer.solana.com/tx/4kX7NwiUjUn27EY5CJ2YXvmgXhir4H1nUmQ6LnTi79LFqaCUrn8DHZYWwK72UQagW4oeqjGGjTTunYwnqUHqJtwt?cluster=devnet) |
| phl_sale initialize | [`cf6Ph4fY…`](https://explorer.solana.com/tx/cf6Ph4fYqsLeot3a5MiGpk3G2Ktek9nypMWhTVCk1N7y9bj8QsTV1G9m7sEzDQFF2MbjjHUg19fCxetxNv3Lwo5?cluster=devnet) |
| phl_pool initialize | [`2a66Sjw3…`](https://explorer.solana.com/tx/2a66Sjw3RGpzCHm7TihXZrj5HjKThqbvyTfTc3ueJiQL4w4gZkDBatgQowwCVnGhj4uUyBFTjoabiB4eFqmrno9a?cluster=devnet) |
| airdrop propose_campaign #1 (100 PHL) | [`KM8RDfqA…`](https://explorer.solana.com/tx/KM8RDfqAPL7rAKDt1kQSWUqDsrGc41qdrou9E9XPDfnmv2LrUp9Fi18yKtaGNc38tEVhmSxC854KQR2DqCG5rWV?cluster=devnet) |
| airdrop approve_campaign | [`5NrrKWFQ…`](https://explorer.solana.com/tx/5NrrKWFQn24iV4apugomBPJG5VJ1yRqpAEiRb9sAuSUGiV3jTXz7tcR8QKuyo5pRf7REBbiH8VCcrBwFRiXncgdT?cluster=devnet) |
| airdrop add_to_whitelist | [`5fXsVMMv…`](https://explorer.solana.com/tx/5fXsVMMvkyqjKcGRXyCnoYL2oME1FvCoWXymC7PaBcMGAz8FveCUzg1xWPT6LjNxaiVZ9gNsd97yycfcZ1565Jvr?cluster=devnet) |
| airdrop claim (100 PHL) | [`3AndxhLc…`](https://explorer.solana.com/tx/3AndxhLcJ9Qqd3frdzcexDKxGXU3quiCh5dZaGG1HaccizjLXa5WvzYxtAkj2uuR121mJmm54eLrmZrppjegsABg?cluster=devnet) |
| sale: abastecer vault com 100.000 PHL | [`37zV64dJ…`](https://explorer.solana.com/tx/37zV64dJCDPwXbcpaTC5LPc7w35xuvGkaJaYNa1o3coKp6eXa45kywidwzAFdtpJccHY6D3J9KEqZfXp89wN4dgS?cluster=devnet) |
| sale: financiar comprador efêmero (SOL, ATAs, 5 USDT) | [`2yk3y9MP…`](https://explorer.solana.com/tx/2yk3y9MPuZC27Pfdtjmxu7xdbUmXNyM9DwuWriSHooS4h38Dg5iGuhTvkRNFmnuSRgovTAf87RA6uwzA6Q8pkAGT?cluster=devnet) |
| sale buy: 5 USDT a 0,01 → 500 PHL (ed25519 + buy) | [`4v7qSdty…`](https://explorer.solana.com/tx/4v7qSdtyQmR75NQjhZLSBdHd7PVM4HVPyS2uKKhLECSinabPJyix6V1NDQRH4MJisKzKxjK8xwBszLYhZW5DhTtC?cluster=devnet) |
| pool add_liquidity 1.000.000 PHL + 10.000 USDT | [`4L4JrTk7…`](https://explorer.solana.com/tx/4L4JrTk7LFspgsFTY55GiMZhZmvRStH1gbhJrjwFp8axstr3Jc13zi1vRgSMPCzSFpDqi7XCKYWNJrwgVR5REmNK?cluster=devnet) |
| pool buy 10 USDT → 989,02 PHL (fee 1%) | [`63X4sjYX…`](https://explorer.solana.com/tx/63X4sjYXgFgo8wNXtGhVkvM3MDomuhkRseyx8zzN95EaDfKF3b3P7ckJ3aKXDwjRCd4SN7ujDZceA2d1MV6ix8My?cluster=devnet) |
| pool sell 1.000 PHL → 7,409245 USDT (fee 26%) | [`47rp4Kdm…`](https://explorer.solana.com/tx/47rp4Kdm64UgzhfTjomQHCk1U9t3ofS67Vrand2YVWqpL22oKAqpaEDw4ZaTdgAgeSkjBPb2JwaZDJteexNpaWoC?cluster=devnet) |

### phl_membership e phl_subscriptions

A segunda rodada do `smoke` também repetiu airdrop (campanha #2), sale e pool com sucesso.

| Passo | Tx |
|---|---|
| subscriptions: segunda conta USDT da carteira dev (recebedor de desenvolvimento) | [`4U5aktMa…`](https://explorer.solana.com/tx/4U5aktMaadwb4bSgwmdPntaiJcnxWjfWBtZ6AdoNhHnU67QjHtsfiYzctH9Z2zS8NaqMpNirEmTEZYMo7U6MeT7c?cluster=devnet) |
| phl_membership initialize + USDT 1:1 + fee recipient | [`2DFqU4CT…`](https://explorer.solana.com/tx/2DFqU4CTmRUEX2v9Dge5EeJsctxSVb2LpUSUCKAoThYVUvJ2b4KXDjeXy3T3Y9K685UrT2e3NBoDa3XByU4YCXRW?cluster=devnet) |
| phl_subscriptions pro_initialize + alt token PHL | [`2N7XLAFE…`](https://explorer.solana.com/tx/2N7XLAFEVMnRXsps31bKNxs9h2WBpp4yjkFKud62jBhkorZ48ULVhesifV3R6eJvkcGBMiQyYAoXzpm3qsczYSb3?cluster=devnet) |
| phl_subscriptions radio_initialize | [`4qa1JQvE…`](https://explorer.solana.com/tx/4qa1JQvEXaHu3iCD3TUqKuc9FpwBCuSitrDVRTaYjWmYaCjZrmiNFgyxqXTxwF9g22oaB6fADNqdFZwcp6kdM9kp?cluster=devnet) |
| financiar assinante efêmero (SOL, ATA, 309,99 USDT) | [`3DnRWZ4F…`](https://explorer.solana.com/tx/3DnRWZ4FQcBaNbcE2FfzJUCJGRnw1S8hfE1WXk2QXGa31ZeuCNDWmrgJwtp4oJ5qepAqi5UeV5mRCVDALBvGx5Ht?cluster=devnet) |
| membership purchase_membership_with_kyc #1 tier 1 (ed25519 + compra) | [`3U36o6Pe…`](https://explorer.solana.com/tx/3U36o6PeN35G88vbXGCNSWZhyC3k9iqBoxLaQ1buBSViVpCqdZiZSGfByLi9G42SpMByo9UeFNDYksnpwwN8oo2Q?cluster=devnet) |
| PRO approve delegate + pro_register mensal #1 | [`2X2YMStR…`](https://explorer.solana.com/tx/2X2YMStRmWYEzQc7GAYYEo4m1LnNNz6p3n5XBr1jSf2x2YMLMsvcVWJF8m66To5Larz8CtDMARxEUDAPx2kdmATY?cluster=devnet) |
| PRO pro_process_payment do keeper (skip NotDue) | [`5JMBLdpB…`](https://explorer.solana.com/tx/5JMBLdpBM1Rwg4PeyPYTeMrWkvEjyif8MMDscGNZGGBcL95z6EDkf2qi8G1xP5viLvToPzAzevzWpmy3VbBD9vkL?cluster=devnet) |
| Radio radio_subscribe Starter mensal #1 (cobra 99,99 USDT) | [`1pQtCeuE…`](https://explorer.solana.com/tx/1pQtCeuELcaWi43gbFh4pf6dZHUkSRdKxRcfkWrYsGZo7N2k4fsvdEfdevo9shwn8fq7JG7Kra37DZ7LBQFzr9m?cluster=devnet) |
| Radio radio_process_payment do keeper (skip NotDue) | [`62pwze34…`](https://explorer.solana.com/tx/62pwze34FaseNDmW8JZz8kj5U5uPQt3QEuHP3wMWanARvRrnSdWHZCD8MgZkb7ERMaZ935Av7568g8M2oYgBPLUB?cluster=devnet) |
| devolver SOL do assinante efêmero | [`44tjXRFL…`](https://explorer.solana.com/tx/44tjXRFL5D8HoYWW9MfHvAMVdjGpV3C2NBSyaQs76qCVpzy8cPFGGGA1Ts8npZ3w5rn3N8Us6Bt76fo5HQJBgc11?cluster=devnet) |

Custo total: 0,0127 SOL na primeira etapa (mint USDT + init + 1 smoke) e 0,0209 SOL na segunda (conta USDT extra + init dos dois programas + 1 smoke completo).
