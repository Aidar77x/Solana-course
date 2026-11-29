# Неделя 13 — Позиция в CLMM-пуле Raydium

**Цель:** открыть из vault позицию в выбранном ценовом диапазоне, собрать комиссии, закрыть позицию и переставить её, когда цена выходит из диапазона.
**Результат обучения:** РО3.

## Инструкции

| Инструкция | CPI в Raydium | Что делает |
|---|---|---|
| `open_position(tick_lower, tick_upper, ta_lower_start, ta_upper_start, liquidity, amount_0_max, amount_1_max)` | `open_position_v2` | минтит NFT позиции на PDA authority и вносит ликвидность из токенов vault |
| `collect_fees()` | `decrease_liquidity_v2(0, 0, 0)` | забирает накопленные комиссии, ликвидность не трогает |
| `close_position(amount_0_min, amount_1_min, only_if_out_of_range)` | `decrease_liquidity_v2(L)` + `close_position` | выводит всю ликвидность и комиссии, сжигает NFT |

Состояние позиции хранится в `Vault`: `position_nft_mint`, `position_pool`, `position_tick_lower/upper`. Одновременно открыта только одна позиция (`PositionAlreadyOpen`).

### Проверки в программе

- Границы: `tick_lower < tick_upper`, обе кратны `tick_spacing` пула.
- Mint-ы и token vault-ы совпадают с `PoolState`.
- Для collect/close: `personal_position` принадлежит Raydium, его `nft_mint` и `pool_id` совпадают с сохранёнными в vault, а NFT лежит на authority.
- `liquidity` для закрытия читается **из аккаунта позиции on-chain**, а не берётся из аргумента клиента.
- `amount_0_min` и `amount_1_min` защищают от сэндвича при выводе. Скрипт ставит 98% от расчётных сумм.

## Ребалансировка

Позиция зарабатывает комиссии, только пока `tick_lower ≤ tick_current < tick_upper`. Алгоритм:

```
если цена вышла из диапазона:
    close_position(only_if_out_of_range = true)   // программа сама проверит tick_current
    новый диапазон = текущая цена ± width%
    open_position(новый диапазон)
```

Флаг `only_if_out_of_range` переносит проверку условия **в программу**: даже скомпрометированный бот не закроет позицию, пока цена в диапазоне (`PositionInRange`). Скрипт [`w13-rebalance.ts`](../scripts/w13-rebalance.ts) умеет работать как keeper (`watch` — проверка раз в 60 секунд).

## Запуск

```bash
npm run w13:open                 # позиция ±5% от текущей цены (90% свободных балансов vault)
npm run w13:open -- 0.95 1.08    # явный диапазон цен
npm run w12:swap -- 2000         # сдвинуть цену и заработать комиссии
npm run w13:collect              # собрать комиссии
npm run w13:rebalance            # переставить, если цена вне диапазона
npm run w13:rebalance -- 5 watch # keeper
npm run w13:close                # закрыть позицию
npm run status
```

PDA authority платит ренту за NFT, `personal_position` и tick arrays. `w08:init` пополняет его на 0.2 SOL; рента за NFT и позицию возвращается при закрытии.
