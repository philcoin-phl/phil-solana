# Devnet smoke test

Initialization and end-to-end test of `phl_airdrop`, `phl_sale`, `phl_pool`, `phl_membership` and `phl_subscriptions` on devnet, on Nov 30, 2026, and of `phl_rewards` on Dec 1, 2026. Addresses in `deployments/devnet.json`.

## What was initialized

Admin/owner of everything: dev wallet `9zaDnB5GBfWdrLFijnxMM6AhgFkdJdUEq5EvaTiohRYd` (`~/.config/solana/id.json`).

- **Test USDT**: `3xLsk4gbTkwRwRhX4of16Nx2bJXV72VbChHPnZUERQ69` (classic SPL Token, 6 decimals, authority = dev wallet), 1,000,000 USDT in the dev wallet's ATA.
- **phl_airdrop**: config `9MjBgFbZtsDbV8S69pfyYpWPvD4e5pMKh7zGPFqzgFYi`, admin = dev wallet, mint = PHL.
- **phl_sale**: config `9DRZ9jUcEun5bZuEApDf71m4Ytq6ykwXjmV1U8LjUCRd`, vault PHL `BMGu5V93AXNA8qStHN8xKX2w3QDD9FfJ3a5Uunwf5xdP`. Owner and treasury = dev wallet. Quote signer `HgWPFCteTPZQJhr2dPzpbMJpNWDUu1USdVKJy7Ui6NgV` (keypair at `~/.config/solana/phl-sale-quote-signer.json`, outside the repo, devnet only). `min_price_e18` = 0.001 USDT/PHL, `max_usdt_per_tx` = 10,000 USDT.
- **phl_pool**: pool PHL/USDT `Gi5kEUpj9ff5hXn1xSQtp6wk3tjZh82qKmW88dJR6agz`, vaults `83a3HJAoVNoJtuadDrsWBFySuLwVzT3TtXDPy5CB9s27` (PHL) and `JL4Vv2DAPm3JQE1t3dqdgbScxfr6wyWhA58cSePq8An` (USDT). Hook parameters: buy 1%, floor 25%, at-cap 35%, minimum 1,000 PHL per sell, daily cap 10,000 PHL, cap active for 30 days from initialize.
- **phl_membership**: config `5VDJkYwVqiJE5Jtnd9GgTnPeDFXdXwUTqUhVatvTcwQw`. Owner, treasury and fee recipient = dev wallet (process fee 0). KYC signer `14ScdPk2kzNgFcGbYvCf1snzsXfcfHaSwEBHSXMejjFf` (keypair at `~/.config/solana/phl-membership-kyc-signer.json`, outside the repo). Test USDT as the payment token at 1:1 (`price_usd_e8 = 0`). Default tiers 200/500/1000 USD, 30-day transfer lock.
- **phl_subscriptions**: delegate `4CfgiJ8Ey8cqkFWXaejXSJ78MvmFH82ruEJt8FdC1EKb`. Admin/owner and keeper = dev wallet in both products.
  - PRO: config `Armo7QSC46qGYhMtCHfVHzeedbx8UEo7dQUDBidx48i1`, base USDT, alt token PHL (registered with `pro_add_payment_token(is_base = false)`), monthly 10 USDT (1 USDT executive, 9 development), 30-day period. No annual plan.
  - Radio: config `9sphS9iNBrtP2vWbRwNynoDpLyp43Nb775ZfDTs5XmW`, USDT, default prices and periods (Starter 99.99/month), 10% to the executive wallet.
  - Both receiving wallets are the dev wallet. Since Anchor rejects the same mutable account twice, the executive wallet receives in the dev wallet's USDT ATA (`J8jMaP5H…`) and the development wallet in a second USDT account of the dev wallet, `62H74pnUZZGNBbRtaBWqDtePHfViLkz4yqpUN2B9Lntf` (`dev_usdt_secondary` in `deployments/devnet.json`).

## How to run it again

The client lives in `scripts/devnet-smoke` (workspace member). It reads the RPC URL from `~/.config/solana/devnet-rpc.txt` (never committed to the repo) and the mints from `deployments/devnet.json`.

```sh
cargo run -p devnet-smoke -- init    # idempotent: skips what already exists
cargo run -p devnet-smoke -- smoke
cargo run -p devnet-smoke -- init rewards    # phl_rewards only
cargo run -p devnet-smoke -- smoke rewards   # phl_rewards only
```

`smoke` does the following, checking balances after each step:

