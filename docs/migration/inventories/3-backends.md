# Blockchain integration inventory — phil-web / phil-defi backends (EVM → Solana)

Date: 2026-11-23. Read-only, no repo was edited.

## Sources and conventions

| prefix | repo | ref read |
|---|---|---|
| `api:` | philsocial-api | export `origin/develop` 5cdc4035 (`scratchpad/api/app/...`). Files outside `app/` (main.py, `.aws/`, `.github/`, `scripts/`, `ci/prod_schema.sql`, `.env.example`, `docs/`) read via `git archive 5cdc4035` from the local clone `~/Projects/Phil/philsocial-api` into `scratchpad/api-extra/` |
| `rs:` | rewards-server | export `feat/gp-claims-endpoint` f6da1b1 (`scratchpad/rewards-server/app/...`). `.env.example`, `migrations/`, `.github/`, `Dockerfile` via `git archive f6da1b1` → `scratchpad/rs-extra/` |
| `bo:` | backoffice-api (Go) | **working tree** at `f11841d`, which equals `origin/main` (`git status` clean, `HEAD == origin/main`) |

Tags: **[measured]** = file:line read in this session; **[derived]** = my reasoning about something measured, stated in the sentence; **[assumption]** = not verified.
Solana effort: **S** ≤ 2 days (lib/config swap), **M** a few days to 1 week (rewrite a service), **L** weeks, or depends on a new on-chain program / redesign.

Routes: resolved with an AST script (`scratchpad/tools/routes.py`) over `main.py` + `include_router`, which produced `scratchpad/api_routes.tsv` (559 routes). Every `routes.py` file with a decorator is reachable from `main.py` [measured: `comm` between the two file sets came out empty]. In other words, "registered route" holds for every route cited below.

`GIVET_POINTS` flag [measured `api: modules/points/deps.py:17-29`]:
- `require_givet_points`: 403 when the flag is **off** (`/points/*` routes, `points/routes.py:13-21`).
- `require_legacy_onchain`: 403 when the flag is **on**. Applied to: `POST /rewards/referral(s)/claim` (`reward/referral/routes.py:24`), `POST /rewards/earnings/claim/quote` and `/claim` (`reward/earning/claim/settlement/routes.py:23,38`), `POST /rewards/social/create-ticket` and `/claim` (`reward/social/claim/routes.py:30,49`), and donation with `txHash` (`cause/donation/points/deps.py:41-55`, used in `cause/donation/routes.py:50` and `community/cause/donation/routes.py:37`).
- Airdrop: no on-chain `id` and flag on → funded in GP; no `id` and flag off → 400 (`airdrop/funding/service.py:64-86`).
- **No other on-chain route is gated by a flag** [measured by grep for `require_legacy_onchain|require_givet_points`]: sale, ads, verification, claim-payment, ambassador, subscriptions, founders, on-chain airdrop and wallets stay active with GP on.

---

## (a) End-to-end business flows (endpoint → service → chain)

Default network: `resolve_chain("polygon")` returns `"amoy"` outside `ENVIRONMENT == "prod"`, and `"ethereum"` is never remapped [measured `api: modules/founder/kyc/chain_config.py:48-53`]. Therefore **Ethereum is always mainnet, even in dev** [derived].

