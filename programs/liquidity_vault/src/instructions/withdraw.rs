//! Неделя 10 — вывод: share-токены сжигаются, vault возвращает токены пользователю
//! через CPI в Token program с подписью PDA (`invoke_signed` под капотом `new_with_signer`).
use crate::constants::*;
use crate::errors::VaultError;
use crate::events::Withdrawn;
use crate::math::shares_to_assets;
use crate::state::{UserAccount, Vault};
use anchor_lang::prelude::*;
use anchor_spl::token_interface::{
    burn, transfer_checked, Burn, Mint, TokenAccount, TokenInterface, TransferChecked,
};

#[derive(Accounts)]
pub struct Withdraw<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
        has_one = asset_mint,
        has_one = share_mint,
        has_one = asset_account,
        has_one = authority,
    )]
    pub vault: Box<Account<'info, Vault>>,

    /// CHECK: PDA vault, проверяется seeds.
    #[account(seeds = [AUTHORITY_SEED, vault.key().as_ref()], bump = vault.authority_bump)]
    pub authority: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [USER_SEED, vault.key().as_ref(), user.key().as_ref()],
        bump = user_account.bump,
    )]
    pub user_account: Box<Account<'info, UserAccount>>,

    pub asset_mint: Box<InterfaceAccount<'info, Mint>>,

    #[account(mut)]
    pub share_mint: Box<InterfaceAccount<'info, Mint>>,

    #[account(
        mut,
        token::mint = asset_mint,
        token::authority = user,
        token::token_program = token_program,
    )]
    pub user_asset_account: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        mut,
        token::mint = share_mint,
        token::authority = user,
        token::token_program = token_program,
    )]
    pub user_share_account: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(mut)]
    pub asset_account: Box<InterfaceAccount<'info, TokenAccount>>,

    pub token_program: Interface<'info, TokenInterface>,
}

pub fn handler(ctx: Context<Withdraw>, shares: u64, min_assets_out: u64) -> Result<()> {
    require!(shares > 0, VaultError::ZeroAmount);
    let vault = &ctx.accounts.vault;

    // 1. Сколько токенов положено: assets = shares * (total_assets + 1) / (supply + 1)
    let idle = ctx.accounts.asset_account.amount;
    let total_assets = vault.total_assets(idle).ok_or(VaultError::MathOverflow)?;
    let assets = shares_to_assets(shares, total_assets, ctx.accounts.share_mint.supply)?;
    require!(assets > 0, VaultError::ZeroAmount);
    require!(assets >= min_assets_out, VaultError::AssetsSlippage);
    require!(assets <= idle, VaultError::InsufficientIdleLiquidity);

    // 2. Сжигаем доли пользователя (подпись пользователя)
    burn(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Burn {
                mint: ctx.accounts.share_mint.to_account_info(),
                from: ctx.accounts.user_share_account.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        ),
        shares,
    )?;

    // 3. CPI: vault -> пользователь, подписывает PDA authority
    let vault_key = vault.key();
    let seeds: &[&[u8]] = &[AUTHORITY_SEED, vault_key.as_ref(), &[vault.authority_bump]];
    transfer_checked(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            TransferChecked {
                from: ctx.accounts.asset_account.to_account_info(),
                mint: ctx.accounts.asset_mint.to_account_info(),
                to: ctx.accounts.user_asset_account.to_account_info(),
                authority: ctx.accounts.authority.to_account_info(),
            },
            &[seeds],
        ),
        assets,
        ctx.accounts.asset_mint.decimals,
    )?;

    let ua = &mut ctx.accounts.user_account;
    ua.total_withdrawn = ua.total_withdrawn.checked_add(assets).ok_or(VaultError::MathOverflow)?;
    ua.shares_burned = ua.shares_burned.checked_add(shares).ok_or(VaultError::MathOverflow)?;
    ua.last_action_ts = Clock::get()?.unix_timestamp;

    emit!(Withdrawn { vault: vault_key, user: ctx.accounts.user.key(), assets, shares });
    Ok(())
}
