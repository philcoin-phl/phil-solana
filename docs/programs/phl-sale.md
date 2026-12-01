# phl_sale

Port of `PHLSale.sol` (OTC sale of PHL with a backend-signed quote) to Anchor.

- Program id (devnet): `DbwFoJW2yy9gPYxj57zBfCoEDz5dvUeJaDMEg4sobm2E`
- Folder: `programs/phl-sale`. Tests: `programs/phl-sale/tests/test_buy.rs` (LiteSVM).

## Function → instruction

| Solidity | Anchor | Caller |
|---|---|---|
| `constructor(usdt, phl, treasury, quoteSigner, minPriceE18, maxUsdtPerTx, owner)` | `initialize(params)` + accounts `usdt_mint`, `phl_mint` | the deployer (first caller) |
| `buy(usdtAmount, priceE18, deadline, nonce, signature)` | `buy(usdt_amount, price_e18, deadline, nonce)` preceded by an Ed25519 instruction | buyer |
| `setQuoteSigner` / `setTreasury` / `setMinPriceE18` / `setMaxUsdtPerTx` | `set_quote_signer` / `set_treasury` / `set_min_price_e18` / `set_max_usdt_per_tx` | owner |
| `transferOwnership` (Ownable) | `set_owner` | owner |
| `pause` / `unpause` | `set_paused(bool)` | owner |
| `withdrawPHL(to, amount)` | `withdraw_phl(amount)`, destination = any PHL token account | owner |
| `recoverToken(token, to, amount)` | `recover_token(amount)`, source = config token account with mint ≠ PHL | owner |
| `quotePhlOut` / `availableInventory` (view) | no instruction: `phl_out = usdt_amount * scale / price_e18`; inventory = `phl_vault` balance | client |

## Accounts and PDAs

| Account | Address | Contents |
|---|---|---|
| `config` | PDA `["config"]` | owner, quote_signer, treasury, usdt_mint, phl_mint, min_price_e18 (u128), max_usdt_per_tx (u64, 0 = no limit), scale (u128), paused, bump |
| `phl_vault` | ATA(`config`, `phl_mint`) | PHL inventory. Restocking = transferring PHL to this ATA |
| `used_quote` | PDA `["quote", nonce(32 bytes)]` | created in `buy` (paid by the buyer, ~0.0012 SOL). Existing = nonce used. Stores the `buyer` |
| `treasury_usdt` | USDT account with `owner == config.treasury` | receives the payment |

`scale = 10^(phl_decimals + 18 − usdt_decimals)`. With PHL 9 and USDT 6, `scale = 10^21` (on the EVM it was 10^30 with PHL 18).

## Signed message (Ed25519)

144 bytes, fields in fixed order, little-endian integers:

| offset | size | field |
|---|---|---|
| 0 | 16 | ASCII `PHLSale:quote:v1` (domain + version) |
| 16 | 32 | `phl_sale` program id (replaces `chainId` + `verifyingContract`) |
| 48 | 32 | `buyer` (buyer's pubkey, signer of `buy`) |
| 80 | 8 | `usdt_amount` u64 |
| 88 | 16 | `price_e18` u128 |
| 104 | 8 | `deadline` i64 (unix seconds, compared with `Clock::unix_timestamp`) |
| 112 | 32 | `nonce` (32 random bytes, same as the current backend) |

The backend signs these 144 raw bytes with the `quote_signer` Ed25519 key (no hashing first: Ed25519 does its own hashing; AWS KMS Ed25519 must use `MessageType=RAW`). There is no cluster prefix: devnet and mainnet use the same layout, so use different signer keys per cluster.

The buyer's transaction is `[ed25519_verify, buy]`. The instruction immediately before `buy` must belong to the `Ed25519SigVerify111111111111111111111111111` program with exactly 1 signature, all `*_instruction_index = 0xFFFF` (data in the instruction itself), pubkey = `config.quote_signer` and message = the 144 bytes recomputed on-chain from the arguments. Any mismatch → `InvalidSignature`; missing → `MissingEd25519Instruction`. In web3.js: `Ed25519Program.createInstructionWithPublicKey({ publicKey, message, signature })`.

## EVM → Solana changes

- EIP-712 + `ecrecover` → Ed25519 verified by the native program and read via introspection (`sysvar instructions`).
- `mapping usedNonce` → PDA per nonce. Replay fails when creating the PDA (the System Program rejects the already existing account; there is no dedicated `NonceAlreadyUsed` error). The PDA rent stays with the program (there is no close).
- `safeTransferFrom` with approve → `transfer_checked` signed by the buyer; no approve.
- `nonReentrant` → unnecessary (no CPI reentrancy into the program itself).
- `usdtAmount`/`phlOut` uint256 → u64 (SPL limit); `priceE18` → u128. Checked arithmetic; overflow → `MathOverflow`.
- `treasury` is the pubkey that owns the USDT account, not the account itself.
- A single `token_program` for USDT and PHL (both must use the same one: classic SPL Token or Token-2022).
- The buyer must already have the PHL ATA (the client creates it with `createAssociatedTokenAccountIdempotent` in the same transaction).

## Left out

- Admin events (`QuoteSignerChanged`, `TreasuryChanged`, etc.). Only `Purchased` is emitted; the new state is read from `config`.
- Views `quotePhlOut`/`availableInventory` (calculation and balance done on the client).
- Front-running protection for `initialize`: anyone can call it first. On devnet, call it right after the deploy; for mainnet, tie it to the upgrade authority.
- Two-step ownership transfer (the original is also one step).
- Backend change (`sale/quote`) to sign the layout above and match the order by nonce/id instead of address.