| # | Flow | Endpoint(s) / trigger | Type | File:line | Contract.function | Network | Active? | Solana equivalent | Eff. |
|---|---|---|---|---|---|---|---|---|---|
| A1 | PHL sale quote (signed price) | `POST /api/v2/sale/quote`, `GET /api/v2/sale/price` (sale/quote/routes.py:30,45) | EIP-712 signature | `api: modules/sale/quote/service.py:53-67` (`Account.sign_typed_data`), domain `PHLSale` v1 + `chainId=SALE_CHAIN_ID` + `verifyingContract=SALE_CONTRACT_ADDRESS` (`sale/quote/constants.py:1-40`) | PHLSale (struct `Quote{buyer,usdtAmount,priceE18,deadline,nonce}`) | `SALE_CHAIN_ID` (env; `.env.example:68` = 80002) | yes, no flag [measured] | ed25519 signature of the quote verified in the program via the Ed25519 instruction + Instructions sysvar introspection, or the backend co-signs the tx (partial sign). `priceE18`/1e18 scale becomes a scale with ≤9 decimals | L (new program) |
| A2 | Cross-chain purchase order (pays USDT on Ethereum, receives PHL on Polygon) | `POST /api/v2/sale/order`, `GET /api/v2/sale/order/{id}` (sale/order/routes.py:33,51) | persistence + validation | `api: modules/sale/order/service.py:28` (`is_address`), `:41-70` (CoinGecko price→`price_e18`, `phl_amount` in wei); schema says "buyer EVM wallet ... same across chains" (`sale/order/schemas.py:12`) | — | pay chain only `ethereum` (`sale/enums.py:4-5`, PG type `sale_pay_chain` only `'ethereum'`, prod_schema.sql:981-983) | yes | payment↔order matching uses **the same address on both chains** (`find_matchable(transfer.sender,…)`, sale/webhook/service.py:81-85). With Solana the buyer has an Ethereum address ≠ Solana address → needs an explicit destination field (base58 pubkey) on the order | L |
| A3 | USDT payment confirmation + PHL delivery | `POST /api/v2/sale/webhook/{chain}` (QuickNode, HMAC `QUICKNODE_SALE_WEBHOOK_TOKEN`, sale/webhook/deps.py:15-22) | webhook + payment verification + tx send | `api: modules/sale/webhook/service.py:68-87` (`fetch_receipt` on Ethereum, `find_transfer_to(…USDT…, TREASURY_PAYMENT_ADDRESS)`), `:30-66` delivers PHL via `send_erc20_transfer` on Polygon, cap `MAX_DELIVERY_PHL_WEI=10**27` (webhook/constants.py) | USDT `Transfer` (Ethereum); PHL `transfer` (Polygon) | Ethereum mainnet (read) + Polygon/Amoy (write) | yes | delivery = SPL `transferChecked` + create the destination ATA if missing; Helius/QuickNode Solana webhook; USDT receipt can stay on Ethereum | M |
| A4 | Recovery of stuck deliveries | monitor in `lifespan` (main.py:116), 60 s interval (`sale/recovery/constants.py:1`) | indexing + tx send | `api: modules/sale/recovery/service.py:54-95` (`w3.eth.get_logs` Transfer from the signer), `:107-108` (nonce `pending` vs `latest`), `:162` resend `send_erc20_transfer`; window by `SALE_RECOVERY_POLYGON_BLOCK_SEC=2` + 5000-block margin | PHL `Transfer` | Polygon/Amoy | yes | signer's `getSignaturesForAddress` + `getTransaction`; there is no nonce, idempotency becomes "signature already confirmed?" + blockhash expiry | M |
| A5 | Ad payment (promotion) | `POST /api/v2/posts/{id}/promote`, `/causes/{id}/promote`, `/communities/{cid}/posts/{id}/promote`, `/communities/{cid}/causes/{id}/promote`; `GET /ads/payment/address`, `POST /ads/payment/quote` | payment verification by txHash | `api: modules/ad/service.py:87` → `modules/ad/payment/service.py:24-70` (uses `integrations/web3/transfer.py` `fetch_receipt`/`find_transfer_to`), destination `WALLET_PAYMENT_ADDRESS` (`ad/constants.py:12`); txHash validated `^0x[a-fA-F0-9]{64}$` (`ad/schemas.py:58`); `ads.payment_tx_hash` unique | ERC-20 `Transfer` of the quote's token (tokens from `chain_config`) | `AdChain` only `polygon` (`ad/enums.py:33-34`) → Polygon/Amoy | yes, no flag | `getTransaction(sig, finalized)` + diff of `pre/postTokenBalances` on the treasury ATA (or parsed `transferChecked` instruction) | M |
| A6 | Paid verification badge (US$) | `POST /api/v2/verification/payment`; `GET /verification/payment-info`, `/payment-methods` | payment verification by txHash | `api: modules/verification/service.py:128-175` (its own copy of receipt/Transfer, `_fetch_receipt` :230), destination `KYC_PAYMENT_ADDRESS` (:148), tokens USDT/USDC, `SUPPORTED_CHAINS=("polygon","ethereum")` (:29) | ERC-20 `Transfer` | Polygon/Amoy or Ethereum mainnet | yes | same as A5 | M |
| A7 | Rewards claim fee payment | `POST /api/v2/rewards/claim-payment/verify` (reward/claim/routes.py:13) | payment verification by txHash | `api: modules/reward/claim/payment_verification/service.py:129-160` (its own copy; format check `len==66` at :34), destination `TREASURY_PAYMENT_ADDRESS` (:144) → `claim_payments` table | ERC-20 `Transfer` USDC/USDT | polygon/ethereum (:19) | yes, no flag | same as A5 | M |
| A8 | On-chain airdrop: create/publish/approve | `POST /airdrops` (with `id` = on-chain campaign id), `POST /airdrops/{id}/publish` (internal key, airdrop/routes.py:171-180), `POST /airdrops/{id}/approve` (user), `POST /communities/{cid}/airdrops/{id}/approve` | tx send + RPC read | `api: modules/airdrop/onchain/service.py:147-183` → `integrations/web3/client.py:125` `getCampaign`, `:138` `getUserId`, `:156` `approveCampaign`; signer = local key `CAMPAIGN_ADMIN_PRIVATE_KEY` (client.py:40); writes `airdrops.approve_tx_hash` | AirdropCampaign (`integrations/web3/abi/AirdropCampaign.json`) | Polygon/Amoy (`campaign_address`: env in prod, hardcoded on Amoy, chain_config.py:28) | yes; GP-funded skips the chain (`airdrop/service.py:117-120`) | Anchor campaign program (PDA per campaign), `approve` as an admin-signed instruction; `uuid_to_bigint` becomes a PDA seed | L |
| A9 | On-chain airdrop: join whitelist | `POST /airdrops/{id}/whitelist`, `POST /communities/{cid}/airdrops/{id}/whitelist` | tx send + read | `api: modules/airdrop/onchain/service.py:78-145,185-195` → `client.py:147` `getWhitelistedUsers`, `:161` `addToWhitelist`; writes `airdrop_participants.wallet_address/tx_hash` | AirdropCampaign | Polygon/Amoy | yes (`funding == GP` skips, airdrop/service.py:238-240) | `add_to_whitelist` instruction creating a (campaign, user) PDA; rent cost per participant | L |
| A10 | Airdrop tx confirmation | `POST /api/v2/airdrops/webhook` (QuickNode, HMAC `QUICKNODE_AIRDROP_WEBHOOK_TOKEN`, airdrop/webhook/deps.py:37) | webhook | `api: modules/airdrop/webhook/service.py:63-129` (`get_transaction_status`), topics `CampaignApproved`/`UserWhitelisted` (webhook/constants.py:9-11) | AirdropCampaign events | Polygon/Amoy | yes | Helius webhook filtering on the program id; Anchor events come out of the `Program data:` logs | M |
| A11 | On-chain donation to a cause | `POST /causes/{id}/donate` and `/communities/{cid}/causes/{id}/donate` with `txHash` | persistence of on-chain data **without verification** | `api: modules/cause/donation/service.py:21-37` writes `amount`, `chain`, `tx_hash` directly, without RPC [measured: no web3 call in the file]; schema `txHash` `^0x[a-fA-F0-9]{64}$` (`cause/schemas.py:107-113`) | — | `DonationChain` only `POLYGON` (`cause/domain.py:21-22`) | yes while `GIVET_POINTS` is off; with the flag on → 403 (`require_legacy_onchain`) | if kept: verify `getTransaction` (A5). With GP on it is already off: probably remove | S |
| A12 | Referral reward claim | `POST /rewards/referral/claim` and `/rewards/referrals/claim` | external service → tx send | `api: modules/reward/referral/service.py:83` → `integrations/rewards_ticket/client.py:49-58` `POST {REWARDS_TICKETS_BASE_URL}/tickets/referrals` → `rs: routers/RewardsTickets.py:227-237` → `rs: services/TicketsServices.py:478-503` `createTicketAndClaim` | Rewards (proxy at `REWARDS_CONTRACT_ADDRESS`, hardcoded default `rs: services/rewardsabi.py:163`) | the rewards-server's `RPC_URL` one | yes, but 403 with GP on | Rewards program instruction on Solana with the 50/40/10 split on-chain (`rs: services/contract_config.py`) | L |
| A13 | Social reward (delayed ticket) | `POST /rewards/social/create-ticket` | external service → tx send | `api: modules/reward/social/service.py:120` → client.py:71-80 `POST /tickets` → `rs: RewardsTickets.py:90-106` → `TicketsServices.py:528-554` `requestCustomClaim` (background task :596) | Rewards | same | yes, 403 with GP on | same as A12 | L |
| A14 | Monthly reward | `POST /rewards/social/claim` | external service → tx send + persistence | `api: modules/reward/social/claim/service.py:49,91` → `social/claim/payout/service.py:58-72` → client.py:93-135 `POST /tickets/monthly` → `rs: RewardsTickets.py:254-268` → `createTicketAndClaim`; writes `donations.tx_hash` and `verified_users.reward_tx_hash` (`social/claim/service.py:107`) and Dynamo item `CLAIM#<month>` with `txHash` (`metrics/engagement/orm.py:45`) | Rewards | same | yes, 403 with GP on | same as A12 | L |
| A15 | Earnings claim (USD→PHL) | `POST /rewards/earnings/claim/quote`, `POST /rewards/earnings/claim`; `POST /rewards/earnings/internal/claims/{id}/settle` (internal key) | external service → tx send | `api: modules/reward/earning/claim/settlement/service.py:142` → `social/claim/payout/service.py:167-183` `pay_earnings` → `/tickets/monthly`; settle validates txHash `^0x[a-f0-9]{64}$` (`earning/claim/settle/constants.py:3`) | Rewards | same | quote/claim: 403 with GP on; settle: no gate | same as A12 | L |
| A16 | **GP→PHL bridge** | `POST /api/v2/points/claims`, `GET /points/claims/{id}` | external service → tx send | `api: modules/points/claim/service.py:83-130` (KYC, user wallet, GP balance) → `submit/service.py:38` `pay_claim` → client.py:177-227 `POST /claims` (90 s timeout, no retry, validates txHash :224) → `rs: RewardsTickets.py:285-299` → `rs: services/gp_claims.py:156-182` PHL ERC-20 `transfer`; finality `GP_CLAIM_FINALITY_BLOCKS=64` (:27,133) | PHL ERC-20 (`ERC20_TOKEN_ADDRESS`, hardcoded default `rewardsabi.py:164`) | from `RPC_URL` | yes, requires flag **on** | SPL `transferChecked` + ATA; finality = `finalized` commitment; idempotency by `claim_id` stays in the DB | M |
| A17 | GP claims reconciliation | monitor in `lifespan` (main.py:122), 60 s (`points/claim/reconcile/constants.py`) | job → external service | `api: modules/points/claim/reconcile/service.py:65` (resends `pay_claim`) | — (indirect) | — | yes | no chain change; only the hash format changes | S |
| A18 | Founders KYC approved/rejected → on-chain | `POST /founders/kyc/didit/webhook` (didit_routes.py:352) and `POST /webhooks/didit` (founder/webhook/routes.py:17) | webhook → tx send (KMS) | `api: modules/founder/kyc/didit_routes.py:294-345` → `kyc/service.py:100-131` `setKycApproved` / `incrementKycRejection`; `kyc/mint_service.py:164-196` scans `nextMembershipId`/`getMembership` and calls `approveAndMint` (:97-160); reward via rewards-server `/tickets/founders` (`kyc/reward_service.py:56`) → `rs: transfer_erc20` | UnitSale (addresses `UNIT_SALE_POLYGON_ADDRESS`, `UNIT_SALE_ETHEREUM_ADDRESS`) | **all** chains in `CHAINS` with no environment filter (`get_env_chains` returns `CHAINS`, chain_config.py:38-39) → Polygon **and** Ethereum mainnet; the `amoy` entry has no `unit_sale` → `KeyError` caught per chain [derived from chain_config.py:25-35 + kyc/service.py:104-113] | yes | membership/NFT program (Metaplex Core or custom Anchor); ed25519 KMS signer | L |
| A19 | Founders tier upgrade | `POST /founders/kyc/alchemy/webhook` (alchemy_routes.py:213), accepts an Alchemy **or** QuickNode signature, both with `ALCHEMY_WEBHOOK_SIGNING_KEY` (:65-88) | webhook + read + external service | `alchemy_routes.py:90-101` `getMembership`; `:126-141` updates tier in Dynamo `KYC_TABLE`; `:164-190` pays the upgrade via `/tickets/founders` | UnitSale | all in `CHAINS` | yes | Helius webhook on the membership program | M |
| A20 | Resolve founders referral code | `GET /founders/kyc/referral/resolve/{code}` | RPC read | `kyc/routes.py:53-66` `activeMembership`, `memberships` on all chains | UnitSale | all in `CHAINS` | yes | `getAccountInfo` of the membership PDA | S (if the program exists) |
| A21 | Ambassador payout (USDT) | `POST /api/v2/ambassadors/claim`; `GET /ambassadors/payouts`; `PATCH /ambassadors/recipient-address` (len 42, `ambassador/schemas.py:16`) and `PATCH /users/ambassadors/application/recipient-address` (EVM regex, `ambassador/application/schemas.py:33`) | tx send (KMS) | `api: modules/ambassador/service.py:157` → `payout/service.py:44-95` → `integrations/ambassador_treasury/client.py:111-132` (`balanceOf`, `decimals` checked :56-64, `transfer`, nonce `pending`, receipt) | token `AMBASSADOR_TREASURY_TOKEN_ADDRESS` (`.env.example:64` = USDT Polygon) | `AMBASSADOR_TREASURY_CHAIN_ID` (env; `.env.example:65` = 137) — **does not go through `resolve_chain`** | yes | USDT/USDC SPL `transferChecked`; "nonce superseded" (`payout/service.py:34-37`) has no analogue, becomes blockhash expiry | M |
| A22 | PRO crypto subscription (PaymentProcessor) | `GET /subscription/plans`, `GET /subscription/crypto/checkout`, `GET /subscription/crypto/status`, `POST /subscription/crypto/webhook` (HMAC `PAYMENT_WEBHOOK_SIGNING_KEY`, QuickNode or Alchemy, `subscription/crypto/signature.py`) | RPC read + webhook + indexing | `api: integrations/payment_processor/client.py:130-372` (`getUserById`, `getExternalUserId`, `isPaymentDueFor`, `getUserIdByUUID`, `getConfig`, `getBillingConfig`, `getAnnualPlan`, `getLastAltAmount`, `getPaymentTokenInfo`); `:244-272` `PaymentTaken.get_logs` from `last_synced_block`, max 9500 blocks (`constants.py:21`); writes `subscription_payments.external_reference = "txhash:logindex"` (`subscription/crypto/service.py:64-90`) | PaymentProcessor (`PAYMENT_PROCESSOR_ADDRESS`) | Polygon/Amoy (`resolve_chain("polygon")`, client.py:96) | yes, no flag | **recurring "pull" payment (ERC-20 allowance + keeper)**: on Solana, SPL delegate `approve` + subscription program + crank; rewrite of the contract and the indexer | L |
| A23 | PhilRadio subscription | `GET /subscription/radio/plans`, `/checkout`, `/status`, `POST /subscription/radio/webhook` | same as A22 | `client.py:380-483` (`paymentToken`, `getPrices`, `getBillingConfig`, `getUserCount`, `pageDueUsers`, `processPayments`) | RadioSubscription (`RADIO_SUBSCRIPTION_ADDRESS`) | Polygon/Amoy | yes | same as A22 | L |
| A24 | Radio renewal keeper | GitHub Actions cron `17 * * * *` → ECS task `scripts/renew_radio_subscriptions.py` (`.github/workflows/renew-radio-subscriptions.yml`) | tx send (KMS) | `api: integrations/payment_processor/client.py:464-480` `processPayments` signed by KMS `sign_transaction`, `wait_for_transaction_receipt` | RadioSubscription | Polygon/Amoy, runs in dev **and** prod | yes | Solana crank (Clockwork was discontinued [assumption]; keep cron + signed tx) | M |
| A25 | User wallets | `POST /wallets`, `GET /wallets`, `DELETE /wallets/{address}`, `POST /wallets/link-requests`, `GET /wallets/link-requests/{code}`, `POST /wallets/link-requests/{code}/accept`, `GET /wallets/current` | validation + persistence | EVM regex in `wallet/account/schemas.py:7`, `link/schemas.py:7`, `unlink/routes.py:17`; `.lower()` in `wallet/account/service.py:21` and `link/service.py:26` | — | — | yes | base58 regex 32–44 chars + valid `PublicKey`; **must not** lowercase. Today there is no proof of wallet ownership (no SIWE/`personal_sign`: grep `encode_defunct|recover_message|siwe` empty [measured]); if added, it is ed25519 `signMessage` | M |
| A26 | Current wallet PHL balance | `GET /wallets/current/balance` | RPC read | `api: integrations/phl_token/client.py:22-32` `balanceOf`, always `POLYGON_RPC_URL` + hardcoded mainnet PHL (`phl_token/constants.py:1`) → **dev reads mainnet** [derived] | PHL ERC-20 | Polygon mainnet | yes | `getTokenAccountsByOwner(mint)` / `getTokenAccountBalance` | S |
| A27 | Token resolution / prices / onramp | `POST /wallets/tokens/resolve` (CMC by platform `polygon/ethereum/bsc`, `wallet/token/constants.py:6-11`, check `len==42` :9), `GET /wallets/tokens/prices` (CMC, `PHL_CMC_ID=18984`), `POST /wallets/buy-crypto/checkout` (Onramper `networkWallets`, networks `bsc/ethereum/polygon`, `wallet/onramper/constants.py:24-35`, EVM regex `onramper/schemas.py:25`) | external service + validation | same | — | — | yes | CMC: Solana platform; Onramper: `solana` network and base58 address | S |
| A28 | Luffa (pre-reserved wallet) | `POST /luffa/sign-up`, `GET /luffa/phl-code` (API key) | address persistence | Dynamo `WALLET_TABLE`, key `LUFFA#{wallet.lower()}` (`luffa/repository.py:17`) | — | — | yes | depends on Luffa issuing Solana wallets; lowercase breaks base58 | S |
| A29 | PHL price (off-chain oracle) | used by A1/A2/A15; monitor `earning_price_snapshot` (main.py:121) and `POST /rewards/earnings/internal/price-snapshot` | external service | `api: modules/reward/phl_price/service.py:33-70` (CoinGecko, `phl_price/constants.py:1`) | — | — | yes | change id/platform if Solana PHL has a different listing | S |
| A30 | Rewards KYC via founders wallet | internal (GP claim gate) | read of persisted on-chain data | `api: modules/verification/kyc/service.py:15-27` queries Dynamo `KYC_TABLE` by `address.lower()` | — | — | yes | case-sensitive pubkey index | S |

