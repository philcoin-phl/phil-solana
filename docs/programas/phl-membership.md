# phl_membership

Port do `MembershipSale.sol` (venda Founders: KYC, referral, escrow) e do `MembershipCertificate.sol` (ERC-721 com trava de transferência) para um único programa Anchor.

- Program id (devnet): `E3QrV3ECT3gHWWPcc6i53Zy9NXBqTYB68uZd3RDgdB4p`
- Pasta: `programs/phl-membership`. Testes: `programs/phl-membership/tests/test_membership.rs` (LiteSVM, 6 testes).
- Build: `cargo build-sbf --manifest-path programs/phl-membership/Cargo.toml`. O `anchor build` falha no lint de segurança por causa da conta `instructions_sysvar` (`UncheckedAccount` com `address = Sysvar1nstructions…`), o mesmo caso do `phl_sale`. Para destravar: `skip-lint = true` no `Anchor.toml`.

## MembershipSale: função → instrução

| Solidity | Anchor | Quem chama |
|---|---|---|
| `initialize(certificate, treasury)` + `MembershipCertificate.initialize(name, symbol, lockDuration)` | `initialize(treasury, kyc_signer, transfer_lock_duration)` | quem deploya, que vira owner |
| `purchaseMembership(tier, token, maxPayment, referrer)` | `purchase_membership(tier, max_payment, referrer: Option<Pubkey>)`: pagamento vai para o escrow | comprador |
| `purchaseMembershipOnChainKyc(...)` | `purchase_membership_with_kyc(tier, max_payment, referrer, kyc_expires_at: Option<i64>)`: paga na hora e minta o certificado | comprador |
| `upgradeMembership(newTier, token, maxPayment)` | `upgrade_membership(new_tier, max_payment)` | comprador |
| `approveKYC(id)` | `approve_kyc`: libera o escrow | owner |
| `approveAndMint(id, rewardAmount)` | `approve_and_mint` (sem `rewardAmount`, ver "Fora do escopo") | owner |
| `rejectKYC(id)` | `reject_kyc` | owner |
| `mintCertificate(id, rewardAmount)` | `mint_certificate` | owner |
| `refund(id)` / `selfRefund(id)` | `refund` / `self_refund` (mesmas contas) | owner / comprador com ≥ 2 rejeições |
| `setKycApproved(wallet, approved)` | `set_kyc_approved(wallet, approved)` | owner |
| `batchSetKycApproved(wallets)` | várias `set_kyc_approved` na mesma transação | owner |
| `incrementKycRejection(wallet)` | `increment_kyc_rejection(wallet)`, com a membership ativa como conta opcional | owner |
| `setTreasury` / `setFeeRecipient` / `setProcessFeeUsd` / `setTierDuration` | `set_treasury` / `set_fee_recipient` / `set_process_fee_usd` / `set_tier_duration` | owner |
| `addPaymentToken(token, priceFeed, decimals)` | `add_payment_token(price_usd_e8)`: decimais lidos do mint, cria o vault | owner |
| (Chainlink `latestRoundData`) | `set_payment_token_price(price_usd_e8)` | owner |
| `removePaymentToken` | `remove_payment_token` | owner |
| `pause` / `unpause` | `pause` / `unpause` | owner |
| `emergencyWithdrawToken(token, to, amount)` | `emergency_withdraw_token(amount)`, só o saldo livre (vault − escrow) | owner |
| `transferOwnership` (Ownable) | `transfer_ownership(new_owner)` | owner |
| (novo) | `set_kyc_signer(kyc_signer)` | owner |
| views (`getMembership`, `calculatePayment`, `isActiveMembership`…) | sem instrução: o cliente lê as contas e aplica a fórmula abaixo | cliente |

## MembershipCertificate: função → instrução

| Solidity | Solana |
|---|---|
| `mint(to, tier, ts)` (só o Sale) | dentro de `purchase_membership_with_kyc`, `approve_and_mint`, `mint_certificate` e `upgrade_membership` |
| `burn(tokenId)` (só o Sale) | dentro de `upgrade_membership`: burn pelo PDA `config`, que é o permanent delegate do mint |
| `_update`: transferência bloqueada até `transferUnlockTime` | mint Token-2022 com `NonTransferable` + `transfer_certificate`, liberada só a partir de `transfer_unlock_time` |
| `setTransferLockDuration` | `set_transfer_lock_duration(duration)` |
| `setMembershipSale` | não existe: o mesmo programa vende e minta |
| `getCertificateData` / `tokenURI` | conta `certificate`. Sem URI (sem Metaplex) |

**Trava de transferência.** Cada certificado é um mint Token-2022 com 0 decimais, supply 1, extensões `NonTransferable` e `PermanentDelegate` (= `config`), mint authority `config` e sem freeze authority. Um `transfer_checked` direto sempre falha. A instrução `transfer_certificate` faz o papel da transferência ERC-721 depois do desbloqueio:
1. Exige que o signer seja `certificate.holder` e que `now >= transfer_unlock_time`.
2. Queima o token do holder e minta 1 no ATA do destinatário. O supply continua 1.
3. Atualiza `certificate.holder`.

Como no Solidity, transferir o certificado não move a membership (`member.active_membership` continua com o comprador).

## Contas e PDAs

