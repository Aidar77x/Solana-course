//! # Liquidity Vault
//!
//! Сквозной проект курса (недели 8–13): DeFi-vault, который принимает токены пользователей,
//! выдаёт share-токены (доли) и размещает средства в CLMM-пуле Raydium.
//!
//! | Неделя | Инструкции |
//! |---|---|
//! | 8  | `initialize_vault`, `open_user_account` |
//! | 9  | `deposit` |
//! | 10 | `withdraw` (CPI в Token program с подписью PDA) |
//! | 11 | пул создаётся скриптом `scripts/11-create-clmm-pool.ts` |
//! | 12 | `raydium_swap` |
//! | 13 | `open_position`, `collect_fees`, `close_position` (+ ребалансировка) |
#![allow(unexpected_cfgs)]
#![allow(clippy::result_large_err)]

use anchor_lang::prelude::*;

pub mod constants;
pub mod errors;
pub mod events;
pub mod instructions;
pub mod math;
pub mod raydium;
pub mod state;

use instructions::*;

declare_id!("GCm2ANcYnenrsTP2SU51Hh33mENBXj8qKw1zh7KpGD7y");

#[program]
pub mod liquidity_vault {
    use super::*;

    // ---------------------------------------------------------------- неделя 8
    /// Создать vault: аккаунт настроек, share-mint и токен-аккаунт vault.
    pub fn initialize_vault(
        ctx: Context<InitializeVault>,
        deposit_cap: u64,
        clmm_program: Pubkey,
    ) -> Result<()> {
        initialize::handler(ctx, deposit_cap, clmm_program)
    }

    /// Создать PDA пользователя.
    pub fn open_user_account(ctx: Context<OpenUserAccount>) -> Result<()> {
        user_account::handler(ctx)
    }

    // ---------------------------------------------------------------- неделя 9
    /// Внести `amount` базовых токенов и получить share-токены (не меньше `min_shares_out`).
    pub fn deposit(ctx: Context<Deposit>, amount: u64, min_shares_out: u64) -> Result<()> {
        deposit::handler(ctx, amount, min_shares_out)
    }

    // ---------------------------------------------------------------- неделя 10
    /// Сжечь `shares` долей и получить базовые токены (не меньше `min_assets_out`).
    pub fn withdraw(ctx: Context<Withdraw>, shares: u64, min_assets_out: u64) -> Result<()> {
        withdraw::handler(ctx, shares, min_assets_out)
    }

    // ---------------------------------------------------------------- админ
    pub fn update_config(
        ctx: Context<AdminOnly>,
        deposit_cap: Option<u64>,
        paused: Option<bool>,
        new_admin: Option<Pubkey>,
    ) -> Result<()> {
        admin::update_config(ctx, deposit_cap, paused, new_admin)
    }

    pub fn report_deployed_assets(ctx: Context<AdminOnly>, value: u64) -> Result<()> {
        admin::report_deployed_assets(ctx, value)
    }

    /// Создать ATA vault-а для второго токена пары (нужен для свопа и позиции).
    pub fn create_vault_token_account(ctx: Context<CreateVaultTokenAccount>) -> Result<()> {
        admin::create_vault_token_account(ctx)
    }

    // ---------------------------------------------------------------- неделя 12
    /// Своп токенов vault через CLMM-пул Raydium с минимальной суммой получения.
    pub fn raydium_swap<'info>(
        ctx: Context<'_, '_, 'info, 'info, RaydiumSwap<'info>>,
        amount_in: u64,
        min_amount_out: u64,
        sqrt_price_limit_x64: u128,
    ) -> Result<()> {
        swap::handler(ctx, amount_in, min_amount_out, sqrt_price_limit_x64)
    }

    // ---------------------------------------------------------------- неделя 13
    /// Открыть позицию в ценовом диапазоне [tick_lower, tick_upper).
    #[allow(clippy::too_many_arguments)]
    pub fn open_position<'info>(
        ctx: Context<'_, '_, 'info, 'info, OpenPosition<'info>>,
        tick_lower: i32,
        tick_upper: i32,
        tick_array_lower_start: i32,
        tick_array_upper_start: i32,
        liquidity: u128,
        amount_0_max: u64,
        amount_1_max: u64,
    ) -> Result<()> {
        position::open_handler(
            ctx,
            tick_lower,
            tick_upper,
            tick_array_lower_start,
            tick_array_upper_start,
            liquidity,
            amount_0_max,
            amount_1_max,
        )
    }

    /// Собрать комиссии позиции.
    pub fn collect_fees<'info>(
        ctx: Context<'_, '_, 'info, 'info, ManagePosition<'info>>,
    ) -> Result<()> {
        position::collect_fees_handler(ctx)
    }

    /// Закрыть позицию. С `only_if_out_of_range = true` — шаг ребалансировки.
    pub fn close_position<'info>(
        ctx: Context<'_, '_, 'info, 'info, ManagePosition<'info>>,
        amount_0_min: u64,
        amount_1_min: u64,
        only_if_out_of_range: bool,
    ) -> Result<()> {
        position::close_position_handler(ctx, amount_0_min, amount_1_min, only_if_out_of_range)
    }
}
