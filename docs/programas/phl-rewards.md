# phl_rewards

Port do `RewardsLibrary.sol` (V1) + `RewardsLibraryV2.sol` (V2.1, só `createTicketAndClaim`) de `rewards-contracts/rewards` para Anchor.

- Program id (devnet, ainda não deployado): `GbUpEe6xjs2Mn8iLycxqkYZHjKRXar74hzfSxK76i1fP`
- Pasta: `programs/phl-rewards`
- Testes: `programs/phl-rewards/tests/test_rewards.rs` (LiteSVM, SPL Token e Token-2022)

## Qual versão está viva na Polygon

Pelo `broadcast/UpgradeToV21.s.sol/137/run-latest.json`, na Polygon mainnet (chain 137) o proxy `0x3E4144Fc80d18AC54B5A6e080005964896730F8B` roteia o seletor `0x866f4ea5` (`createTicketAndClaim`) para o `RewardsLibraryV2` (V2.1, `0xd4f9…edad`). Todos os outros seletores continuam no V1. O `DeployAmoyFull.s.sol` é o ensaio completo na Amoy (chain 80002).

Este port segue a mesma divisão: `create_ticket_and_claim` tem o comportamento V2.1 (não grava o ticket, só incrementa o contador e emite evento); o resto segue o V1.

## Função Solidity → instrução

| Solidity | Instrução | Quem assina |
|---|---|---|
| `initRewards(token, manager, feeReceiver, userPct, charityPct, devPct, claimDelay)` | `initialize(params)` (mint vem como conta, cria o vault) | qualquer um, uma vez só |
| `updateConfig(...)` | `update_config(params)` (campos `Option`) | manager |
| `requestClaim(user, amount, charities, sharePercents)` | `request_claim(claim_id, user, amount, charities)` | manager (paga o rent do ticket) |
| `requestCustomClaim(user, amount, charities, sharePercents, delay)` | `request_custom_claim(claim_id, user, amount, charities, delay)` | manager (paga o rent do ticket) |
| `cancelClaim(id)` | `cancel_claim` | manager |
| `claim(id)` | `claim` | qualquer um, depois de `claim_time` |
| `claimSingleInstant(id)` | `claim_single_instant` | manager, ignora o delay |
| `createTicketAndClaim(user, amount, charities, sharePercents)` (V2.1) | `create_ticket_and_claim(user, amount, charities)` | manager |
| `claimAll()` | não portada (ver abaixo) | — |
| — | `withdraw(amount)` (nova) | manager |
| views (`getClaimRequests`, `getSingleClaimRequest`, `getAllClaimableRequests`, `getTotalPendingAmount`, `isClaimable`, `lastId`, `getConfig`) | leitura de contas off-chain | — |

`charities` é `Vec<CharityShare { receiver: Pubkey, share_bps: u16 }>`, no máximo 10. As token accounts das charities vão em `remaining_accounts`, **na mesma ordem** do vetor (mutáveis). Em `claim`/`claim_single_instant` a ordem é a do vetor gravado no `ClaimRequest`.

Split (igual ao Solidity, arredondamento para baixo):
- usuário: `amount * user_share_bps / 10000`
- fee receiver: `amount * development_share_bps / 10000`
- cada charity: `(amount * charity_share_bps / 10000) * share_bps / charity_share_bps`

## Contas e PDAs

| Conta | Seeds | Conteúdo |
|---|---|---|
| `Config` | `["config"]` | `manager`, `fee_receiver`, `mint`, `user_share_bps`, `charity_share_bps`, `development_share_bps`, `claim_delay`, `max_claim_amount`, `claim_count`, bumps |
| vault (token account) | `["vault"]` | saldo de PHL que paga todos os claims, authority = PDA `config` |
| `ClaimRequest` | `["claim", id u64 LE]` | `user` (offset 8, para `memcmp`), `id`, `amount`, `claim_time`, `status` (`Pending`/`Rejected`/`Claimed`), `bump`, `charities` |

Contas de token por instrução de pagamento: `user_token_account` (authority = usuário), `fee_receiver_token_account` (authority = `config.fee_receiver`), ambas do mint do config. Não precisam ser ATA, mas precisam existir.

Eventos: `ClaimRequested { user, id, amount, claim_time }`, `ClaimCanceled { id }`, `ClaimExecuted { id, user, amount, user_amount, development_amount, charities, charity_amounts }` (mesmos campos do evento V2.1).

## O que mudou em relação à EVM e por quê

