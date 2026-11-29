# Неделя 10 — CPI и вывод из vault

**Цель:** реализовать вывод: share-токены сжигаются, vault возвращает токены пользователю через Token program с подписью PDA.
**Результат обучения:** РО3.

## Инструкция `withdraw(shares, min_assets_out)`

```
assets = shares * (total_assets + 1) / (share_supply + 1)   // округление вниз
```

1. Проверки: `assets ≥ min_assets_out` (slippage) и `assets ≤ свободный остаток` (`InsufficientIdleLiquidity`), потому что часть средств может быть в стратегии.
2. CPI `burn`: сжигаем доли пользователя (подписывает пользователь).
3. CPI `transfer_checked`: `asset_account` → пользователь. **Подписывает PDA:**

```rust
let seeds: &[&[u8]] = &[AUTHORITY_SEED, vault_key.as_ref(), &[vault.authority_bump]];
transfer_checked(
    CpiContext::new_with_signer(token_program, TransferChecked { from, mint, to, authority }, &[seeds]),
    assets,
    decimals,
)?;
```

`new_with_signer` под капотом вызывает `invoke_signed`. Рантайм Solana пересчитывает адрес из `seeds + program_id` и, если он совпадает с `authority`, считает этот аккаунт подписантом. Приватного ключа у PDA нет, поэтому подписать за него может только наша программа.

## CPI в этом проекте

| Куда | Инструкция | Кто подписывает |
|---|---|---|
| Token | `transfer_checked` (депозит) | пользователь |
| Token | `mint_to` (доли) | PDA authority |
| Token | `burn` (доли) | пользователь |
| Token | `transfer_checked` (вывод) | PDA authority |
| Raydium CLMM | `swap_v2`, `open_position_v2`, `decrease_liquidity_v2`, `close_position` | PDA authority (+ keypair NFT при открытии) |

Код: [`withdraw.rs`](../programs/liquidity_vault/src/instructions/withdraw.rs).

## Запуск

```bash
anchor test                        # "неделя 10: вывод через CPI с подписью PDA"
npm run w10:withdraw               # devnet: половина долей
npm run w10:withdraw -- all
```
