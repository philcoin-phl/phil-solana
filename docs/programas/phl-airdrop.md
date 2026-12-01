# phl_airdrop

Port do `AirdropCampaignLibrary.sol` (+ `Proxy.sol`) de `rewards-contracts/airdrop-campaigns` para Anchor.

- Program id (devnet, ainda não deployado): `91CLiE2W5bZnyUMvHKRmauqc9G132iQc74Q8hbaDCCC9`
- Pasta: `programs/phl-airdrop`
- Testes: `programs/phl-airdrop/tests/test_airdrop.rs` (LiteSVM, SPL Token e Token-2022)

## Função Solidity → instrução

| Solidity | Instrução | Quem assina |
|---|---|---|
| `init(token, admin)` | `initialize(admin)` (mint vem como conta) | qualquer um, uma vez só |
| `updateAdmin(newAdmin)` | `update_admin(new_admin)` | admin |
| `proposeCampaign(start, end, total, perWallet, userId)` | `propose_campaign(campaign_id, start_time, end_time, total_allocation, per_wallet_amount, user_id)` | dono da campanha (transfere `total` para o vault) |
| `approveCampaign(id)` | `approve_campaign` | admin |
| `updateCampaignEndDate(id, newEnd)` | `update_campaign_end_date(new_end_time)` | admin ou dono |
| `pauseCampaign(id)` / `unpauseCampaign(id)` | `pause_campaign` / `unpause_campaign` | admin ou dono |
| `deleteCampaign(id)` | `delete_campaign` | admin ou dono (reembolso vai para a token account do dono) |
| `addToWhitelist(id, user, userId)` | `add_to_whitelist(user, user_id)` | qualquer um (quem assina paga o rent) |
| `claim(id)` | `claim` | o usuário da whitelist |
| `updateCampaignAmounts` | não portada (no-op no Solidity) | — |
| views (`getCampaign`, `isClaimable`, `getWhitelistedUsers`, `getClaimableCampaigns`...) | leitura de contas off-chain | — |

## Contas e PDAs

| Conta | Seeds | Conteúdo |
|---|---|---|
| `Config` | `["config"]` | `admin`, `mint`, `campaign_count`, `bump` |
| `Campaign` | `["campaign", id u64 LE]` | `id`, `owner`, `owner_user_id`, `start_time`, `end_time`, `total_allocation`, `claimed_amount`, `per_wallet_amount`, `unclaimed_whitelisted`, `approved`, `paused`, `deleted`, bumps |
| vault (token account) | `["vault", campaign]` | escrow da campanha, authority = PDA da campanha |
| `WhitelistEntry` | `["whitelist", campaign, user]` | `campaign`, `user`, `user_id`, `claimed`, `bump`. Existir = estar na whitelist |

## O que mudou em relação à EVM e por quê

- **Proxy por seletor → upgrade authority do programa.** `setImplementation` não existe; upgrade é `solana program deploy` com a upgrade authority.
- **`approve` + `transferFrom` → transferência direta.** O proponente assina o `propose_campaign` e o programa faz `transfer_checked` da token account dele para o vault. Não tem allowance.
- **Um vault por campanha** em vez de um saldo único no contrato. O reembolso e o claim só mexem no escrow daquela campanha.
- **Loop sobre a whitelist → contador.** O Solidity percorre `_whitelistAddresses` para contar quem ainda não fez claim (em `addToWhitelist` e `deleteCampaign`). Aqui `unclaimed_whitelisted` sobe no join e desce no claim. Mesmo resultado, custo constante.
- **Id da campanha vira argumento.** O PDA precisa do id antes da execução, então o cliente lê `config.campaign_count` e manda `campaign_count + 1`; qualquer outro valor falha com `InvalidCampaignId`. Duas propostas simultâneas: a segunda falha e o cliente reenvia.
- **`uint256` → `u64` para valores e `i64` para tempo** (tipos nativos do SPL Token e do `Clock`). `userId` (que vem de `uuid_to_bigint`) vira `u128`.
- **`approveCampaign` exige campanha existente.** No Solidity dava para aprovar um id que ainda não existia (e a campanha nascia aprovada). Aqui a conta precisa existir.
- **Erros sem mensagem própria:** entrar duas vezes na whitelist falha porque a conta `WhitelistEntry` já existe (erro do system program, não `AlreadyWhitelisted`); claim sem estar na whitelist falha porque a conta não existe (erro do Anchor, não `NotWhitelisted`). `AlreadyClaimed` no join está coberto pelo mesmo caminho: quem já fez claim tem a conta.
- **Token-2022 aceito** via `token_interface`. Mint com extensão de transfer fee quebraria a contabilidade (o vault receberia menos que `total`); o PHL de devnet é SPL Token clássico, então não foi tratado.

## Regras mantidas de propósito (inclusive as estranhas)

- `add_to_whitelist` **não restringe quem chama**, igual ao contrato atual (achado já listado em `mapa-integracoes-blockchain.md` §2.9). Qualquer carteira pode colocar qualquer endereço na whitelist até esgotar a alocação. Se for para restringir ao admin, é trocar `payer` por `has_one = admin`.
- Campanha **pausada ou deletada permite claim fora da janela de tempo** (o `if (!deleted && !paused)` do `_claim`).
- `pause`/`unpause` funcionam em campanha deletada.
- `initialize` é de quem chamar primeiro (como o `init` da library). Rodar no mesmo script do deploy.

## O que ficou de fora

- `updateCampaignAmounts` e `isCorrectAmounts`: no Solidity já não fazem nada (mantidas só por compatibilidade de ABI).
- Funções de leitura: viram `getProgramAccounts` com filtro `memcmp` (por `owner` em `Campaign`, por `user` em `WhitelistEntry`) no backend/web.
- Fechamento de contas (recuperar rent de campanhas encerradas): não existe no original.
- Migração das 1.168 campanhas e do escrow da Polygon: fora do escopo deste programa.
