//! Неделя 12 — своп токенов vault через CLMM-пул Raydium (CPI `swap_v2`)
//! с ограничением на минимальную сумму получения (slippage).
//!
//! remaining_accounts: [tickarray_bitmap_extension (опц.), tick_array_0, tick_array_1, ...]
use crate::constants::*;
use crate::errors::VaultError;
use crate::events::Swapped;
use crate::raydium::{self, ro, rw, signer};
use crate::state::Vault;
use anchor_lang::prelude::*;
use anchor_spl::token::Token;
use anchor_spl::token_2022::Token2022;
use anchor_spl::token_interface::{Mint, TokenAccount};

#[derive(Accounts)]
pub struct RaydiumSwap<'info> {
    pub admin: Signer<'info>,

    #[account(has_one = admin, has_one = authority)]
    pub vault: Box<Account<'info, Vault>>,

    /// CHECK: PDA vault, проверяется seeds; подписывает своп.
    #[account(mut, seeds = [AUTHORITY_SEED, vault.key().as_ref()], bump = vault.authority_bump)]
    pub authority: UncheckedAccount<'info>,

    /// CHECK: должна совпадать с программой, сохранённой в vault.
    #[account(executable, address = vault.clmm_program @ VaultError::InvalidClmmProgram)]
    pub clmm_program: UncheckedAccount<'info>,

    /// CHECK: проверяется против pool_state и самим Raydium.
    pub amm_config: UncheckedAccount<'info>,

    /// CHECK: владелец — Raydium CLMM, данные разбираются в обработчике.
    #[account(mut, owner = vault.clmm_program @ VaultError::InvalidPool)]
    pub pool_state: UncheckedAccount<'info>,

    #[account(mut, token::authority = authority)]
    pub input_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(mut, token::authority = authority)]
    pub output_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    /// CHECK: сверяется с pool_state.
    #[account(mut)]
    pub input_vault: UncheckedAccount<'info>,

    /// CHECK: сверяется с pool_state.
    #[account(mut)]
    pub output_vault: UncheckedAccount<'info>,

    /// CHECK: сверяется с pool_state.
    #[account(mut)]
    pub observation_state: UncheckedAccount<'info>,

    pub token_program: Program<'info, Token>,
    pub token_program_2022: Program<'info, Token2022>,

    /// CHECK: SPL Memo.
    #[account(address = MEMO_PROGRAM_ID)]
    pub memo_program: UncheckedAccount<'info>,

    #[account(address = input_token_account.mint @ VaultError::InvalidMint)]
    pub input_vault_mint: Box<InterfaceAccount<'info, Mint>>,

    #[account(address = output_token_account.mint @ VaultError::InvalidMint)]
    pub output_vault_mint: Box<InterfaceAccount<'info, Mint>>,
}

pub fn handler<'info>(
    mut ctx: Context<'_, '_, 'info, 'info, RaydiumSwap<'info>>,
    amount_in: u64,
    min_amount_out: u64,
    sqrt_price_limit_x64: u128,
) -> Result<()> {
    require!(amount_in > 0, VaultError::ZeroAmount);
    let a = &ctx.accounts;

    // Проверяем, что переданные аккаунты действительно принадлежат пулу
    let pool = raydium::read_pool(&a.pool_state, &a.vault.clmm_program)?;
    require_keys_eq!(a.amm_config.key(), pool.amm_config, VaultError::InvalidPool);
    require_keys_eq!(a.observation_state.key(), pool.observation_key, VaultError::InvalidPool);
    let (in_mint, out_mint) = (a.input_vault_mint.key(), a.output_vault_mint.key());
    let zero_for_one = in_mint == pool.token_mint_0 && out_mint == pool.token_mint_1;
    let one_for_zero = in_mint == pool.token_mint_1 && out_mint == pool.token_mint_0;
    require!(zero_for_one || one_for_zero, VaultError::InvalidMint);
    let (exp_in_vault, exp_out_vault) = if zero_for_one {
        (pool.token_vault_0, pool.token_vault_1)
    } else {
        (pool.token_vault_1, pool.token_vault_0)
    };
    require_keys_eq!(a.input_vault.key(), exp_in_vault, VaultError::InvalidPool);
    require_keys_eq!(a.output_vault.key(), exp_out_vault, VaultError::InvalidPool);

    let out_before = a.output_token_account.amount;
    let in_before = a.input_token_account.amount;

    let vault_key = a.vault.key();
    let seeds: &[&[u8]] = &[AUTHORITY_SEED, vault_key.as_ref(), &[a.vault.authority_bump]];

    // CPI swap_v2: is_base_input = true → amount = точный вход, threshold = минимальный выход
    raydium::invoke_clmm(
        &a.clmm_program.to_account_info(),
        vec![
            signer(&a.authority.to_account_info(), false), // payer
            ro(&a.amm_config.to_account_info()),
            rw(&a.pool_state.to_account_info()),
            rw(&a.input_token_account.to_account_info()),
            rw(&a.output_token_account.to_account_info()),
            rw(&a.input_vault.to_account_info()),
            rw(&a.output_vault.to_account_info()),
            rw(&a.observation_state.to_account_info()),
            ro(&a.token_program.to_account_info()),
            ro(&a.token_program_2022.to_account_info()),
            ro(&a.memo_program.to_account_info()),
            ro(&a.input_vault_mint.to_account_info()),
            ro(&a.output_vault_mint.to_account_info()),
        ],
        ctx.remaining_accounts,
        raydium::swap_v2_data(amount_in, min_amount_out, sqrt_price_limit_x64, true),
        &[seeds],
    )?;

    // Двойная проверка slippage на нашей стороне
    let a = &mut ctx.accounts;
    a.output_token_account.reload()?;
    a.input_token_account.reload()?;
    let amount_out = a
        .output_token_account
        .amount
        .checked_sub(out_before)
        .ok_or(VaultError::MathOverflow)?;
    let spent = in_before
        .checked_sub(a.input_token_account.amount)
        .ok_or(VaultError::MathOverflow)?;
    require!(amount_out >= min_amount_out, VaultError::SwapSlippage);

    emit!(Swapped {
        vault: vault_key,
        pool: a.pool_state.key(),
        input_mint: in_mint,
        output_mint: out_mint,
        amount_in: spent,
        amount_out,
    });
    Ok(())
}