- **Quem paga: allowance do manager → vault do programa.** No Solidity todo pagamento é `safeTransferFrom(manager, ...)` contra o allowance que o manager deu ao proxy. Aqui os pagamentos saem do vault PDA `["vault"]`. Assim `claim` (que qualquer um pode chamar) funciona sem o manager assinar. Abastecer o vault = transferência SPL comum para o endereço do vault. `withdraw` (só manager) tira saldo de volta.
- **Destinatários precisam de token account.** EVM transfere para endereço; Solana transfere para token account. Usuário, fee receiver e cada charity precisam ter token account do mint antes da instrução. O programa confere `mint` e `owner` de cada uma.
- **Id do ticket vira argumento em `request_claim`/`request_custom_claim`.** O PDA precisa do id antes da execução: o cliente lê `config.claim_count` e manda `claim_count + 1`. Qualquer outro valor falha com `InvalidClaimId` (6010). O contador é o mesmo de `create_ticket_and_claim` (igual ao Solidity), então se os dois concorrerem um falha e o cliente reenvia.
- **`create_ticket_and_claim` não grava nada além do contador** (comportamento V2.1). Não cria `ClaimRequest`; o recibo é o evento `ClaimExecuted`.
- **`ClaimExecuted` sai em todo pagamento** (`claim`, `claim_single_instant`, `create_ticket_and_claim`). No Solidity só o caminho V2.1 emitia. `ClaimRequested` de `create_ticket_and_claim` leva `claim_time = agora`, como o V2.1.
- **`claimAll` não foi portada.** Iterar os tickets do usuário exige passar cada ticket e as token accounts das charities de cada um; o equivalente é o cliente montar várias instruções `claim` na mesma transação (ou em várias).
- **`uint256` wei → `u64` em unidades base do mint.** `MAX_CLAIM_AMOUNT = 5000e18` virou `max_claim_amount = 5000 * 10^decimals`, calculado no `initialize` a partir do mint. Percentuais continuam em basis points (`u16`).
- **Arrays paralelos → vetor de struct.** `charities[]` + `sharePercents[]` virou `Vec<CharityShare>`. O erro `WrongCharityData` deixa de existir.
- **`updateConfig` com `Option` em vez de zero como sentinela.** Valor inválido agora reverte (no Solidity era ignorado em silêncio). `claim_delay = 0` passa a ser possível (no Solidity, 0 significava "não mexe"). O `token` não é trocável: o vault está preso ao mint.
- **Soma dos três shares limitada a 10000** (em `initialize` e `update_config`). O Solidity só validava cada um entre 1 e 10000. A config viva (5000/4000/1000, `contract_config.py` do rewards-server) passa.
- **Claim/cancel de id inexistente falha por conta ausente** (erro do Anchor). No Solidity o mapping devolve um registro zerado com `status = Pending` e `user = address(0)`; o resultado dependia do token aceitar transferência para o endereço zero.
- **Filtros de `amount > MAX_CLAIM_AMOUNT` nas views e no claim** não foram portados: o programa nunca cria ticket acima do limite.
- **Proxy por seletor → upgrade authority do programa.** `setImplementation` não existe.
- **Rent do `ClaimRequest`.** Cada `request_claim` cria uma conta de 410 bytes paga pelo manager (`solana rent 410` local: 0,00138535 SOL). As contas não são fechadas, igual ao Solidity que mantém o histórico.
- **Token-2022 aceito** via `token_interface`. Mint com transfer fee quebraria o split; o PHL de devnet é SPL Token clássico.
- `initialize` é de quem chamar primeiro (como `initRewards`). Rodar no mesmo script do deploy.

## O que o rewards-server precisa mudar

Referência: `app/application/services/TicketsServices.py` e `claim_events.py` em `origin/HEAD`.

1. **Cliente e assinatura.** `web3`/ABI → cliente Solana com o IDL `target/idl/phl_rewards.json`. A chave do manager vira um keypair Solana; ele assina e paga a taxa (SOL no lugar de MATIC). Toda a lógica de gás EIP-1559 (`get_gas_fees`, `_get_dynamic_priority_fee`, nonce collision) sai; no lugar entra compute budget / priority fee, se precisar.
2. **Financiamento.** Hoje o manager mantém saldo + `approve` para o proxy. Passa a ser: manter PHL no vault (`["vault"]` do programa). O `transfer_erc20` (pagamento direto sem split) continua sendo uma transferência SPL simples da carteira do manager, fora do programa.
3. **Valores.** `Web3.to_wei(x, "ether")` → `int(x * 10**decimals)` do mint PHL na Solana. Limite: 5000 PHL por ticket. Percentuais continuam `int(donation.percentage * 100)`.
4. **Endereços.** Usuário e charities passam a ser pubkeys Solana (`cause_address` precisa de endereço Solana). Antes da instrução, incluir na mesma transação `create_associated_token_account_idempotent` para usuário, fee receiver e cada charity, e passar as ATAs das charities como `remaining_accounts` na ordem de `donations`.
5. **`request_claim` / `request_custom_claim`.** Ler `config.claim_count`, mandar `claim_id = claim_count + 1` e o PDA `["claim", claim_id LE]`. Em `InvalidClaimId` (6010), reler e reenviar.
6. **`getClaimRequests(user)`** → `getProgramAccounts` do programa com filtro `memcmp` no offset 8 = pubkey do usuário (e no discriminator de `ClaimRequest`).
7. **`claim_events.py`.** Não há `get_logs` por tópico. Para o dedup mensal e a confirmação: ler o `ClaimExecuted` dos logs da própria transação (`Program data:` decodificado pelo IDL) e, para varrer histórico, `getSignaturesForAddress` na token account do usuário (ou no programa) + decodificar os eventos. Os valores vêm em unidades base, não wei (`from_wei(..., "ether")` → dividir por `10**decimals`).
8. **Status do ticket.** `tx_hash` vira assinatura base58; o status "completed" deve esperar confirmação `confirmed`/`finalized`.

## O que ficou de fora

- `claimAll` (ver acima).
- Views: viram leitura de conta (`Config`, `ClaimRequest`) no backend.
- Fechamento de `ClaimRequest` para recuperar rent: não existe no original.
- Migração dos tickets pendentes e do saldo da Polygon: fora do escopo deste programa.
