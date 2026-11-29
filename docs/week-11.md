# Неделя 11 — AMM и концентрированная ликвидность (Raydium CLMM)

**Цель:** разобраться, как работают пулы ликвидности и ценовые диапазоны; создать свои тестовые токены и CLMM-пул Raydium в devnet.
**Результат обучения:** РО3.

## Теория кратко

**AMM с постоянным произведением (x·y = k).** Ликвидность распределена по всей кривой цен от 0 до ∞. Большая часть капитала почти никогда не работает.

**CLMM (концентрированная ликвидность, Uniswap v3 / Raydium CLMM).** Провайдер выбирает диапазон цен `[p_a, p_b)`. Внутри диапазона позиция ведёт себя как x·y = k с «виртуальными» резервами, поэтому тот же капитал даёт намного больше ликвидности. Когда цена выходит из диапазона, позиция целиком состоит из одного токена и перестаёт зарабатывать комиссии.

| Понятие | Что это |
|---|---|
| **tick** | `price = 1.0001^tick`; один тик ≈ 0.01% цены |
| **tick_spacing** | шаг допустимых границ позиции (зависит от fee tier: 1, 10, 60, 120…) |
| **sqrt_price_x64** | √price в формате Q64.64; в нём хранится цена пула |
| **tick array** | аккаунт на 60 тиков; `start = floor(tick / (spacing·60)) · spacing·60` |
| **AmmConfig** | fee tier: торговая комиссия, протокольная доля, tick_spacing |
| **liquidity L** | `L = Δy / Δ√P = Δx / Δ(1/√P)` |
| **позиция** | NFT; данные лежат в `PersonalPositionState` (PDA `["position", nft_mint]`) |

Суммы токенов для ликвидности L в диапазоне `[a, b)` при текущей √P = s:

```
s ≤ √a      : x = L·(√b − √a)/(√a·√b), y = 0        (только token0)
√a < s < √b : x = L·(√b − s)/(s·√b),   y = L·(s − √a)
s ≥ √b      : x = 0,                   y = L·(√b − √a)  (только token1)
```

Реализация есть в [`scripts/common.ts`](../scripts/common.ts) (`liquidityFromAmounts`, `amountsForLiquidity`).

## Практика

```bash
npm run w11:tokens          # TOKEN_A и TOKEN_B по 1 000 000 штук (6 decimals)
npm run w11:pool            # CLMM-пул с ценой 1 + стартовая ликвидность ±50% с кошелька
npm run w11:pool -- 2.5     # другая начальная цена
```

Скрипт [`w11-create-clmm-pool.ts`](../scripts/w11-create-clmm-pool.ts):
1. находит `AmmConfig` на devnet (PDA `["amm_config", index]`) с `tick_spacing = 60`;
2. создаёт пул через Raydium SDK v2 (`raydium.clmm.createPool`); SDK сам упорядочивает mint0 < mint1;
3. открывает позицию кошелька в широком диапазоне, чтобы в пуле была ликвидность для свопов (неделя 12).

Адреса сохраняются в `scripts/.devnet-state.json`.

Raydium CLMM: devnet `devi51mZmdwUJGU9hjN27vEz64Gps7uUefqxg27EAtH`, mainnet `CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VXaW7grrKgrWqK`.