Dead code found (not called anywhere in the 3 repos read) [measured by grep for callers]:
- `api: modules/founder/kyc/mint_service.py:198` `refund_purchase` (`refund`), `:277` `reject_all_pending_purchases` (→ `:240` `rejectKYC`).
- `api: modules/founder/kyc/kms_signer.py:109` `sign_digest`.
- `rs: services/BlockchainAccount.py` entirely (ape, `networks.polygon.mainnet`, hardcoded addresses) — no import.
- `rs: services/TicketsServices.py:428` `request_claim` (`requestClaim`) — no caller.
- `rs: POST /tickets/wallet_creation` and `POST /tickets/verification` (RewardsTickets.py:123,156 → `transfer_erc20`) — **no caller in philsocial-api** (the client only knows `/tickets`, `/tickets/referrals`, `/tickets/monthly`, `/tickets/founders`, `/claims`, `integrations/rewards_ticket/client.py`). Whether there is an external caller is an [assumption].

---

## (b) Signers and keys

| Signer | Material | Where it is used | Network | File:line | Solana equivalent | Eff. |
|---|---|---|---|---|---|---|
| KMS "deployer" | AWS KMS secp256k1, `AWS_KMS_KEY_ID` (`.env.example:13` = alias `philcoin-deployer`), `ECDSA_SHA_256` signature + `v` recovery | UnitSale `setKycApproved`/`incrementKycRejection`/`approveAndMint`; RadioSubscription `processPayments` (keeper); AmbassadorTreasury `transfer` | Polygon, Ethereum mainnet, Amoy | `api: modules/founder/kyc/kms_signer.py:45` `get_eth_address`, `:64` `sign_transaction`; uses in `kyc/service.py:9`, `kyc/mint_service.py:9`, `integrations/payment_processor/client.py:83`, `integrations/ambassador_treasury/client.py:18` | ed25519 key. AWS KMS with Ed25519 [assumption: check availability in the region]; alternatives Turnkey/Fireblocks/HSM | M |
| Campaign admin | local key `CAMPAIGN_ADMIN_PRIVATE_KEY` (secret in the task-def) | AirdropCampaign `approveCampaign`, `addToWhitelist` | Polygon/Amoy | `api: integrations/web3/client.py:40` (`from_key`), send `:71-92` (EIP-1559, `fee_history`) | ed25519 keypair (ideally in KMS/HSM) | S |
| Sale signer | local key `SALE_SIGNER_PRIVATE_KEY` (`.env.example:69` literally says mainnet should use KMS/HSM) | signs the quote's EIP-712 **and** sends delivery/recovery PHL | `SALE_CHAIN_ID` (signature) + Polygon/Amoy (send) | `api: modules/sale/deps.py:11`; uses `sale/quote/service.py:67`, `sale/webhook/deps.py:26`, `sale/recovery/deps.py` | split: ed25519 quote key (verified in the program) and a delivery hot wallet | M |
| Rewards treasury | `PRIVATE_KEY` (+ `PRIVATE_KEY_PASSWORD` only in the dead ape code) via env or AWS Secrets Manager `AWS_SECRET_NAME` | `createTicketAndClaim`, `requestCustomClaim`, ERC-20 `transfer` (founders, GP claims, wallet_creation, verification) | from `RPC_URL` (chainId read from `w3.eth.chain_id`, TicketsServices.py:171) | `rs: config/secrets.py`, `services/TicketsServices.py:81`, `services/nonce_manager.py`, `services/gp_claims.py` | ed25519 keypair; the `nonce_manager` (global lock + `get_transaction_count`) goes away, blockhash/priority fee management comes in | M |
| Webhook verification | HMAC: `QUICKNODE_SALE_WEBHOOK_TOKEN`, `QUICKNODE_AIRDROP_WEBHOOK_TOKEN`, `ALCHEMY_WEBHOOK_SIGNING_KEY` (founders Alchemy and QuickNode), `PAYMENT_WEBHOOK_SIGNING_KEY` (crypto/radio) | webhook routes | — | `api: modules/airdrop/webhook/verifier.py:5`, `sale/webhook/deps.py:15-22`, `founder/kyc/alchemy_routes.py:65-88`, `subscription/crypto/signature.py` | same HMAC scheme with a Solana provider (Helius uses a fixed auth header [assumption]) | S |

