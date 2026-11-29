# Неделя 12 — Swap через Raydium

**Цель:** обменять токены из vault через CLMM-пул Raydium с ограничением на минимальную сумму получения (slippage).
**Результат обучения:** РО3.

## Инструкция `raydium_swap(amount_in, min_amount_out, sqrt_price_limit_x64)`

Только админ. Токены списываются с ATA authority для входного mint-а и приходят на ATA authority для выходного.

1. **Валидация пула:** владелец `pool_state` — сохранённая в vault программа CLMM. `amm_config`, `observation_state`, `input_vault` и `output_vault` сверяются с данными пула (разбор байтов `PoolState` в [`raydium.rs`](../programs/liquidity_vault/src/raydium.rs)). Направление (0→1 или 1→0) определяется по mint-ам.
2. **CPI `swap_v2`** с `is_base_input = true`: `amount` — точный вход, `other_amount_threshold = min_amount_out`. Raydium сам откатит своп, если выход меньше.
3. **Двойная проверка на нашей стороне:** после CPI делаем `reload()` токен-аккаунта и требуем `Δbalance ≥ min_amount_out` (`SwapSlippage`). Так защита не зависит от поведения чужой программы.
4. Событие `Swapped` с фактическими `amount_in` и `amount_out`.

`remaining_accounts`: `[tickarray_bitmap_extension, tick_array_0, tick_array_1, …]` — tick arrays, через которые пройдёт цена. Их и `min_amount_out` считает клиент через `PoolUtils.computeAmountOutFormat` из Raydium SDK.

### Как собирается CPI без крейта Raydium

Чтобы не зависеть от версии Anchor внутри `raydium-clmm`, инструкции собираются вручную:

```
data = sha256("global:swap_v2")[..8] ++ amount:u64 ++ threshold:u64 ++ sqrt_price_limit:u128 ++ is_base_input:bool
```

Аккаунты перечисляются в том же порядке, что и в `SwapSingleV2` у Raydium. Дискриминаторы закреплены unit-тестом `discriminators_match_anchor`.

### Slippage на практике

```
min_amount_out = expected_out × (1 − slippage)
```

Если между котировкой и исполнением кто-то сдвинул цену (MEV, сэндвич), транзакция откатится, и vault не потеряет больше допустимого.

## Учёт стоимости

После свопа часть активов vault лежит в TOKEN_B. Цена доли считается как `idle TOKEN_A + deployed_assets`, поэтому админ обновляет оценку:

```bash
npx ts-node scripts/report-deployed.ts <стоимость в raw TOKEN_A>
```

## Запуск

```bash
npm run w09:deposit -- 5000     # чтобы в vault были токены
npm run w12:swap -- 100         # 100 TOKEN_A → TOKEN_B, slippage 1%
npm run w12:swap -- 50 B 0.5    # 50 TOKEN_B → TOKEN_A, slippage 0.5%
```
