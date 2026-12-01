# phl_sale

Port do `PHLSale.sol` (venda OTC de PHL com cotação assinada pelo backend) para Anchor.

- Program id (devnet): `DbwFoJW2yy9gPYxj57zBfCoEDz5dvUeJaDMEg4sobm2E`
- Pasta: `programs/phl-sale`. Testes: `programs/phl-sale/tests/test_buy.rs` (LiteSVM).

## Função → instrução

| Solidity | Anchor | Quem chama |
|---|---|---|
| `constructor(usdt, phl, treasury, quoteSigner, minPriceE18, maxUsdtPerTx, owner)` | `initialize(params)` + contas `usdt_mint`, `phl_mint` | quem deploya (primeiro a chamar) |
| `buy(usdtAmount, priceE18, deadline, nonce, signature)` | `buy(usdt_amount, price_e18, deadline, nonce)` precedida de uma instrução Ed25519 | comprador |
| `setQuoteSigner` / `setTreasury` / `setMinPriceE18` / `setMaxUsdtPerTx` | `set_quote_signer` / `set_treasury` / `set_min_price_e18` / `set_max_usdt_per_tx` | owner |
| `transferOwnership` (Ownable) | `set_owner` | owner |
| `pause` / `unpause` | `set_paused(bool)` | owner |
| `withdrawPHL(to, amount)` | `withdraw_phl(amount)`, destino = conta de token PHL qualquer | owner |
| `recoverToken(token, to, amount)` | `recover_token(amount)`, origem = conta de token do config com mint ≠ PHL | owner |
| `quotePhlOut` / `availableInventory` (view) | sem instrução: `phl_out = usdt_amount * scale / price_e18`; estoque = saldo do `phl_vault` | cliente |

## Contas e PDAs

| Conta | Endereço | Conteúdo |
|---|---|---|
| `config` | PDA `["config"]` | owner, quote_signer, treasury, usdt_mint, phl_mint, min_price_e18 (u128), max_usdt_per_tx (u64, 0 = sem limite), scale (u128), paused, bump |
| `phl_vault` | ATA(`config`, `phl_mint`) | estoque de PHL. Abastecer = transferir PHL para esse ATA |
| `used_quote` | PDA `["quote", nonce(32 bytes)]` | criada no `buy` (paga pelo comprador, ~0,0012 SOL). Existir = nonce usado. Guarda o `buyer` |
| `treasury_usdt` | conta de USDT com `owner == config.treasury` | recebe o pagamento |

`scale = 10^(phl_decimals + 18 − usdt_decimals)`. Com PHL 9 e USDT 6, `scale = 10^21` (no EVM era 10^30 com PHL 18).

## Mensagem assinada (Ed25519)

144 bytes, campos em ordem fixa, inteiros little-endian:

| offset | tamanho | campo |
|---|---|---|
| 0 | 16 | ASCII `PHLSale:quote:v1` (domínio + versão) |
| 16 | 32 | program id do `phl_sale` (substitui `chainId` + `verifyingContract`) |
| 48 | 32 | `buyer` (pubkey do comprador, signer do `buy`) |
| 80 | 8 | `usdt_amount` u64 |
| 88 | 16 | `price_e18` u128 |
| 104 | 8 | `deadline` i64 (unix segundos, comparado com `Clock::unix_timestamp`) |
| 112 | 32 | `nonce` (32 bytes aleatórios, igual ao backend atual) |

O backend assina esses 144 bytes crus com a chave Ed25519 do `quote_signer` (sem hash antes: Ed25519 faz o próprio hash; AWS KMS Ed25519 deve usar `MessageType=RAW`). Não há prefixo de cluster: devnet e mainnet usam o mesmo layout, então use chaves de signer diferentes por cluster.

A transação do comprador é `[ed25519_verify, buy]`. A instrução imediatamente anterior ao `buy` tem que ser do programa `Ed25519SigVerify111111111111111111111111111` com exatamente 1 assinatura, todos os `*_instruction_index = 0xFFFF` (dados na própria instrução), pubkey = `config.quote_signer` e mensagem = os 144 bytes recalculados on-chain a partir dos argumentos. Qualquer divergência → `InvalidSignature`; ausência → `MissingEd25519Instruction`. No web3.js: `Ed25519Program.createInstructionWithPublicKey({ publicKey, message, signature })`.

## Mudanças EVM → Solana

- EIP-712 + `ecrecover` → Ed25519 verificado pelo programa nativo e lido por introspecção (`sysvar instructions`).
- `mapping usedNonce` → PDA por nonce. Replay falha na criação da PDA (o System Program rejeita a conta já existente; não há erro `NonceAlreadyUsed` próprio). O aluguel da PDA fica com o programa (não há close).
- `safeTransferFrom` com approve → `transfer_checked` assinado pelo próprio comprador; sem approve.
- `nonReentrant` → desnecessário (sem reentrância de CPI para o próprio programa).
- `usdtAmount`/`phlOut` uint256 → u64 (limite do SPL); `priceE18` → u128. Aritmética checada; overflow → `MathOverflow`.
- `treasury` é a pubkey dona da conta de USDT, não a conta em si.
- Um só `token_program` para USDT e PHL (os dois precisam estar no mesmo: SPL Token clássico ou Token-2022).
- O comprador precisa já ter o ATA de PHL (o cliente cria com `createAssociatedTokenAccountIdempotent` na mesma transação).

## Deixado de fora

- Eventos administrativos (`QuoteSignerChanged`, `TreasuryChanged`, etc.). Só `Purchased` é emitido; o estado novo é lido do `config`.
- Views `quotePhlOut`/`availableInventory` (cálculo e saldo feitos no cliente).
- Proteção contra front-run do `initialize`: qualquer um pode chamar primeiro. Em devnet, chamar logo após o deploy; para mainnet, amarrar ao upgrade authority.
- Transferência de owner em dois passos (o original também é de um passo).
- Mudança do backend (`sale/quote`) para assinar o layout acima e casar o pedido por nonce/id em vez de endereço.