Security note [measured `rs: services/rewardsabi.py:167`]: `RPC_URL` has a hardcoded default with a QuickNode URL **with an embedded token** (value not reproduced here). It is a secret in source code, independent of the migration.

---

## (c) Jobs, indexing, webhooks, listeners

Infra in the repo: philsocial-api runs on ECS Fargate (`.aws/task-def-*.json`, `fargate-deploy-*.yml`); rewards-server on ECS (`rs-extra/.github/workflows/deploy.yml:54` `aws ecs update-service`); **there is no terraform/serverless in these repos** [measured: `git ls-tree` tree]. QuickNode/Alchemy webhooks are configured by hand (doc `api-extra/docs/crypto-payment-webhook-setup.md`, Polygon Mainnet chain 137).

| Job / listener | Where it is scheduled | Frequency | What it does on chain | File:line | Solana equivalent | Eff. |
|---|---|---|---|---|---|---|
| SaleDeliveryRecoveryMonitor | `api: main.py:116` (lifespan, Redis lease) | 60 s | `get_logs` + nonce + PHL resend | `sale/recovery/*` | `getSignaturesForAddress` | M |
| AirdropTxReconcileMonitor | `api: main.py:117` | 60 s, 55 s lease (`airdrop/webhook/constants.py:13-19`) | `get_transaction_status` of pending txs from 2 min to 7 days old | `airdrop/webhook/monitor.py:36-47` | `getSignatureStatuses` | S |
| AirdropRefundMonitor | `api: main.py:118` | 600 s | **GP only** (ledger), no chain [measured `airdrop/funding/refund/service.py`] | — | n/a | — |
| AmbassadorMonitor | `api: main.py:119` | 60 s (`ambassador/constants.py:26`) | confirms receipts, superseded nonce, low-balance alert | `ambassador/monitor.py:66-70` | `getSignatureStatuses` + `getTokenAccountBalance` | S |
| EarningPriceSnapshotMonitor | `api: main.py:121` | 240 s lease | CoinGecko PHL price (off-chain) | `reward/earning/price/snapshot/monitor.py` | n/a (token id only) | S |
| PointsClaimReconcileMonitor | `api: main.py:122` | 60 s (`points/claim/reconcile/constants.py`) | resends `/claims` to rewards-server | `points/claim/reconcile/service.py:65` | n/a | S |
| Radio renewal (keeper) | GitHub Actions cron hourly, dev+prod, ECS task `philsocial-${ENV}-backfill` | 1 h | `pageDueUsers` + `processPayments` (KMS) | `.github/workflows/renew-radio-subscriptions.yml`, `scripts/renew_radio_subscriptions.py:28,66` | Solana crank | M |
| Sale webhook | QuickNode Stream → `POST /sale/webhook/{chain}` | push | Ethereum receipt + Polygon delivery | A3 | Helius/QuickNode Solana | M |
| Airdrop webhook | QuickNode → `POST /airdrops/webhook` | push | topics `CampaignApproved`/`UserWhitelisted` | A10 | same | M |
| Founders webhook | Alchemy or QuickNode → `POST /founders/kyc/alchemy/webhook` | push | UnitSale upgrade event | A19 | same | M |
| PaymentProcessor / Radio webhook | Alchemy GraphQL or QuickNode → `POST /subscription/{crypto,radio}/webhook` | push | `PaymentTaken`, `UserRegistered`, `UserCancelled`, `PaymentSkipped`… (`payment_processor/constants.py:23-53`) | A22/A23 | same | L (together with A22) |
| Payment indexer (pull) | on demand (status/webhook) | — | `PaymentTaken.get_logs` from `last_synced_block` to `block_number`, max 9500 blocks | `payment_processor/client.py:244-272` | cursor by signature (`before`/`until`) or slot | M |
| ClaimConfirmer (rewards-server) | thread in `lifespan` (`rs: main.py` `claim_confirmer.start()`), `CLAIM_CONFIRMER_ENABLED` default true | 20 s (`claim_confirmer.py:16`) | receipts, `get_block("finalized")` with 60-block fallback (:215-219), `ClaimExecuted` logs (`claim_events.py:10,51-60`, chunk 9500) | `rs: services/claim_confirmer.py`, `claim_events.py` | `getTransaction` + program logs; `finalized` commitment | M |
| Monthly dedup (rewards-server) | per `/tickets/monthly` request | — | looks up the user's `ClaimExecuted` by block window (`MONTHLY_DEDUP_*`) | `rs: TicketsServices.py:602` | `getSignaturesForAddress` of the user's PDA | M |
| Backoffice ledger | `bo: cmd/server/main.go:150-158` (boot) + before each daily marketing build (`main.go:183`, `internal/marketing/scheduler.go:165-177`) | daily | Etherscan V2 `getLogs` `chainid=137`, PHL Transfer **leaving** the treasury (`topic1 = treasury`) | `bo: internal/ledger/chain.go:16-82`, `ingest.go:62` | Helius enhanced tx API / `getSignaturesForAddress` of the treasury ATA | M |
| Backoffice rewards ingestor | `bo: cmd/server/main.go:141-143` | `REWARDS_INGEST_SECONDS` (default 300) | does not touch the chain; reads `tx_hash` from PG/Dynamo | `bo: internal/rewards/sources_pg.go:43,99`, `sources_dynamo.go:55` | hash format only | S |
| Manual backfills (one-shot) | `run-backfill.yml` (workflow_dispatch) — only `reconcile_kyc_payments` is in the options list; the others are run by hand [measured `.github/workflows/run-backfill.yml:19-47`] | manual | `reconcile_kyc_payments.py:61,84,122` (`get_logs`), `reconcile_donations_onchain.py:139-203` (`get_logs`, `get_block`), `reconcile_monthly_claims_onchain.py:153-167`, `fix_airdrop_wei.py` | `api-extra/scripts/backfill/*` | rewrite if still needed | S each |