- **airdrop**: proposes the next campaign (100 PHL, start at +20 s), approves it, waits for the start, whitelists the dev wallet and claims.
- **sale**: sends 100,000 PHL to the vault, creates an ephemeral buyer (the treasury is the dev wallet, and Anchor rejects the same USDT account as both `buyer_usdt` and `treasury_usdt`), signs the quote with Ed25519 and buys 5 USDT at 0.01.
- **pool**: adds 1,000,000 PHL + 10,000 USDT, `quote_buy` and `buy` of 10 USDT, `quote_sell` and `sell` of 1,000 PHL (the minimum).
- **membership + subscriptions**, with an ephemeral subscriber (0.05 SOL + 309.99 USDT; the leftover SOL goes back to the dev wallet at the end):
  - `purchase_membership_with_kyc` tier 1 with an Ed25519 attestation from the KYC signer: 200 USDT to the treasury, Token-2022 certificate with balance 1. A direct `transfer_checked` of the certificate is simulated and fails with `Transfer is disabled for this mint` (Token-2022 `Custom(37)`).
  - PRO: delegate `approve` + monthly `pro_register` in the same transaction. The monthly registration does not charge (`paid_cycles = 0`). The keeper's `pro_process_payment` right after does not revert: it emits `ProPaymentSkipped` with reason `NotDue` and moves no balance.
  - Radio: monthly Starter `radio_subscribe` charges the first period immediately (99.99 USDT: 9.999 executive, 89.991 development, `paid_cycles = 1`). The keeper's `radio_process_payment` emits `RadioPaymentSkipped` with `NotDue` and moves no balance.

**Devnet limitation:** there is no way to advance the clock. The smoke test only proves the first charge (Radio on subscribe; monthly PRO does not charge on registration) and the "not due yet" path. Keeper renewal after 30 days is covered by the LiteSVM tests (`programs/phl-subscriptions/tests`), not by this smoke test.

