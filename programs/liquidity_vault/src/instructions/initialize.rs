//! Неделя 8 — каркас vault: аккаунт настроек, PDA-подписант, share-mint, токен-аккаунт vault.
use crate::constants::*;
use crate::errors::VaultError;
use crate::events::VaultInitialized;
use crate::state::Vault;
use anchor_lang::prelude::*;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

#[derive(Accounts)]
pub struct InitializeVault<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,

    #[account(mint::token_program = token_program)]
    pub asset_mint: Box<InterfaceAccount<'info, Mint>>,

    #[account(
        init,
        payer = admin,
        space = 8 + Vault::INIT_SPACE,
        seeds = [VAULT_SEED, asset_mint.key().as_ref()],
        bump
    )]
    pub vault: Box<Account<'info, Vault>>,

    /// CHECK: PDA без данных. Подписывает переводы, минт долей и CPI в Raydium.
    #[account(seeds = [AUTHORITY_SEED, vault.key().as_ref()], bump)]
    pub authority: UncheckedAccount<'info>,

    #[account(
        init,
        payer = admin,
        seeds = [SHARE_MINT_SEED, vault.key().as_ref()],
        bump,
        mint::decimals = asset_mint.decimals,
        mint::authority = authority,
        mint::token_program = token_program
    )]
    pub share_mint: Box<InterfaceAccount<'info, Mint>>,

    #[account(
        init,
        payer = admin,
        associated_token::mint = asset_mint,
        associated_token::authority = authority,
        associated_token::token_program = token_program
    )]
    pub asset_account: Box<InterfaceAccount<'info, TokenAccount>>,

    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handler(ctx: Context<InitializeVault>, deposit_cap: u64, clmm_program: Pubkey) -> Result<()> {
    require!(
        clmm_program == RAYDIUM_CLMM_DEVNET || clmm_program == RAYDIUM_CLMM_MAINNET,
        VaultError::InvalidClmmProgram
    );

    let vault = &mut ctx.accounts.vault;
    vault.admin = ctx.accounts.admin.key();
    vault.asset_mint = ctx.accounts.asset_mint.key();
    vault.share_mint = ctx.accounts.share_mint.key();
    vault.asset_account = ctx.accounts.asset_account.key();
    vault.authority = ctx.accounts.authority.key();
    vault.clmm_program = clmm_program;
    vault.deposit_cap = deposit_cap;
    vault.deployed_assets = 0;
    vault.position_nft_mint = Pubkey::default();
    vault.position_pool = Pubkey::default();
    vault.position_tick_lower = 0;
    vault.position_tick_upper = 0;
    vault.paused = false;
    vault.bump = ctx.bumps.vault;
    vault.authority_bump = ctx.bumps.authority;
    vault.share_mint_bump = ctx.bumps.share_mint;

    emit!(VaultInitialized {
        vault: vault.key(),
        admin: vault.admin,
        asset_mint: vault.asset_mint,
        share_mint: vault.share_mint,
    });
    Ok(())
}
