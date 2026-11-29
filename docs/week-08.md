# Неделя 8 — РК1 и BUILD SPRINT: каркас Liquidity Vault

**Цель:** начать сквозной проект — DeFi-vault, который принимает токены пользователей и размещает их в пуле ликвидности. На этой неделе собираем каркас: аккаунт настроек, PDA пользователя и share-токен.
**Результат обучения:** РО2. Вопросы РК1 — в [rk1.md](rk1.md).

## Что сделано

| Аккаунт | Seeds | Назначение |
|---|---|---|
| `Vault` | `["vault", asset_mint]` | аккаунт настроек: админ, mint-ы, лимит, пауза, текущая CLMM-позиция |
| `authority` | `["authority", vault]` | PDA **без данных**: владеет токенами vault, mint authority share-токена, payer для Raydium |
| `share_mint` | `["shares", vault]` | mint долей (decimals = decimals базового токена) |
| `asset_account` | ATA(authority, asset_mint) | хранилище базового токена |
| `UserAccount` | `["user", vault, owner]` | PDA пользователя: сколько внёс/вывел, сколько долей получил/сжёг |

Инструкции: `initialize_vault(deposit_cap, clmm_program)`, `open_user_account()`, плюс админские `update_config`, `create_vault_token_account`.

Код: [`initialize.rs`](../programs/liquidity_vault/src/instructions/initialize.rs), [`user_account.rs`](../programs/liquidity_vault/src/instructions/user_account.rs), [`state.rs`](../programs/liquidity_vault/src/state.rs).

## Почему authority — отдельный PDA без данных

Raydium в `open_position_v2` списывает SOL с `payer` через System Program. Списывать ламports через System Program можно только с аккаунта, которым владеет System Program. Аккаунт `Vault` принадлежит нашей программе, поэтому подписантом сделан отдельный PDA без данных: он одновременно владеет токенами и может платить ренту.

## Проверки

- `clmm_program` принимается только devnet- или mainnet-адрес Raydium CLMM.
- `asset_mint` должен принадлежать переданному `token_program` (поддерживаются Token и Token-2022).
- Bump-ы сохраняются в `Vault`, чтобы не пересчитывать их в каждой инструкции.

## Запуск

```bash
anchor test                 # тесты "неделя 8: каркас"
npm run w11:tokens          # devnet: тестовые токены (нужны раньше vault)
npm run w08:init            # devnet: vault + PDA пользователя + ATA для TOKEN_B
```
