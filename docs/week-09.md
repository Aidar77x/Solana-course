# Неделя 9 — Vault: депозит и share-токены

**Цель:** пользователь вносит токены в vault и получает share-токены, то есть свою долю.
**Результат обучения:** РО2.

## Формула долей (как в ERC-4626)

```
total_assets = остаток asset_account + deployed_assets
shares       = amount * (share_supply + 1) / (total_assets + 1)      // округление вниз
```

- Первый депозит идёт 1:1.
- Если vault заработал, одна доля стоит больше одного токена, и новый депозитор получает меньше долей.
- `+1` («виртуальные» актив и доля) защищает от **inflation/donation-атаки**: первый депозитор не может «задонатить» токены на счёт vault и так обнулить доли следующего пользователя. Тест есть в `math.rs`.
- Округление всегда в пользу vault, поэтому сделать прибыль на цикле deposit → withdraw нельзя (тест `roundtrip_never_profits_user`).

## Инструкция `deposit(amount, min_shares_out)`

1. Проверки: vault не на паузе, `amount ≥ MIN_DEPOSIT (1000)`, лимит `deposit_cap`.
2. Расчёт `shares`, затем проверка `shares ≥ min_shares_out` (защита от изменения курса между подписью и исполнением).
3. CPI `transfer_checked`: пользователь → `asset_account` (подписывает пользователь).
4. CPI `mint_to`: share-токены → ATA пользователя (подписывает PDA `authority`). ATA создаётся через `init_if_needed`.
5. Обновление статистики `UserAccount`, событие `Deposited`.

Код: [`deposit.rs`](../programs/liquidity_vault/src/instructions/deposit.rs), [`math.rs`](../programs/liquidity_vault/src/math.rs).

## Запуск

```bash
cargo test -p liquidity_vault   # unit-тесты математики
anchor test                     # "неделя 9: депозит и share-токены"
npm run w09:deposit -- 1000     # devnet
```
