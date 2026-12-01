# phl_pool

Port of `PHLSizedFeeHook` (`phil-contracts/src/pool/PHLSizedFeeHook.sol`) to Solana. On Polygon the hook runs inside a Uniswap v4 pool. Raydium and Orca have no hooks, so this program is the pool itself: constant product PHL/USDT, with the hook rules applied on swap.

Program id: `9GCoKGXADt8Cjp7EAuxBSN8UCD2oD179smZHFVeQhev1` (keypair at `target/deploy/phl_pool-keypair.json`). Not deployed.

## Hook rule → where it lives

| Rule (Solidity) | Solana |
|---|---|
| `buyFeePips` on buy (`_beforeSwap`, `!zeroForOne`) | `buy` → `pricing::quote_buy` |
| sized sell fee (`quoteSellFeePips`, `_feeIntegral`) | `pricing::quote_sell_fee_pips` / `fee_integral` |
| `SellBelowMinimum` | `pricing::quote_sell` |
| `SellAboveDailyCap` only with `capActive()` | `pricing::quote_sell` + `Pool::cap_active` |
| `_soldToday` with day `block.timestamp / 1 days` | PDA `SellRecord { day, sold }`, `day_of(unix_timestamp)` = `unix_timestamp / 86400` (UTC day) |
| `setFeeCurve`, `setLimits`, `setCapExpiry` + validations | `set_fee_curve`, `set_limits`, `set_cap_expiry` → `Pool::set_*` (`state.rs`) |
| `Ownable2Step` | `transfer_ownership` + `accept_ownership` |
| `quoteSellFeePips(alreadySold, amount)`, V4Quoter | `quote_sell(phl_amount, already_sold)` and `quote_buy(usdt_amount)`, return `SwapQuote { amount_out, fee_pips, fee_amount }` via return data (simulate the tx) |
| events `FeeCurveUpdated`, `LimitsUpdated`, `CapExpiryUpdated`, `SellRecorded` | same names (`emit!`) |

## PDAs

- `Pool`: `["pool", phl_mint, usdt_mint]`. Stores owner, pending_owner, mints and parameters.
- Vaults (token accounts, authority = Pool): `["vault", pool, mint]`.
- `SellRecord` per wallet: `["sell_record", pool, trader]`, created on the first sell (the seller pays the rent).

Sold today, from the frontend: `record.day == floor(now / 86400) ? record.sold : 0`, then `quote_sell(amount, that_value)`.

## Fee formula (pips, 1e6 = 100%)

`ceiling = 2 * sellAtCap - floor` (marginal fee at the cap; the average over the whole cap gives `sellAtCap`).

```
integral(v) = floor*v + (ceiling-floor)*v²/(2*cap)          if v <= cap
integral(v) = cap*(floor+ceiling)/2 + ceiling*(v-cap)        if v > cap
fee_pips    = (integral(sold+amount) - integral(sold)) / amount
```

Rounding is the same as in Solidity (integer division). The fee is taken from the input as in v4: `in_minus_fee = in * (1e6 - fee) / 1e6`, and `out = reserve_out * in_minus_fee / (reserve_in + in_minus_fee)`. The fee stays in the vault (it goes to the LP, like the v4 LP fee). With the on-chain parameters (buy 1%, floor 25%, cap 35%, cap 10,000 PHL): selling 1,000 PHL from zero = 26%; 4,000 after 1,000 = 31%; 10,000 = 35%; above the cap, with the cap expired, the marginal fee is 45%.

## EVM → Solana

- `MAX_DAILY_CAP` went from `1e30` to `1e18` base units (1e9 PHL at 9 decimals): `u64` cannot hold 1e30, and this ceiling keeps the quadratic term exact in `u128`.
- Pips in `u32` (in Solidity, `uint24`). Timestamps in `i64`.
- `setTrustedRouter`, `_trader` and `msgSender()` do not exist here: the seller is the signer of `sell`. A router calling via CPI passes the user's signature through, so the cap is still per wallet.
- The `beforeInitialize` checks became Pool seeds from the two mints, plus `PoolPairMustBePhlUsdt` if the mints are equal. Tick spacing and the dynamic fee flag do not apply.
- `SellMustBeExactInput`: `sell` and `buy` only accept exact input, with `min_out`. There is no exact output.
- The `_afterSwap` adjustment for partial execution does not exist: the constant product always executes the whole input.
- Liquidity: only the owner adds and removes it (`add_liquidity`/`remove_liquidity`, any ratio). There is no LP token.
- Errors without parameters (Anchor); the names are the Solidity ones.

## Out of scope

- Jupiter and other aggregators: the pool has no adapter, so it only shows up for whoever calls the program directly.
- `renounceOwnership`.
- `initialize` is not restricted: anyone can create the Pool for a mint pair and become its owner. On devnet that is enough. For mainnet, lock it to the upgrade authority, or create the pool in the same deploy.
- Token-2022 with transfer fee: the vaults accept Token-2022, but the swap math assumes the transferred amount arrives in full.
