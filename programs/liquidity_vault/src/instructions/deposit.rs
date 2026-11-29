//! Неделя 9 — депозит: пользователь вносит токены и получает share-токены (свою долю).
use crate::constants::*;
use crate::errors::VaultError;
use crate::events::Deposited;
use crate::math::assets_to_shares;
use crate::state::{UserAccount, Vault};
use anchor_lang::prelude::*;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token_interface::{
    mint_to, transfer_checked, Mint, MintTo, TokenAccount, TokenInterface, TransferChecked,
};

#[derive(Accounts)]
pub struct Deposit<'info> {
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
        init_if_needed,
        payer = user,
        associated_token::mint = share_mint,
        associated_token::authority = user,
        associated_token::token_program = token_program,
    )]
    pub user_share_account: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(mut)]
    pub asset_account: Box<InterfaceAccount<'info, TokenAccount>>,

    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handler(ctx: Context<Deposit>, amount: u64, min_shares_out: u64) -> Result<()> {
    let vault = &ctx.accounts.vault;
    require!(!vault.paused, VaultError::VaultPaused);
    require!(amount > 0, VaultError::ZeroAmount);
    require!(amount >= MIN_DEPOSIT, VaultError::DepositTooSmall);

    // 1. Сколько долей положено: shares = amount * (supply + 1) / (total_assets + 1)
    let total_assets = vault
        .total_assets(ctx.accounts.asset_account.amount)
        .ok_or(VaultError::MathOverflow)?;
    if vault.deposit_cap > 0 {
        let after = total_assets.checked_add(amount).ok_or(VaultError::MathOverflow)?;
        require!(after <= vault.deposit_cap, VaultError::DepositCapExceeded);
    }
    let shares = assets_to_shares(amount, total_assets, ctx.accounts.share_mint.supply)?;
    require!(shares > 0, VaultError::ZeroAmount);
    require!(shares >= min_shares_out, VaultError::SharesSlippage);

    // 2. Токены пользователя -> vault (подпись пользователя)
    transfer_checked(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            TransferChecked {
                from: ctx.accounts.user_asset_account.to_account_info(),
                mint: ctx.accounts.asset_mint.to_account_info(),
                to: ctx.accounts.asset_account.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        ),
        amount,
        ctx.accounts.asset_mint.decimals,
    )?;

    // 3. Минт share-токенов пользователю (подпись PDA authority)
    let vault_key = vault.key();
    let seeds: &[&[u8]] = &[AUTHORITY_SEED, vault_key.as_ref(), &[vault.authority_bump]];
    mint_to(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            MintTo {
                mint: ctx.accounts.share_mint.to_account_info(),
                to: ctx.accounts.user_share_account.to_account_info(),
                authority: ctx.accounts.authority.to_account_info(),
            },
            &[seeds],
        ),
        shares,
    )?;

    // 4. Статистика пользователя
    let ua = &mut ctx.accounts.user_account;
    ua.total_deposited = ua.total_deposited.checked_add(amount).ok_or(VaultError::MathOverflow)?;
    ua.shares_minted = ua.shares_minted.checked_add(shares).ok_or(VaultError::MathOverflow)?;
    ua.last_action_ts = Clock::get()?.unix_timestamp;

    emit!(Deposited { vault: vault_key, user: ctx.accounts.user.key(), assets: amount, shares });
    Ok(())
}
