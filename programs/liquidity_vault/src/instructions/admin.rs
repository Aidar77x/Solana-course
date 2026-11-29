//! Админ-инструкции: настройки, оценка размещённых активов, токен-аккаунты для второго токена пары.
use crate::constants::AUTHORITY_SEED;
use crate::state::Vault;
use anchor_lang::prelude::*;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

#[derive(Accounts)]
pub struct AdminOnly<'info> {
    pub admin: Signer<'info>,
    #[account(mut, has_one = admin)]
    pub vault: Box<Account<'info, Vault>>,
}

pub fn update_config(
    ctx: Context<AdminOnly>,
    deposit_cap: Option<u64>,
    paused: Option<bool>,
    new_admin: Option<Pubkey>,
) -> Result<()> {
    let v = &mut ctx.accounts.vault;
    if let Some(cap) = deposit_cap {
        v.deposit_cap = cap;
    }
    if let Some(p) = paused {
        v.paused = p;
    }
    if let Some(a) = new_admin {
        v.admin = a;
    }
    Ok(())
}

/// Менеджер сообщает стоимость активов, находящихся вне `asset_account`
/// (второй токен пары, ликвидность в CLMM), в единицах базового токена.
pub fn report_deployed_assets(ctx: Context<AdminOnly>, value: u64) -> Result<()> {
    ctx.accounts.vault.deployed_assets = value;
    Ok(())
}

#[derive(Accounts)]
pub struct CreateVaultTokenAccount<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,

    #[account(has_one = admin, has_one = authority)]
    pub vault: Box<Account<'info, Vault>>,

    /// CHECK: PDA vault, проверяется seeds.
    #[account(seeds = [AUTHORITY_SEED, vault.key().as_ref()], bump = vault.authority_bump)]
    pub authority: UncheckedAccount<'info>,

    #[account(mint::token_program = token_program)]
    pub mint: Box<InterfaceAccount<'info, Mint>>,

    #[account(
        init_if_needed,
        payer = admin,
        associated_token::mint = mint,
        associated_token::authority = authority,
        associated_token::token_program = token_program,
    )]
    pub token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn create_vault_token_account(_ctx: Context<CreateVaultTokenAccount>) -> Result<()> {
    Ok(())
}