---

## (d) Persisted data (address, txHash, chainId, block, amount in wei)

philsocial-api Postgres types checked in `api-extra/ci/prod_schema.sql` (line indicated) and in the ORM. `gp_claims` and `reward_earning_claims` **are not** in the prod dump → type from the ORM only.

Size rule for Solana [derived]: base58 pubkey = 32–44 chars; base58 signature = 87–88 chars; both **case-sensitive**. So `varchar(42)` and `varchar(64)` only fit an address with room by luck (44 ≤ 64 fits; 44 > 42 does not), `varchar(66)` does not fit a signature, `varchar(128)` does.

### philsocial-api (Postgres)

| Table.column | Type (prod_schema.sql:line) | Content | Fits Solana? | Eff. |
|---|---|---|---|---|
| `wallet_accounts.address` | text NOT NULL (:4314) | address, stored lowercase (`wallet/account/service.py:21`) | size yes; lowercase **no** | M (migration + stop normalizing) |
| `rewards.address` | varchar(256) unique (:3926) | legacy address (no writer in api; read lowercase by the backoffice `bo: internal/ledger/wallets_pg.go:14`) | yes | S |
| `rewards.wallet_claimed` | boolean (:3925) | wallet-creation reward flag | n/a | — |
| `causes.wallet_address` | text (:3054) | cause's donation wallet | yes | S |
| `donations.tx_hash` | **varchar(66)** (:3289) | donation/monthly payout hash | **no** | S (ALTER) |
| `donations.donor_address`, `.cause_address`, `.chain` | text (:3290-3292), `chain` default `POLYGON` | | yes | S |
| `referral_reward_claims.tx_hash` | **varchar(66)** (:3893); `amount numeric(38,18)` | | **no** | S |
| `airdrops.approve_tx_hash` | text (:2716); `total_amount/amount_per_user/total_given numeric(38,18)` (orm :52-55, legacy in wei fixed by `fix_airdrop_wei.py`) | | yes | S |
| `airdrop_participants.wallet_address`, `.tx_hash` | text (:2651, :2654); `reward_amount numeric(38,18)` | | yes | S |
| `ads.payment_chain` | enum `ad_chain` = `'polygon'` (:794-796) | | needs a `solana` value | S |
| `ads.payment_tx_hash` | varchar(128) NOT NULL unique (:2573) | | yes | — |
| `ads.payer_address`, `.recipient_address` | varchar(64) (:2574-2575) | | yes (≤44) | — |
| `sale_orders.buyer_address` | varchar(64) (:3985) | | yes | — |
| `sale_orders.pay_chain` | enum `sale_pay_chain` = `'ethereum'` (:981-983) | | — | S |
| `sale_orders.pay_amount`, `.phl_amount` | numeric(78,0) (orm `sale/order/orm.py:40,42`) | raw/wei values | yes (u64 fits) | S |
| `sale_orders.price_e18` | numeric(38,0) (:3989) | price at 1e18 scale | yes | S |
| `sale_orders.payment_tx_hash`, `.delivery_tx_hash` | varchar(128) unique (:3992-3993) | | yes | — |
| `claim_payments.tx_hash` | varchar(128) (:3084); `chain varchar(32)`, `token varchar(16)`, `amount_raw numeric(78,0)`, `payer_address`/`recipient_address varchar(64)` (:3085-3090) | | yes | — |
| `verified_users.payment_tx_hash` | varchar(128) unique (:4292); `payment_chain varchar(32)`, `payment_token varchar(16)`, `reward_tx_hash varchar(128)` (:4293-4301) | | yes | — |
| `ambassadors.recipient_address`, `ambassador_applications.recipient_address`, `ambassador_payouts.recipient_address` | varchar(64) (:2898, :2845, :2862) | validated with **len 42 / EVM regex** in the API and the backoffice | column yes, validation **no** | S |
| `ambassador_payouts.amount_raw` | numeric(78,0) (:2864) | | yes | — |
| `ambassador_payouts.tx_hash` | varchar(128) (:2866) | | yes | — |
| `ambassador_payouts.nonce` | integer (:2867) | **EVM nonce** | concept does not exist | M |
| `crypto_subscriptions.onchain_user_id` | bigint (:3266) | user id in the contract | becomes pubkey/PDA | M |
| `crypto_subscriptions.primary_wallet`, `.payment_token` | varchar(64) (:3267-3268) | | yes | — |
| `crypto_subscriptions.last_synced_block` | bigint (:3269) | block cursor | becomes slot or signature | M |
| `subscription_payments.external_reference` | varchar(128) (:… `subscription_payments` table) | `"{tx_hash}:{log_index}"` (`subscription/crypto/service.py:76`) | 88+1+n fits; `log_index` does not exist (use instruction index) | S |
| `gp_claims.wallet_address`, `.tx_hash` (api) | text (orm `points/claim/orm.py:56,58`); `amount numeric(38,6)` | | yes | — |
| `reward_earning_claims.wallet_address` | varchar(64) (orm `reward/earning/claim/orm.py:50`) | | yes | — |
| `reward_earning_claims.tx_hash` | varchar(128) (orm :53); `phl_amount numeric(36,18)` | | yes | — |

