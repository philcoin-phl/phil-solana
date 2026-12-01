# phil-solana

Base dos programas Solana da Philcoin. É o equivalente ao `phil-contracts` (Foundry/Polygon), para o dia em que a migração acontecer.

## Ferramentas

| Ferramenta | Versão |
|---|---|
| Rust | toolchain fixada em `rust-toolchain.toml` |
| Solana CLI (Agave) | 3.1.10, a recomendada pelo Anchor 1.1.2 |
| Anchor | 1.1.2, instalado via `avm` |

**Instalação:**

```bash
sh -c "$(curl -sSfL https://release.anza.xyz/stable/install)"
```

```bash
cargo install --git https://github.com/solana-foundation/anchor --tag v1.1.2 avm
```

```bash
avm install 1.1.2 && avm use 1.1.2
```

Depois, coloque no `PATH`: `~/.local/share/solana/install/active_release/bin` e `~/.avm/bin`.

## Do Foundry para o Anchor

| Foundry / Polygon | Aqui |
|---|---|
| Amoy | devnet (`solana config set --url devnet`) |
| faucet Amoy | `solana airdrop 2` ou https://faucet.solana.com |
| `forge build` | `anchor build` |
| `forge test` | `anchor test` (roda `cargo test` com LiteSVM; não precisa de nó) |
| `anvil` | `solana-test-validator` |
| `forge script` | `anchor deploy` + scripts em `scripts/` |
| proxy UUPS | programa já nasce atualizável (upgrade authority) |
| Safe | Squads |
| ERC-20 | SPL Token (não precisa escrever contrato) |

## Token PHL de teste

O PHL na Solana tem **9 casas decimais**. Com 18, o supply de 5 bilhões não caberia num saldo SPL (`u64`).

```bash
./scripts/create-phl-mint.sh localnet
```

```bash
./scripts/create-phl-mint.sh devnet
```

- **localnet** precisa de `solana-test-validator` rodando.
- **devnet** precisa de SOL de teste na carteira `~/.config/solana/id.json`.
- O endereço do mint fica em `deployments/<rede>.json`.
- Na devnet o script não recria o token se ele já existir.

## Estrutura

- `programs/phil-solana`: programa de exemplo do Anchor (contador), usado só para validar build e teste. Os programas reais (assinatura, venda, founders) entram como novos diretórios em `programs/`.
- `scripts/`: operações de rede (mint, deploy).
- `deployments/`: endereços por rede.
- `docs/migracao/`: estudo e mapa de tudo que hoje toca a Polygon, com o destino de cada peça na Solana.
