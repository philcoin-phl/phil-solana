# phl_pool

Porte do `PHLSizedFeeHook` (`phil-contracts/src/pool/PHLSizedFeeHook.sol`) para Solana. Na Polygon o hook roda dentro de uma pool Uniswap v4. Raydium e Orca não têm hooks, então este programa é a própria pool: produto constante PHL/USDT, com as regras do hook aplicadas no swap.

Program id: `9GCoKGXADt8Cjp7EAuxBSN8UCD2oD179smZHFVeQhev1` (keypair em `target/deploy/phl_pool-keypair.json`). Não deployado.

## Regra do hook → onde está

| Regra (Solidity) | Solana |
|---|---|
| `buyFeePips` na compra (`_beforeSwap`, `!zeroForOne`) | `buy` → `pricing::quote_buy` |
| fee de venda dimensionada (`quoteSellFeePips`, `_feeIntegral`) | `pricing::quote_sell_fee_pips` / `fee_integral` |
| `SellBelowMinimum` | `pricing::quote_sell` |
| `SellAboveDailyCap` só com `capActive()` | `pricing::quote_sell` + `Pool::cap_active` |
| `_soldToday` com dia `block.timestamp / 1 days` | PDA `SellRecord { day, sold }`, `day_of(unix_timestamp)` = `unix_timestamp / 86400` (dia UTC) |
| `setFeeCurve`, `setLimits`, `setCapExpiry` + validações | `set_fee_curve`, `set_limits`, `set_cap_expiry` → `Pool::set_*` (`state.rs`) |
| `Ownable2Step` | `transfer_ownership` + `accept_ownership` |
| `quoteSellFeePips(alreadySold, amount)`, V4Quoter | `quote_sell(phl_amount, already_sold)` e `quote_buy(usdt_amount)`, devolvem `SwapQuote { amount_out, fee_pips, fee_amount }` via return data (simular a tx) |
| eventos `FeeCurveUpdated`, `LimitsUpdated`, `CapExpiryUpdated`, `SellRecorded` | mesmos nomes (`emit!`) |

## PDAs

- `Pool`: `["pool", phl_mint, usdt_mint]`. Guarda owner, pending_owner, mints e parâmetros.
- Vaults (token accounts, authority = Pool): `["vault", pool, mint]`.
- `SellRecord` por carteira: `["sell_record", pool, trader]`, criado na primeira venda (o vendedor paga o rent).

Vendido hoje pelo front: `record.day == floor(now / 86400) ? record.sold : 0`, depois `quote_sell(amount, esse_valor)`.

## Fórmula da fee (pips, 1e6 = 100%)

`ceiling = 2 * sellAtCap - floor` (fee marginal no cap; a média sobre o cap inteiro dá `sellAtCap`).

```
integral(v) = floor*v + (ceiling-floor)*v²/(2*cap)          se v <= cap
integral(v) = cap*(floor+ceiling)/2 + ceiling*(v-cap)        se v > cap
fee_pips    = (integral(vendido+amount) - integral(vendido)) / amount
```

Arredondamento igual ao Solidity (divisão inteira). A fee sai do input como no v4: `in_menos_fee = in * (1e6 - fee) / 1e6`, e `out = reserva_out * in_menos_fee / (reserva_in + in_menos_fee)`. A fee fica no vault (vai para o LP, como a LP fee do v4). Com os parâmetros on-chain (buy 1%, floor 25%, cap 35%, cap 10.000 PHL): vender 1.000 PHL do zero = 26%; 4.000 depois de 1.000 = 31%; 10.000 = 35%; acima do cap, com o cap expirado, a margem é 45%.

## EVM → Solana

- `MAX_DAILY_CAP` de `1e30` virou `1e18` unidades base (1e9 PHL a 9 decimais): o `u64` não comporta 1e30, e esse teto mantém o termo quadrático exato em `u128`.
- Pips em `u32` (no Solidity, `uint24`). Timestamps em `i64`.
- `setTrustedRouter`, `_trader` e `msgSender()` não existem aqui: o vendedor é o signer do `sell`. Um router que chame por CPI repassa a assinatura do usuário, então o cap continua por carteira.
- Os checks de `beforeInitialize` viraram seeds da Pool pelos dois mints, mais `PoolPairMustBePhlUsdt` se os mints forem iguais. Tick spacing e flag de fee dinâmica não se aplicam.
- `SellMustBeExactInput`: `sell` e `buy` só aceitam exact input, com `min_out`. Não há exact output.
- O ajuste de `_afterSwap` para execução parcial não existe: o produto constante sempre executa o input inteiro.
- Liquidez: só o owner adiciona e retira (`add_liquidity`/`remove_liquidity`, qualquer proporção). Não há LP token.
- Erros sem parâmetros (Anchor); os nomes são os do Solidity.

## Fora do escopo

- Jupiter e outros agregadores: a pool não tem adapter, então só aparece para quem chamar o programa direto.
- `renounceOwnership`.
- `initialize` não é restrito: qualquer um pode criar a Pool de um par de mints e virar owner dela. No devnet isso basta. Para mainnet, travar no upgrade authority, ou criar a pool no mesmo deploy.
- Token-2022 com transfer fee: os vaults aceitam Token-2022, mas a conta do swap supõe que o valor transferido chega inteiro.
