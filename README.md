# Solana Liquidity Vault

Сквозной проект курса по разработке на Solana (недели 8–13): **DeFi-vault**, который принимает токены пользователей, выдаёт им **share-токены** (долю в vault) и размещает средства в **CLMM-пуле Raydium**: свопы, позиции в ценовом диапазоне, сбор комиссий, ребалансировка.

Стек: **Rust + Anchor 0.31.1**, TypeScript (`@coral-xyz/anchor`, `@solana/spl-token`, Raydium SDK v2), devnet.

---

## План по неделям

| # | Тема | Что реализовано | РО | Документ |
|---|---|---|---|---|
| 8 | РК1; BUILD SPRINT: каркас Liquidity Vault | аккаунт настроек `Vault`, PDA пользователя, share-mint, PDA-подписант | РО2 | [week-08](docs/week-08.md), [РК1](docs/rk1.md) |
| 9 | Vault: депозит и share-токены | `deposit`: токены → vault, минт долей по формуле ERC-4626 | РО2 | [week-09](docs/week-09.md) |
| 10 | CPI и вывод из vault | `withdraw`: сжигание долей + `transfer_checked` с подписью PDA | РО3 | [week-10](docs/week-10.md) |
| 11 | AMM и концентрированная ликвидность (Raydium CLMM) | тестовые токены + CLMM-пул Raydium на devnet | РО3 | [week-11](docs/week-11.md) |
| 12 | Swap через Raydium | `raydium_swap`: CPI `swap_v2` с `min_amount_out` | РО3 | [week-12](docs/week-12.md) |
| 13 | Позиция в CLMM-пуле Raydium | `open_position`, `collect_fees`, `close_position`, ребалансировка | РО3 | [week-13](docs/week-13.md) |

## Архитектура

```mermaid
flowchart LR
    U[Пользователь] -- deposit / withdraw --> P[liquidity_vault]
    A[Админ / keeper] -- swap / open / collect / close --> P
    P -- transfer_checked / mint_to / burn --> T[SPL Token]
    P -- "invoke_signed (PDA authority)" --> R[Raydium CLMM]
    R --> POOL[(CLMM-пул TOKEN_A/TOKEN_B)]

    subgraph PDA
      V["Vault<br/>['vault', asset_mint]"]
      AU["authority<br/>['authority', vault]"]
      S["share_mint<br/>['shares', vault]"]
      UA["UserAccount<br/>['user', vault, owner]"]
    end
    P --- V & AU & S & UA
```

- **`authority`** — PDA без данных. Владеет всеми токенами vault, является mint authority share-токена и payer-ом для Raydium (подробнее в [week-08](docs/week-08.md)).
- **Цена доли:** `total_assets = idle TOKEN_A + deployed_assets`; `shares = amount·(supply+1)/(total_assets+1)`. Виртуальные `+1` защищают от inflation-атаки, округление всегда в пользу vault.
- **CPI в Raydium** собирается вручную (дискриминатор + Borsh), без зависимости от крейта `raydium-clmm`, а аккаунты пула проверяются разбором `PoolState` / `PersonalPositionState` ([raydium.rs](programs/liquidity_vault/src/raydium.rs)).

### Инструкции программы

| Инструкция | Кто | Неделя |
|---|---|---|
| `initialize_vault(deposit_cap, clmm_program)` | админ | 8 |
| `open_user_account()` | пользователь | 8 |
| `deposit(amount, min_shares_out)` | пользователь | 9 |
| `withdraw(shares, min_assets_out)` | пользователь | 10 |
| `update_config(cap?, paused?, new_admin?)`, `report_deployed_assets(value)`, `create_vault_token_account()` | админ | — |
| `raydium_swap(amount_in, min_amount_out, sqrt_price_limit_x64)` | админ | 12 |
| `open_position(tick_lower, tick_upper, …, liquidity, amount_0_max, amount_1_max)` | админ | 13 |
| `collect_fees()` | админ | 13 |
| `close_position(amount_0_min, amount_1_min, only_if_out_of_range)` | админ | 13 |

## Структура

```
programs/liquidity_vault/src/
  lib.rs              точка входа, список инструкций
  state.rs            Vault, UserAccount
  math.rs             формулы долей + unit-тесты
  raydium.rs          CPI-клиент Raydium CLMM, разбор аккаунтов + unit-тесты
  constants.rs errors.rs events.rs
  instructions/       initialize, user_account, deposit, withdraw, admin, swap, position
tests/liquidity_vault.ts   интеграционные тесты недель 8–10 (localnet)
scripts/                   devnet-скрипты по неделям (w08…w13), status, report-deployed
docs/                      описание каждой недели + вопросы РК1
```

## Быстрый старт

Нужны: Rust, [Solana CLI](https://solana.com/docs/intro/installation) (Agave 2.x), Anchor 0.31.1 (`avm install 0.31.1`), Node 18+. На Windows используйте WSL.

```bash
npm install
anchor keys sync          # прописать свой program id в lib.rs и Anchor.toml
anchor build
cargo test                # unit-тесты математики и CPI-кодирования
anchor test               # localnet: недели 8–10
```

### Devnet: полный сценарий

```bash
solana config set --url devnet
solana airdrop 5
anchor deploy --provider.cluster devnet

npm run w11:tokens        # 11: TOKEN_A и TOKEN_B
npm run w08:init          #  8: vault, PDA пользователя, ATA для TOKEN_B, SOL для authority
npm run w09:deposit -- 10000
npm run w10:withdraw -- 1000
npm run w11:pool          # 11: CLMM-пул + стартовая ликвидность
npm run w12:swap -- 3000  # 12: половину TOKEN_A → TOKEN_B (нужны оба токена для позиции)
npm run w13:open          # 13: позиция ±5%
npm run w12:swap -- 500   #     сгенерировать комиссии
npm run w13:collect
npm run w13:rebalance
npm run w13:close
npm run status
```

Адреса сохраняются в `scripts/.devnet-state.json` (в git не попадает). RPC меняется через `RPC_URL`, кошелёк — через `ANCHOR_WALLET`.

## Безопасность

- Все аккаунты проверены через Anchor-ограничения (`has_one`, `seeds`, `address`, `owner`, `token::authority`). `UncheckedAccount` сверяются с данными пула вручную.
- Checked-арифметика и `overflow-checks = true` в release.
- Slippage везде: `min_shares_out`, `min_assets_out`, `min_amount_out` (+ проверка дельты баланса после свопа), `amount_*_min` при выводе ликвидности.
- Raydium-программа фиксируется при инициализации; вызвать произвольную программу (arbitrary CPI) нельзя.
- Ребалансировка проверяет выход цены из диапазона **on-chain** (`only_if_out_of_range`).
- Ограничения учебного проекта: стоимость размещённых активов (`deployed_assets`) сообщает админ, а не оракул; стратегией управляет один админ-ключ.

## Статус проверки

- ✅ `cargo test` — 11 unit-тестов (формулы долей, дискриминаторы Raydium, раскладка данных CPI, разбор `PoolState`).
- ✅ `cargo clippy`, `cargo check --features idl-build`, `tsc` для скриптов — без ошибок.
- ⏳ `anchor test` и devnet-сценарий нужно запустить в среде с Solana CLI и Anchor.