### philsocial-api (DynamoDB)

| Table (env) | Attribute | File:line | Note |
|---|---|---|---|
| `KYC_TABLE` | hash key `wallet_address` (index `wallet_index` queried with `.lower()`), `founders_reward_tx_hash`, `tier` | `api: modules/founder/kyc/orm.py:13-31` | lowercase key → reindex |
| `WALLET_TABLE` (Luffa) | `PK = LUFFA#{lower(addr)}`, `walletAddress`, `phlCode` | `api: modules/luffa/dynamo_orm.py:21-39`, `repository.py:17` | same |
| `ENGAGEMENT_TABLE` | `txHash` in the `CLAIM#<month>` items | `api: modules/metrics/engagement/orm.py:45`, `reward/social/claim/repository.py:14` | read by the backoffice |
| `SUPPORT_TABLE` | `walletAddress` | `api: modules/support/dynamo_orm.py:34` | display only |

### rewards-server (Postgres)

| Table.column | Type | File:line | Fits Solana? |
|---|---|---|---|
| `gp_claims.user_address` | **String(42)** / `VARCHAR(42)` | `rs: application/models/Tickets.py:75`, `migrations/003_gp_claims.sql:3` | **no** (44) |
| `gp_claims.tx_hash` | **String(66)** / `VARCHAR(66)` | `Tickets.py:79`, `003_gp_claims.sql:7` | **no** |
| `gp_claims.nonce` | BigInteger | `Tickets.py:80` | EVM concept |
| `gp_claims.rewards_amount` | Numeric(38,18) | `Tickets.py:76` | yes |
| `gp_claims` unique index `(user_address, claim_month)` | | `003_gp_claims.sql:14` | address stored lowercase (`repository/GpClaims.py:30`) → breaks base58 |
| `tickets.user_address`, `.tx_hash` | String/VARCHAR without size | `Tickets.py:33,37` | yes |
| `tickets.block_number`, `.claim_id`, `.confirmed_split` | BigInteger, BigInteger, Text | `Tickets.py:41-46` | `block_number` → slot |
| `tickets.rewards_amount`, `.user_amount` | **Float** | `Tickets.py:39,44` | monetary value as float (already a problem today) |
| `wallet_transactions.user_address`, `.tx_hash` | String / VARCHAR | `Tickets.py:52-54` | yes |
| `causes.address` | String | `Tickets.py:13` | yes |

### backoffice-api

| Store | Column | File:line |
|---|---|---|
| SQLite (durable copy in S3 `LEDGER_S3_BUCKET`) `payments` | `tx_hash TEXT`, `log_index INTEGER` (PK), `from_addr`, `to_addr`, `value_raw TEXT`, `block_number INTEGER`, `token` | `bo: internal/ledger/schema.go:4-21` |
| `cursors` | `last_block INTEGER` | `schema.go:24-27` |
| `sweep_cursors` | `last_tx_hash` | `schema.go:29-32` |
| `wallets` | `address TEXT PK` | `schema.go:34-39` |

---

## (e) Chain environment variables (names only; secrets not reproduced)

### philsocial-api — all required (`os.environ[...]`, the app does not start without them) [measured `api: config.py:18,62-83,107`]; all present in the dev and prod `api` and `backfill` task-defs, with templated `$VAR` values (`.aws/task-def-*.json`)

| Var | Type | Use | Solana equivalent | Eff. |
|---|---|---|---|---|
| `POLYGON_RPC_URL`, `ETHEREUM_RPC_URL`, `AMOY_RPC_URL` | RPC | `integrations/web3/constants.py:11-15`; `phl_token/client.py:22`; donations backfill | `SOLANA_RPC_URL` (+ devnet) | S |
| `AWS_KMS_KEY_ID` | signer | `kms_signer.py:51,72` | ed25519 key | M |
| `CAMPAIGN_ADDRESS` | contract | `chain_config.py:9` | program id + PDA | S |
| `CAMPAIGN_ADMIN_PRIVATE_KEY` | **secret** | `web3/client.py:40` | admin keypair | S |
| `TREASURY_PAYMENT_ADDRESS` | address | sale webhook, claim-payment | treasury ATA | S |
| `WALLET_PAYMENT_ADDRESS` | address | ads (`ad/constants.py:12`) | ATA | S |
| `KYC_PAYMENT_ADDRESS` | address | verification (`verification/service.py:68,148`) | ATA | S |
| `AMBASSADOR_TREASURY_TOKEN_ADDRESS`, `AMBASSADOR_TREASURY_CHAIN_ID` | token + chainId | `ambassador_treasury/client.py:29-30` | USDT/USDC SPL mint + cluster | S |
| `SALE_CONTRACT_ADDRESS`, `SALE_CHAIN_ID` | contract + chainId (EIP-712 domain) | `sale/quote/constants.py` | program id | S |
| `SALE_SIGNER_PRIVATE_KEY` | **secret** | `sale/deps.py:11` | keypair | S |
| `SALE_ETHEREUM_USDT_ADDRESS` | token | `sale/constants.py` | (stays EVM if payment stays on Ethereum) | — |
| `UNIT_SALE_POLYGON_ADDRESS`, `UNIT_SALE_ETHEREUM_ADDRESS` | contracts | `chain_config.py:7,18` | membership program id | S |
| `PAYMENT_PROCESSOR_ADDRESS`, `RADIO_SUBSCRIPTION_ADDRESS` | contracts | `payment_processor/client.py:276,383` | program ids | S |
| `QUICKNODE_SALE_WEBHOOK_TOKEN`, `QUICKNODE_AIRDROP_WEBHOOK_TOKEN`, `ALCHEMY_WEBHOOK_SIGNING_KEY`, `PAYMENT_WEBHOOK_SIGNING_KEY` | HMAC **secrets** | webhooks | Solana provider secrets | S |
| `REWARDS_TICKETS_BASE_URL`, `REWARDS_TICKETS_API_KEY` (secret) | external service | `rewards_ticket/client.py:45-46` | same | — |
| `COINMARKETCAP_API_KEY`, `ONRAMPER_API_KEY`/`_SECRET` | external service | tokens/prices/onramp | same | — |
| `KYC_TABLE`, `WALLET_TABLE` | Dynamo keyed by address | | | — |
| `.env.example` lists `BSC_RPC_URL` and `SALE_USDT_ADDRESS_BSC` (`.env.example:70,72`) | — | **not read by the code** [measured: `config.py` has no such keys] | — | — |

**Hardcoded** (non-env) addresses [measured]: `chain_config.py:11-13,21-22,28-32` (USDC/USDT/PHL Polygon; USDC/USDT Ethereum; campaign + PHL/USDT/USDC Amoy); `phl_token/constants.py:1` (PHL Polygon); event topics in `web3/constants.py:3`, `airdrop/webhook/constants.py:9-10`, `payment_processor/constants.py:23-53`; `MIN_PRIORITY_FEE_WEI=30 gwei` (`web3/constants.py:4`).