Each run costs about 0.014 SOL (0.007 for the first three programs + rent for the ephemeral membership/subscriptions subscriber's accounts, which stays in the PDAs). The daily cap of 10,000 PHL per wallet allows 10 runs per UTC day.

## Transactions

| Step | Tx |
|---|---|
| Test USDT: create mint (6 decimals) | [`bYBX4Xiu…`](https://explorer.solana.com/tx/bYBX4XiurRfp7nbZagtza3FfReCn8fKwWCgE5mzYVWQufQRAcZNoQyzTtseMomZSdPui3WBXHJtmX37rcWj27v4?cluster=devnet) |
| Test USDT: create dev wallet ATA | [`4iZKi7hm…`](https://explorer.solana.com/tx/4iZKi7hm6vwXBB8SxLPKqQTq8euGwG8mPYyioQQw8KZK1zfsMG4XrvjnQBV1RuJon4KvpqApXiVv5RTs6gfk18LD?cluster=devnet) |
| Test USDT: mint 1,000,000 USDT | [`3rozAmGY…`](https://explorer.solana.com/tx/3rozAmGYss59fE56VbGGJxm3YPdJSnfSaUWXAFj5tkWYMYcWqXjpxXuLYYvFb1p87XeACtWZWpXwqmn2A9o7vKoo?cluster=devnet) |
| phl_airdrop initialize | [`4kX7NwiU…`](https://explorer.solana.com/tx/4kX7NwiUjUn27EY5CJ2YXvmgXhir4H1nUmQ6LnTi79LFqaCUrn8DHZYWwK72UQagW4oeqjGGjTTunYwnqUHqJtwt?cluster=devnet) |
| phl_sale initialize | [`cf6Ph4fY…`](https://explorer.solana.com/tx/cf6Ph4fYqsLeot3a5MiGpk3G2Ktek9nypMWhTVCk1N7y9bj8QsTV1G9m7sEzDQFF2MbjjHUg19fCxetxNv3Lwo5?cluster=devnet) |
| phl_pool initialize | [`2a66Sjw3…`](https://explorer.solana.com/tx/2a66Sjw3RGpzCHm7TihXZrj5HjKThqbvyTfTc3ueJiQL4w4gZkDBatgQowwCVnGhj4uUyBFTjoabiB4eFqmrno9a?cluster=devnet) |
| airdrop propose_campaign #1 (100 PHL) | [`KM8RDfqA…`](https://explorer.solana.com/tx/KM8RDfqAPL7rAKDt1kQSWUqDsrGc41qdrou9E9XPDfnmv2LrUp9Fi18yKtaGNc38tEVhmSxC854KQR2DqCG5rWV?cluster=devnet) |
| airdrop approve_campaign | [`5NrrKWFQ…`](https://explorer.solana.com/tx/5NrrKWFQn24iV4apugomBPJG5VJ1yRqpAEiRb9sAuSUGiV3jTXz7tcR8QKuyo5pRf7REBbiH8VCcrBwFRiXncgdT?cluster=devnet) |
| airdrop add_to_whitelist | [`5fXsVMMv…`](https://explorer.solana.com/tx/5fXsVMMvkyqjKcGRXyCnoYL2oME1FvCoWXymC7PaBcMGAz8FveCUzg1xWPT6LjNxaiVZ9gNsd97yycfcZ1565Jvr?cluster=devnet) |
| airdrop claim (100 PHL) | [`3AndxhLc…`](https://explorer.solana.com/tx/3AndxhLcJ9Qqd3frdzcexDKxGXU3quiCh5dZaGG1HaccizjLXa5WvzYxtAkj2uuR121mJmm54eLrmZrppjegsABg?cluster=devnet) |
| sale: fund vault with 100,000 PHL | [`37zV64dJ…`](https://explorer.solana.com/tx/37zV64dJCDPwXbcpaTC5LPc7w35xuvGkaJaYNa1o3coKp6eXa45kywidwzAFdtpJccHY6D3J9KEqZfXp89wN4dgS?cluster=devnet) |
| sale: fund ephemeral buyer (SOL, ATAs, 5 USDT) | [`2yk3y9MP…`](https://explorer.solana.com/tx/2yk3y9MPuZC27Pfdtjmxu7xdbUmXNyM9DwuWriSHooS4h38Dg5iGuhTvkRNFmnuSRgovTAf87RA6uwzA6Q8pkAGT?cluster=devnet) |
| sale buy: 5 USDT at 0.01 → 500 PHL (ed25519 + buy) | [`4v7qSdty…`](https://explorer.solana.com/tx/4v7qSdtyQmR75NQjhZLSBdHd7PVM4HVPyS2uKKhLECSinabPJyix6V1NDQRH4MJisKzKxjK8xwBszLYhZW5DhTtC?cluster=devnet) |
| pool add_liquidity 1,000,000 PHL + 10,000 USDT | [`4L4JrTk7…`](https://explorer.solana.com/tx/4L4JrTk7LFspgsFTY55GiMZhZmvRStH1gbhJrjwFp8axstr3Jc13zi1vRgSMPCzSFpDqi7XCKYWNJrwgVR5REmNK?cluster=devnet) |
| pool buy 10 USDT → 989.02 PHL (fee 1%) | [`63X4sjYX…`](https://explorer.solana.com/tx/63X4sjYXgFgo8wNXtGhVkvM3MDomuhkRseyx8zzN95EaDfKF3b3P7ckJ3aKXDwjRCd4SN7ujDZceA2d1MV6ix8My?cluster=devnet) |
| pool sell 1,000 PHL → 7.409245 USDT (fee 26%) | [`47rp4Kdm…`](https://explorer.solana.com/tx/47rp4Kdm64UgzhfTjomQHCk1U9t3ofS67Vrand2YVWqpL22oKAqpaEDw4ZaTdgAgeSkjBPb2JwaZDJteexNpaWoC?cluster=devnet) |

### phl_membership and phl_subscriptions

The second `smoke` run also repeated airdrop (campaign #2), sale and pool successfully.

| Step | Tx |
|---|---|
| subscriptions: second USDT account of the dev wallet (development receiver) | [`4U5aktMa…`](https://explorer.solana.com/tx/4U5aktMaadwb4bSgwmdPntaiJcnxWjfWBtZ6AdoNhHnU67QjHtsfiYzctH9Z2zS8NaqMpNirEmTEZYMo7U6MeT7c?cluster=devnet) |
| phl_membership initialize + USDT 1:1 + fee recipient | [`2DFqU4CT…`](https://explorer.solana.com/tx/2DFqU4CTmRUEX2v9Dge5EeJsctxSVb2LpUSUCKAoThYVUvJ2b4KXDjeXy3T3Y9K685UrT2e3NBoDa3XByU4YCXRW?cluster=devnet) |
| phl_subscriptions pro_initialize + alt token PHL | [`2N7XLAFE…`](https://explorer.solana.com/tx/2N7XLAFEVMnRXsps31bKNxs9h2WBpp4yjkFKud62jBhkorZ48ULVhesifV3R6eJvkcGBMiQyYAoXzpm3qsczYSb3?cluster=devnet) |
| phl_subscriptions radio_initialize | [`4qa1JQvE…`](https://explorer.solana.com/tx/4qa1JQvEXaHu3iCD3TUqKuc9FpwBCuSitrDVRTaYjWmYaCjZrmiNFgyxqXTxwF9g22oaB6fADNqdFZwcp6kdM9kp?cluster=devnet) |
| fund ephemeral subscriber (SOL, ATA, 309.99 USDT) | [`3DnRWZ4F…`](https://explorer.solana.com/tx/3DnRWZ4FQcBaNbcE2FfzJUCJGRnw1S8hfE1WXk2QXGa31ZeuCNDWmrgJwtp4oJ5qepAqi5UeV5mRCVDALBvGx5Ht?cluster=devnet) |
| membership purchase_membership_with_kyc #1 tier 1 (ed25519 + purchase) | [`3U36o6Pe…`](https://explorer.solana.com/tx/3U36o6PeN35G88vbXGCNSWZhyC3k9iqBoxLaQ1buBSViVpCqdZiZSGfByLi9G42SpMByo9UeFNDYksnpwwN8oo2Q?cluster=devnet) |
| PRO approve delegate + monthly pro_register #1 | [`2X2YMStR…`](https://explorer.solana.com/tx/2X2YMStRmWYEzQc7GAYYEo4m1LnNNz6p3n5XBr1jSf2x2YMLMsvcVWJF8m66To5Larz8CtDMARxEUDAPx2kdmATY?cluster=devnet) |
| PRO keeper pro_process_payment (skip NotDue) | [`5JMBLdpB…`](https://explorer.solana.com/tx/5JMBLdpBM1Rwg4PeyPYTeMrWkvEjyif8MMDscGNZGGBcL95z6EDkf2qi8G1xP5viLvToPzAzevzWpmy3VbBD9vkL?cluster=devnet) |
| Radio radio_subscribe monthly Starter #1 (charges 99.99 USDT) | [`1pQtCeuE…`](https://explorer.solana.com/tx/1pQtCeuELcaWi43gbFh4pf6dZHUkSRdKxRcfkWrYsGZo7N2k4fsvdEfdevo9shwn8fq7JG7Kra37DZ7LBQFzr9m?cluster=devnet) |
| Radio keeper radio_process_payment (skip NotDue) | [`62pwze34…`](https://explorer.solana.com/tx/62pwze34FaseNDmW8JZz8kj5U5uPQt3QEuHP3wMWanARvRrnSdWHZCD8MgZkb7ERMaZ935Av7568g8M2oYgBPLUB?cluster=devnet) |
| return the ephemeral subscriber's SOL | [`44tjXRFL…`](https://explorer.solana.com/tx/44tjXRFL5D8HoYWW9MfHvAMVdjGpV3C2NBSyaQs76qCVpzy8cPFGGGA1Ts8npZ3w5rn3N8Us6Bt76fo5HQJBgc11?cluster=devnet) |

Total cost: 0.0127 SOL in the first stage (USDT mint + init + 1 smoke run) and 0.0209 SOL in the second (extra USDT account + init of both programs + 1 full smoke run).

### phl_rewards

Program `GbUpEe6xjs2Mn8iLycxqkYZHjKRXar74hzfSxK76i1fP`, initialized on Dec 1, 2026.

- Config `BqiQnd1XZAoFYheCCsH1dpQmq9jqAJA1CUCt2T27zPeH`, vault PHL `66cCJJKyjEUaLVRHKYgXmWQ7rgmzPyGTFBLZwzWQo1kT` (PDA, authority = config). Manager = dev wallet. Mint = PHL.
- Split: user 5000 bps, charity 4000 bps, development 1000 bps. `claim_delay` of 60 s (short on purpose, to prove the delayed claim on devnet). `max_claim_amount` = 5,000 PHL.
- Fee receiver `2y3ed6vvjg1QyPEKkDGGmXoCDRgk3ZZKwSG8jaLk3PTL`, charities `BbePRdM1G8m9f4YJ3a2ayomHspD3Gqn6PLueVdJpzYay` (2500 bps) and `DG9AqhqniGpFWUucPUVeHYjT5WdEpC5G38jbRz4MW3Lg` (1500 bps), test user `9Ya6U6Ppxtm9hi5zxTYzrKDay1FMKPRiDSpbnBEPWKjg`. These are throwaway keypairs at `~/.config/solana/phl-rewards-*.json` (outside the repo), created by `init` if they do not exist, each with its own PHL ATA.
- Vault funded with 100,000 PHL via `mint_to` (the dev wallet is the mint authority).

`smoke rewards` runs four flows of 1,000 PHL each, checking vault, user, fee and both charities after each one (expected per claim: −1,000 in the vault, +500 / +100 / +250 / +150):

- `create_ticket_and_claim` by the manager: pays immediately.
- `request_claim` + `claim_single_instant` by the manager: pays without waiting for the delay.
- `request_custom_claim` (3,600 s) + `cancel_claim`: status `Rejected`, balances unchanged.
- `request_claim` (60 s): a user `claim` is simulated before the deadline and fails with `RequestIsNotClaimableYet`; once the devnet clock passes `claim_time`, the user (not the manager) signs the `claim` and receives the funds.

Balances at the end of the first run: vault 97,000 PHL, user 1,500, fee 300, charity 1 750, charity 2 450. `create_ticket_and_claim` does not create a claim account; the three claims with a request leave `ClaimRequest` PDAs (the rent stays in them, there is no close instruction). Cost: 0.004462 SOL for init and 0.004196 SOL per smoke run.

| Step | Tx |
|---|---|
| PHL accounts (ATA) for the test user, the fee receiver and the 2 charities | [`5EzAb1k4…`](https://explorer.solana.com/tx/5EzAb1k4QARcT7x49VWSKztsAbEdbjykbEQc54Un9zGwdwWXffb13b21uA5oknACHxki7Aqc5bhEafgksAKxaXCz?cluster=devnet) |
| phl_rewards initialize (50/40/10, delay 60 s) + mint 100,000 PHL into the vault | [`4uqNkz8M…`](https://explorer.solana.com/tx/4uqNkz8MNtqCn312XwaqHz23UWncwHW1h4fLUXgKRk9EMKf2nBFFKJbfjVDG7TFf4kT1rock82BCZKJ4w9aEV67p?cluster=devnet) |
| `create_ticket_and_claim` #1, 1,000 PHL: 500 user, 100 fee, 250 + 150 charities | [`47SXii6y…`](https://explorer.solana.com/tx/47SXii6yWx586eq8BUevKWbm21cv1HbzdpjbzVGhfL95X7uACZ3SBRJyHGvBDFD8cmSxTkF8p6F5yFAixyRjZu3e?cluster=devnet) |
| `request_claim` #2 (1,000 PHL, default 60 s delay) | [`38QBUM38…`](https://explorer.solana.com/tx/38QBUM38Cr1QSYoZctcbSwVarnuYuYLmSTz7H7bjBAWVE6KeBpbVRS7dcJhb2yAG4hKugZaDJDVmu43LiAGsJ5es?cluster=devnet) |
| `claim_single_instant` #2 by the manager, without waiting for the delay (status `Claimed`) | [`2CQrqB5x…`](https://explorer.solana.com/tx/2CQrqB5xqSLNBPGaxTbobwEQw5ARsxqzQKqz6x6LTUgp8gnASehtwfEpARwTGWG5P4xQnFUUZ1a1pPWEuQpUeP2a?cluster=devnet) |
| `request_custom_claim` #3 with a 3,600 s delay | [`3LkJnUWQ…`](https://explorer.solana.com/tx/3LkJnUWQGnEtFqbyhhURx5A9ynK7qYHU6xTtCCKexodJWasULCgnHY9E4GfFf7sczSi8nPzADmG768mqkfj5PUro?cluster=devnet) |
| `cancel_claim` #3 (status `Rejected`, no balance changes) | [`5jy6u7VD…`](https://explorer.solana.com/tx/5jy6u7VDdQpcQu35QzTc34PkcvskYMQgv6QL1ZDoSASHDcx5YcAJqcq7DNNYfsHULSMppMh9tFqaHttteUbTYMnG?cluster=devnet) |
| `request_claim` #4 (default 60 s delay) | [`3YWQHuze…`](https://explorer.solana.com/tx/3YWQHuzeVtcuYqJ9wTpx8NstjbMZ4TqnBFqXPLyCSYTGWfiz79UYZTtwHwdhvUUSfc3mfbsze8pCSnDBfUxJMPMT?cluster=devnet) |
| `claim` #4 signed by the user (not the manager), after `claim_time` | [`L8gpRbEc…`](https://explorer.solana.com/tx/L8gpRbEcAUEQwrvHkH38REuraDECVJKNhN2wPGbB7mvSjSnVwVoVCojwaAUjeL2yLDitB166w3XrXQQ1TQmSb8g?cluster=devnet) |