| Conta | Seeds | Conteúdo |
|---|---|---|
| `config` | `["config"]` | owner, kyc_signer, treasury, fee_recipient (default = sem fee), process_fee_usd, next_membership_id (começa em 1), transfer_lock_duration, tiers[3] {price_usd, active, duration_seconds}, paused, bump |
| `payment_token` | `["payment_token", mint]` | mint, decimals, price_usd_e8 (0 = stablecoin 1:1), price_updated_at, is_active, total_escrowed, bump |
| `vault` | ATA(`config`, mint) | escrow e saldo livre do token de pagamento |
| `member` | `["member", wallet]` | wallet, kyc_approved, kyc_approved_at, kyc_rejection_count, referrer, active_membership, bump. Junta `isKycApproved`, `kycApprovedAt`, `kycRejectionCount`, `referrerOf` e `activeMembership` |
| `membership` | `["membership", id u64 LE]` | mesmos campos do struct `Membership` (u64 no lugar de uint128), `certificate_mint` no lugar de `certificateId`, status `Pending/Approved/Minted/Rejected/Refunded/Upgraded` |
| `certificate_mint` | `["certificate_mint", id u64 LE]` | mint Token-2022 do certificado. Id do certificado = id da membership |
| `certificate` | `["certificate", id u64 LE]` | membership_id, mint, holder, tier, purchase_timestamp, transfer_unlock_time, bump. Fechada no upgrade (equivale ao `delete certificates[id]`) |

Tiers default: 200, 500 e 1000 USD (6 decimais). Tokens de teste: USDT 6 decimais, PHL 9.

## Preço (no lugar do Chainlink)

- `amount = usd_value` (6 decimais), ajustado para os decimais do token.
- Com `price_usd_e8 > 0`: `amount = usd_value * 1e8 / price_usd_e8`, ajustado para os decimais. A compra reverte com `StalePrice` se `now − price_updated_at > 24h`, a mesma regra do `MAX_PRICE_AGE`.
- No devnet o owner seta o preço. Na mainnet o caminho é ler um feed Pyth (`PriceUpdateV2`) no lugar do `price_usd_e8`.
- Fee = `process_fee_usd` convertido do mesmo jeito. Fica 0 se a fee ou o `fee_recipient` for 0.

## Referral (igual ao `_executePurchase`)

- Se o comprador ainda não tem referrer e o `referrer` passado é elegível e diferente dele, o referrer é gravado. Elegível = membership ativa, tier ≥ 2, `Minted` e não expirada.
- L1 recebe 15% e L2 (referrer do L1, se diferente do comprador e elegível) recebe 5% do `payment_amount`. A tesouraria recebe o resto. A fee vai para o `fee_recipient`.
- Contas opcionais: `referral.referrer_l{1,2}_member` e `referrer_l{1,2}_membership` (a membership ativa do referrer), mais `payouts.referrer_l{1,2}_token`.
- Se o referrer já está gravado, as contas dele são obrigatórias (`InvalidReferrerAccounts`). Assim o cliente não consegue omitir o referrer para mandar a comissão para a tesouraria.

## Mensagem KYC assinada (Ed25519)

O Solidity não tem assinatura de KYC: o owner (KMS) grava `isKycApproved`. O port mantém esse caminho (`set_kyc_approved`) e acrescenta uma atestação do `kyc_signer`, aceita em `purchase_membership_with_kyc` quando `member.kyc_approved` ainda é falso. Quando a atestação é válida, o programa grava `kyc_approved = true` (o upgrade depois exige isso).

A mensagem tem 93 bytes, com inteiros little-endian:

| offset | tamanho | campo |
|---|---|---|
| 0 | 21 | ASCII `phl-membership:kyc:v1` |
| 21 | 32 | program id do `phl_membership` |
| 53 | 32 | wallet do comprador (signer da compra) |
| 85 | 8 | `expires_at` (i64, unix seconds). Precisa ser `> now`, e o mesmo valor vai como `kyc_expires_at` |

A transação precisa ter, **imediatamente antes** da compra, uma instrução do programa `Ed25519SigVerify111…` com:
- uma única assinatura;
- os três `instruction_index` = `0xFFFF` (dados na própria instrução);
- pubkey = `config.kyc_signer`;
- mensagem idêntica à da tabela.

O runtime verifica a assinatura. O programa lê a instrução pelo sysvar de instruções e confere pubkey e mensagem. O layout dos dados está no helper `ed25519_instruction` dos testes.

## Mudanças EVM → Solana

- **Pagamento.** Só tokens SPL ou Token-2022, sem ETH nativo (`address(0)`). Para SOL, usar wSOL como token. Os pagamentos sem escrow vão direto do comprador para tesouraria, referrers e fee, sem passar pelo contrato.
- **Ids.** Certificado e membership têm o mesmo id. No EVM eram contadores separados.
- **Payouts.** As contas de destino são contas de token cujo `owner` é a tesouraria, o referrer ou o `fee_recipient`, validadas no programa.
- **Proxy.** O UUPS vira a upgrade authority do programa. `Initializable` vira a PDA `config` criada uma vez.
- **Overflow.** Toda a aritmética é checada. `reentrancy` não se aplica.

## Fora do escopo

- **Reward token.** Ficaram de fora `rewardToken`, `tierRewardAmounts`, `rewardReceived`, `setRewardToken`, `setTierReward` e o `rewardAmount` de `approveAndMint`/`mintCertificate`. Na mainnet `rewardToken = 0x0` e o reward sai pelo rewards-server (`docs/migracao/inventarios/4-contratos.md`).
- **Eventos.** Não há eventos. O backend lê o estado (`getMembership`), e aqui lê as contas `membership`.
- **Metadados.** Sem `tokenURI`/Metaplex.
- **ETH nativo.** `emergencyWithdrawETH` não foi portado.
- **Views.** Sem instruções de view.
- **Feed Pyth.** Não integrado (só o preço setado pelo owner).