### rewards-server [measured `rs-extra/.env.example` + grep `get_secret|getenv`]
`RPC_URL` (default with token, see (b)), `REWARDS_CONTRACT_ADDRESS` (default `rewardsabi.py:163`), `ERC20_TOKEN_ADDRESS` (default `:164`), `PRIVATE_KEY` (secret), `PRIVATE_KEY_PASSWORD` (secret; dead code only), `API_KEY` (secret), `AWS_SECRET_NAME`; gas: `REWARDS_PRIORITY_FEE_GWEI`, `REWARDS_FALLBACK_*_GWEI`, `REWARDS_SAFETY_CAP_GWEI`, `REWARDS_DYNAMIC_*_PRIORITY_GWEI`, `REWARDS_USE_FEE_HISTORY`, `REWARDS_FEE_HISTORY_*`, `REWARDS_MAX_SEND_ATTEMPTS`; confirmation: `CLAIM_CONFIRMER_*` (11 vars), `CLAIM_EVENTS_LOG_CHUNK_BLOCKS`, `MONTHLY_DEDUP_*`, `MONTHLY_VERIFY_GRACE_SECONDS`. Equivalent: priority fee in micro-lamports (`ComputeBudgetProgram`), slot-based cursors. Eff. M.

### backoffice-api [measured `bo: internal/config/config.go:185-193`]
`CHAIN_API_KEY` (secret, Etherscan), `CHAIN_API_BASE_URL` (default Etherscan V2), `PHL_TOKEN_ADDRESS`, `PHL_TREASURY_ADDRESS`, `PHL_INFRA_ADDRESS`, `LEDGER_S3_BUCKET`/`_KEY`/`LEDGER_DB_PATH`; `chainid` 137 is a **constant** (`internal/ledger/chain.go:20`). Equivalent: Helius/Solscan API + treasury mint/ATA. Eff. M.

---

## (f) HTTP endpoints that receive or return on-chain data

All with the `/api/v2` prefix (philsocial-api). "In" = receives, "Out" = returns.

| Endpoint | In/Out | Data | Gate |
|---|---|---|---|
| `POST /sale/quote`, `GET /sale/price` | In address; Out EIP-712 signature, `priceE18`, nonce, deadline | A1 | — |
| `POST /sale/order`, `GET /sale/order/{id}` | In address + raw `payAmount`; Out `payment/delivery tx_hash` | A2 | — |
| `POST /sale/webhook/{chain}` | In QuickNode payload | A3 | HMAC |
| `POST /posts/{id}/promote`, `/causes/{id}/promote`, `/communities/{cid}/posts/{id}/promote`, `/communities/{cid}/causes/{id}/promote` | In `txHash`, chain, token | A5 | — |
| `GET /ads/payment/address`, `POST /ads/payment/quote` | Out receiving address, amount in token | A5 | — |
| `POST /verification/payment`, `GET /verification/payment-info`, `GET /verification/payment-methods`, `GET /users/verification-status` | In `txHash`; Out address, network | A6 | — |
| `POST /rewards/claim-payment/verify` | In `txHash`, chain; Out token/amount | A7 | — |
| `POST /airdrops`, `/airdrops/{id}/publish` (internal key), `/airdrops/{id}/approve`, `/airdrops/{id}/whitelist`, `/communities/{cid}/airdrops` (+ `/approve`, `/whitelist`) | In campaign id, wallet; Out `txHash` | A8/A9 | GP-funded skips the chain |
| `GET /airdrops/{id}/participants`, `GET /communities/{cid}/airdrops/{id}/participants` | Out participants' wallet/tx [assumption: the mapper exposes these fields; I did not open the mapper] | — | — |
| `POST /airdrops/webhook` | In QuickNode payload | A10 | HMAC |
| `POST /causes/{id}/donate`, `/communities/{cid}/causes/{id}/donate` | In `txHash`, chain | A11 | 403 with GP on |
| `GET /causes/{id}/donors`, `GET /communities/{cid}/causes/{id}/donors` | Out donors (cause has `walletAddress`, `cause/schemas.py:23`) | — | — |
| `POST /rewards/referral(s)/claim`, `/rewards/social/create-ticket`, `/rewards/social/claim`, `/rewards/earnings/claim/quote`, `/rewards/earnings/claim` | In `walletAddress`; Out `txHash` | A12–A15 | 403 with GP on |
| `POST /rewards/earnings/internal/claims/{id}/settle` | In `txHash` | A15 | internal key |
| `GET /rewards/social/claim`, `GET /rewards/wallet/progress` | Out claim status/tx | — | — |
| `POST /points/claims`, `GET /points/claims/{id}` | In `walletAddress` (regex + EIP-55 checksum, `points/claim/schemas.py:20-29`); Out `txHash`, `phlAmount` | A16 | requires GP on |
| `POST /founders/kyc/didit/webhook`, `POST /webhooks/didit`, `POST /founders/kyc/didit/session` | In wallet in `vendor_data` (regex `WALLET_RE`, `founder/kyc/schemas.py:6`) | A18 | Didit signature |
| `POST /founders/kyc/alchemy/webhook` | In on-chain logs | A19 | HMAC |
| `GET /founders/kyc/referral/resolve/{code}` | Out `wallet_address` | A20 | — |
| `POST /ambassadors/claim`, `GET /ambassadors/payouts`, `PATCH /ambassadors/recipient-address`, `POST /ambassadors/applications`, `PATCH /users/ambassadors/application/recipient-address` | In address; Out `txHash` | A21 | — |
| `GET /subscription/plans`, `GET /subscription/crypto/checkout`, `GET /subscription/crypto/status`, `GET /subscription/radio/plans|checkout|status` | Out `contractAddress`, `chain`, token, `chargeNowRaw`, `renewAmountRaw` (`subscription/crypto/checkout/domain.py:9-20`, `radio/domain.py:10-17`, `crypto/domain.py:29-34`) | A22/A23 | — |
| `POST /subscription/crypto/webhook`, `POST /subscription/radio/webhook` | In events | A22/A23 | HMAC |
| `GET /users/subscription/payments` | Out `external_reference` = `txhash:logindex` | A22 | — |
| `POST/GET/DELETE /wallets…`, `/wallets/link-requests…`, `GET /wallets/current` | In/Out addresses | A25 | — |
| `GET /wallets/current/balance` | Out on-chain PHL balance | A26 | — |
| `POST /wallets/tokens/resolve`, `GET /wallets/tokens/prices`, `POST /wallets/buy-crypto/checkout` | In chain + contract / address | A27 | — |
| `POST /luffa/sign-up`, `GET /luffa/phl-code` | In/Out address | A28 | API key |

rewards-server (all with `x-api-key`, `rs: routers/RewardsTickets.py:45`): `POST /claims`, `POST /tickets`, `POST /tickets/referrals`, `POST /tickets/monthly`, `POST /tickets/founders`, `POST /tickets/wallet_creation`, `POST /tickets/verification`, `GET /tickets/{user_address}` (reads `getClaimRequests` on-chain, TicketsServices.py:741-749), `GET /tickets`, `GET /tickets/{id}/status`.

**Count [derived, manual count of the routes above, all present in `api_routes.tsv`]: 73 endpoints in philsocial-api (out of 559 registered) + 10 in rewards-server + 6 in backoffice-api = 89.** Of these, 7 are chain/KYC webhooks (sale, airdrop, founders alchemy, 2× didit, crypto, radio) and 2 are internal key-protected ones (`/airdrops/{id}/publish`, `/rewards/earnings/internal/claims/{id}/settle`).

---

## (g) backoffice-api (Go, `f11841d`)

It has no RPC client, does not sign and does not send transactions [measured: grep `ethclient|go-ethereum|private_key|kms` empty in `bo:`; `go.mod` without chain libs]. What touches the chain:

| Point | Type | File:line | Network | Active? | Solana equivalent | Eff. |
|---|---|---|---|---|---|---|
| Treasury payments ledger | indexing via external service (Etherscan V2 `logs/getLogs`, `topic0` Transfer, `topic1` = treasury) | `bo: internal/ledger/chain.go:16-82`; cursors `schema.go:24-32`; ingest `ingest.go:62-226` | Polygon 137 constant | only if `LEDGER_S3_BUCKET` is set (`config.go` `Enabled()`) | Helius parsed tx / `getSignaturesForAddress` of the ATA | M |
| Payment→user attribution | address persistence | `bo: internal/ledger/wallets_pg.go:13-16` (`lower(address) FROM rewards`), `ingest.go:276-337` (`PHL_INFRA_ADDRESS`) | — | same | without `lower()` | S |
| Rewards ingestor | reads `tx_hash` | `bo: internal/rewards/sources_pg.go:43` (`referral_reward_claims`), `:99` (`verified_users.reward_tx_hash`), `sources_dynamo.go:55` (engagement `txHash`) | — | if `REWARDS_TABLE_NAME` is set (`main.go:123`) | hash format | S |
| Marketing / reports | SQL with `tx_hash IS NOT NULL` and addresses | `bo: internal/marketing/sources.go:27-37,53,102-105`, `internal/reports/repo_pg.go:28-33`, "every wallet address" report (`marketing/reports.go:159`) | — | if marketing is enabled | format only | S |
| Appoint ambassador | writes `ambassadors.recipient_address` | `bo: internal/philsocial/writer.go:40-44,72`; validation `len=42` (`internal/philsocial/handler.go:104`); route `POST /ambassadors` (`cmd/server/router.go:267`) | — | yes (`philsocial admin` scope) | base58 validation | S |
| Monetization | reads `verified_users` (verification payments) | `bo: internal/monetization/repo_pg.go:189,206` | — | yes | n/a | — |

Backoffice endpoints that return on-chain data (6): `GET /rewards`, `/rewards/user/{userId}`, `/rewards/{id}` (txHash), `GET /marketing/users`, `/marketing/users/{id}`, `/marketing/wallets/shared` (`cmd/server/router.go:165-170,245-247`).

---

## Cross-cutting points (apply to all flows)

1. **Address lowercasing** [measured] in `api: wallet/account/service.py:21`, `wallet/account/link/service.py:26`, `luffa/repository.py:17`, `founder/kyc/*` (KYC Dynamo indexed lowercase), `verification/kyc/service.py:24`, `points/claim/service.py:76,87-88`, `sale/order/repository.py`, `ad/service.py`; `rs: repository/GpClaims.py:30`, `services/gp_claims.py:63`; `bo: internal/ledger/wallets_pg.go:14`. 38 occurrences of `.lower()` on address/wallet in api in total [measured by grep]. Base58 is case-sensitive: lowercasing corrupts the address [derived]. Eff. M (code + migration of already stored data).
2. **EVM validation** [measured]: 9 `^0x…{40}$` regexes in api (`wallet/account/schemas.py:7`, `wallet/account/link/schemas.py:7`, `wallet/account/unlink/routes.py:17`, `wallet/onramper/schemas.py:25`, `points/claim/constants.py:35` + EIP-55 checksum in `points/claim/schemas.py:29`, `founder/kyc/schemas.py:6`, `ambassador/application/schemas.py:33`, `reward/earning/claim/settlement/schemas.py:20`), plus `len 42` (`ambassador/schemas.py:16`, `wallet/token/constants.py:9`, `bo: handler.go:104`) and `is_address` (`sale/order/service.py:28`, `sale/quote/service.py:32`). TxHash `^0x…{64}$`: `ad/schemas.py:58`, `cause/schemas.py:111`, `community/cause/schemas.py:150`, `verification/service.py:26`, `reward/earning/claim/settle/constants.py:3`, `rewards_ticket/constants.py:9`, `reward/claim/payment_verification/service.py:34` (`len==66`). Eff. S (one shared validator).
3. **Decimals** [derived]: PHL has 18 decimals (`chain_config.py:13`) and the code uses 1e18 scales (`price_e18`, `PRICE_E18_SCALE`, `USDT_PHL_SCALE=10**30`, `MAX_DELIVERY_PHL_WEI=10**27`, `value_wei` in rewards-server). SPL stores balances as `u64` (max ≈1.8·10^19); with 18 decimals that would allow only ~18 PHL per account, so PHL on Solana will have ≤9 decimals and all these conversions change. Eff. M.
4. **EVM nonce/gas** goes away: `nonce_manager.py`, `ambassador_payouts.nonce`, `gp_claims.nonce`, "superseded nonce", EIP-1559 `fee_history`, `MIN_PRIORITY_FEE_WEI`. Comes in: recent blockhash (expires in ~60–90 s [assumption]), priority fee in micro-lamports, retry with idempotent resend by signature. Eff. M.
5. **ATA**: every SPL transfer to a new wallet requires creating the Associated Token Account (rent paid by the sender) — affects A3, A16, A21, rewards-server. Eff. S per point, but changes operating cost.

---

## Check of what "we already know"

| Item reported | Result |
|---|---|
| txHash verification "copied 3×" in `ad/payment`, `reward/claim/payment_verification`, `verification/service.py` | **Partial.** `ad/payment/service.py` has no copy: it uses the shared helper `integrations/web3/transfer.py` (`fetch_receipt`/`find_transfer_to`), which `sale/webhook` also uses. There are 2 inline copies: `reward/claim/payment_verification/service.py:43-127` and `verification/service.py:230-289` [measured] |
| address regex in `rewards_ticket/constants.py:9`, `payment_verification/service.py:34`, `wallet/token/constants.py:9` | **Wrong for these 3.** rewards_ticket `:9` is a **txHash** regex; `:34` is a `len==66` txHash check; `wallet/token/constants.py:9` is `EVM_ADDRESS_LENGTH = 42`, not a regex. Address regexes exist in 9 places (list in item 2 of the cross-cutting points) |
| `GpClaims.py:29` lowercase | The `.lower()` is on **line 30** (`:29` is `claim_id=claim_id`) |
| `String(42)` | Exists only in rewards-server (`Tickets.py:75`). In philsocial-api the address is `text` or `varchar(64)`; `varchar(66)` appears in `donations.tx_hash` and `referral_reward_claims.tx_hash` |
| "campaigns `approveCampaign`/`addToWhitelist`" | Confirmed, but the module is **airdrop** (contract `AirdropCampaign`, `integrations/web3/client.py:156,161`), not a "campaigns" module |
| 64 finality blocks | Confirmed only for GP claims (`rs: gp_claims.py:27`). The tickets' `claim_confirmer` uses the `finalized` tag with a **60**-block fallback (`claim_confirmer.py:17,215-219`) |
| donation without checking txHash | Confirmed (`cause/donation/service.py:21-37`), but with GP on the route already returns 403 (`require_legacy_onchain`) |
| ports | Confirmed, and there are two more: `PaymentProcessorProvider` and `RadioSubscriptionProvider` (subclasses of `OnchainSubscriptionProvider`, `payment_processor/port.py:65,73`) |
| Not on the list | Ethereum mainnet is used even in dev (`resolve_chain` only remaps polygon); founders KYC/mint scans **all** chains in `CHAINS` without an environment filter; `PhlTokenClient` always reads Polygon mainnet; the recurring PaymentProcessor/Radio is a pull payment with a keeper; the rewards-server's default `RPC_URL` has an embedded token; `POST /tickets/wallet_creation` and `/tickets/verification` have no caller in api |
