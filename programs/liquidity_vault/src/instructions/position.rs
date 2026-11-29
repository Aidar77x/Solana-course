//! Неделя 13 — позиция в CLMM-пуле Raydium:
//! открыть в выбранном диапазоне, собрать комиссии, закрыть,
//! переставить при выходе цены из диапазона (close(only_if_out_of_range) + open).
use crate::constants::*;
use crate::errors::VaultError;
use crate::events::{FeesCollected, PositionClosed, PositionOpened};
use crate::raydium::{self, ro, rw, signer};
use crate::state::Vault;
use anchor_lang::prelude::*;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token::Token;
use anchor_spl::token_2022::Token2022;
use anchor_spl::token_interface::{Mint, TokenAccount};

// ============================================================ open_position

#[derive(Accounts)]
pub struct OpenPosition<'info> {
    pub admin: Signer<'info>,

    #[account(mut, has_one = admin, has_one = authority)]
    pub vault: Box<Account<'info, Vault>>,

    /// CHECK: PDA vault: payer и владелец NFT позиции. Должен иметь SOL на ренту.
    #[account(mut, seeds = [AUTHORITY_SEED, vault.key().as_ref()], bump = vault.authority_bump)]
    pub authority: UncheckedAccount<'info>,

    /// CHECK: программа Raydium CLMM.
    #[account(executable, address = vault.clmm_program @ VaultError::InvalidClmmProgram)]
    pub clmm_program: UncheckedAccount<'info>,

    /// Новый keypair — mint NFT позиции (подписывает транзакцию).
    #[account(mut)]
    pub position_nft_mint: Signer<'info>,

    /// CHECK: ATA(authority, position_nft_mint), создаётся Raydium.
    #[account(mut)]
    pub position_nft_account: UncheckedAccount<'info>,

    /// CHECK: PDA Metaplex; не используется при with_metadata = false.
    #[account(mut)]
    pub metadata_account: UncheckedAccount<'info>,

    /// CHECK: владелец — Raydium CLMM.
    #[account(mut, owner = vault.clmm_program @ VaultError::InvalidPool)]
    pub pool_state: UncheckedAccount<'info>,

    /// CHECK: PDA Raydium, проверяется Raydium.
    #[account(mut)]
    pub protocol_position: UncheckedAccount<'info>,

    /// CHECK: PDA Raydium, проверяется Raydium.
    #[account(mut)]
    pub tick_array_lower: UncheckedAccount<'info>,

    /// CHECK: PDA Raydium, проверяется Raydium.
    #[account(mut)]
    pub tick_array_upper: UncheckedAccount<'info>,

    /// CHECK: PDA Raydium ["position", nft_mint], создаётся Raydium.
    #[account(mut)]
    pub personal_position: UncheckedAccount<'info>,

    #[account(mut, token::authority = authority)]
    pub token_account_0: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(mut, token::authority = authority)]
    pub token_account_1: Box<InterfaceAccount<'info, TokenAccount>>,

    /// CHECK: сверяется с pool_state.
    #[account(mut)]
    pub token_vault_0: UncheckedAccount<'info>,

    /// CHECK: сверяется с pool_state.
    #[account(mut)]
    pub token_vault_1: UncheckedAccount<'info>,

    pub rent: Sysvar<'info, Rent>,
    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,

    /// CHECK: Metaplex Token Metadata.
    #[account(address = METADATA_PROGRAM_ID)]
    pub metadata_program: UncheckedAccount<'info>,

    pub token_program_2022: Program<'info, Token2022>,

    #[account(address = token_account_0.mint @ VaultError::InvalidMint)]
    pub vault_0_mint: Box<InterfaceAccount<'info, Mint>>,

    #[account(address = token_account_1.mint @ VaultError::InvalidMint)]
    pub vault_1_mint: Box<InterfaceAccount<'info, Mint>>,
}

#[allow(clippy::too_many_arguments)]
pub fn open_handler<'info>(
    ctx: Context<'_, '_, 'info, 'info, OpenPosition<'info>>,
    tick_lower: i32,
    tick_upper: i32,
    tick_array_lower_start: i32,
    tick_array_upper_start: i32,
    liquidity: u128,
    amount_0_max: u64,
    amount_1_max: u64,
) -> Result<()> {
    let a = &ctx.accounts;
    require!(!a.vault.has_position(), VaultError::PositionAlreadyOpen);

    let pool = raydium::read_pool(&a.pool_state, &a.vault.clmm_program)?;
    require_keys_eq!(a.vault_0_mint.key(), pool.token_mint_0, VaultError::InvalidMint);
    require_keys_eq!(a.vault_1_mint.key(), pool.token_mint_1, VaultError::InvalidMint);
    require_keys_eq!(a.token_vault_0.key(), pool.token_vault_0, VaultError::InvalidPool);
    require_keys_eq!(a.token_vault_1.key(), pool.token_vault_1, VaultError::InvalidPool);
    let spacing = pool.tick_spacing as i32;
    require!(
        spacing > 0
            && tick_lower < tick_upper
            && tick_lower % spacing == 0
            && tick_upper % spacing == 0,
        VaultError::InvalidTickRange
    );

    let vault_key = a.vault.key();
    let seeds: &[&[u8]] = &[AUTHORITY_SEED, vault_key.as_ref(), &[a.vault.authority_bump]];
    let authority = a.authority.to_account_info();

    raydium::invoke_clmm(
        &a.clmm_program.to_account_info(),
        vec![
            signer(&authority, true),                        // payer
            ro(&authority),                                  // position_nft_owner
            signer(&a.position_nft_mint.to_account_info(), true),
            rw(&a.position_nft_account.to_account_info()),
            rw(&a.metadata_account.to_account_info()),
            rw(&a.pool_state.to_account_info()),
            rw(&a.protocol_position.to_account_info()),
            rw(&a.tick_array_lower.to_account_info()),
            rw(&a.tick_array_upper.to_account_info()),
            rw(&a.personal_position.to_account_info()),
            rw(&a.token_account_0.to_account_info()),
            rw(&a.token_account_1.to_account_info()),
            rw(&a.token_vault_0.to_account_info()),
            rw(&a.token_vault_1.to_account_info()),
            ro(&a.rent.to_account_info()),
            ro(&a.system_program.to_account_info()),
            ro(&a.token_program.to_account_info()),
            ro(&a.associated_token_program.to_account_info()),
            ro(&a.metadata_program.to_account_info()),
            ro(&a.token_program_2022.to_account_info()),
            ro(&a.vault_0_mint.to_account_info()),
            ro(&a.vault_1_mint.to_account_info()),
        ],
        ctx.remaining_accounts,
        raydium::open_position_v2_data(
            tick_lower,
            tick_upper,
            tick_array_lower_start,
            tick_array_upper_start,
            liquidity,
            amount_0_max,
            amount_1_max,
            false, // без Metaplex-метаданных — дешевле
            None,
        ),
        &[seeds],
    )?;

    let nft = a.position_nft_mint.key();
    let pool_key = a.pool_state.key();
    let v = &mut ctx.accounts.vault;
    v.position_nft_mint = nft;
    v.position_pool = pool_key;
    v.position_tick_lower = tick_lower;
    v.position_tick_upper = tick_upper;

    emit!(PositionOpened {
        vault: vault_key,
        pool: pool_key,
        position_nft_mint: nft,
        tick_lower,
        tick_upper,
        liquidity,
    });
    Ok(())
}

// ============================================================ collect / close

#[derive(Accounts)]
pub struct ManagePosition<'info> {
    pub admin: Signer<'info>,

    #[account(mut, has_one = admin, has_one = authority)]
    pub vault: Box<Account<'info, Vault>>,

    /// CHECK: PDA vault, владелец NFT позиции.
    #[account(mut, seeds = [AUTHORITY_SEED, vault.key().as_ref()], bump = vault.authority_bump)]
    pub authority: UncheckedAccount<'info>,

    /// CHECK: программа Raydium CLMM.
    #[account(executable, address = vault.clmm_program @ VaultError::InvalidClmmProgram)]
    pub clmm_program: UncheckedAccount<'info>,

    /// CHECK: должен совпадать с позицией vault.
    #[account(mut, address = vault.position_nft_mint @ VaultError::InvalidPosition)]
    pub position_nft_mint: UncheckedAccount<'info>,

    #[account(
        mut,
        token::mint = position_nft_mint,
        token::authority = authority,
        token::token_program = token_program,
    )]
    pub position_nft_account: Box<InterfaceAccount<'info, TokenAccount>>,

    /// CHECK: владелец — Raydium; nft_mint сверяется в обработчике.
    #[account(mut, owner = vault.clmm_program @ VaultError::InvalidPosition)]
    pub personal_position: UncheckedAccount<'info>,

    /// CHECK: должен совпадать с пулом позиции.
    #[account(mut, address = vault.position_pool @ VaultError::InvalidPool)]
    pub pool_state: UncheckedAccount<'info>,

    /// CHECK: PDA Raydium.
    #[account(mut)]
    pub protocol_position: UncheckedAccount<'info>,

    /// CHECK: сверяется с pool_state.
    #[account(mut)]
    pub token_vault_0: UncheckedAccount<'info>,

    /// CHECK: сверяется с pool_state.
    #[account(mut)]
    pub token_vault_1: UncheckedAccount<'info>,

    /// CHECK: PDA Raydium.
    #[account(mut)]
    pub tick_array_lower: UncheckedAccount<'info>,

    /// CHECK: PDA Raydium.
    #[account(mut)]
    pub tick_array_upper: UncheckedAccount<'info>,

    #[account(mut, token::authority = authority)]
    pub token_account_0: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(mut, token::authority = authority)]
    pub token_account_1: Box<InterfaceAccount<'info, TokenAccount>>,

    pub token_program: Program<'info, Token>,
    pub token_program_2022: Program<'info, Token2022>,

    /// CHECK: SPL Memo.
    #[account(address = MEMO_PROGRAM_ID)]
    pub memo_program: UncheckedAccount<'info>,

    #[account(address = token_account_0.mint @ VaultError::InvalidMint)]
    pub vault_0_mint: Box<InterfaceAccount<'info, Mint>>,

    #[account(address = token_account_1.mint @ VaultError::InvalidMint)]
    pub vault_1_mint: Box<InterfaceAccount<'info, Mint>>,

    pub system_program: Program<'info, System>,
}

impl<'info> ManagePosition<'info> {
    fn validate(&self) -> Result<(raydium::PoolSnapshot, raydium::PersonalPositionSnapshot)> {
        require!(self.vault.has_position(), VaultError::NoOpenPosition);
        let pool = raydium::read_pool(&self.pool_state, &self.vault.clmm_program)?;
        require_keys_eq!(self.vault_0_mint.key(), pool.token_mint_0, VaultError::InvalidMint);
        require_keys_eq!(self.vault_1_mint.key(), pool.token_mint_1, VaultError::InvalidMint);
        require_keys_eq!(self.token_vault_0.key(), pool.token_vault_0, VaultError::InvalidPool);
        require_keys_eq!(self.token_vault_1.key(), pool.token_vault_1, VaultError::InvalidPool);
        let pos = raydium::read_personal_position(&self.personal_position, &self.vault.clmm_program)?;
        require_keys_eq!(pos.nft_mint, self.vault.position_nft_mint, VaultError::InvalidPosition);
        require_keys_eq!(pos.pool_id, self.pool_state.key(), VaultError::InvalidPosition);
        Ok((pool, pos))
    }

    /// CPI decrease_liquidity_v2. liquidity = 0 → только сбор комиссий.
    fn decrease(
        &self,
        remaining: &[AccountInfo<'info>],
        liquidity: u128,
        amount_0_min: u64,
        amount_1_min: u64,
    ) -> Result<()> {
        let vault_key = self.vault.key();
        let seeds: &[&[u8]] = &[AUTHORITY_SEED, vault_key.as_ref(), &[self.vault.authority_bump]];
        raydium::invoke_clmm(
            &self.clmm_program.to_account_info(),
            vec![
                signer(&self.authority.to_account_info(), false), // nft_owner
                rw(&self.position_nft_account.to_account_info()),
                rw(&self.personal_position.to_account_info()),
                rw(&self.pool_state.to_account_info()),
                rw(&self.protocol_position.to_account_info()),
                rw(&self.token_vault_0.to_account_info()),
                rw(&self.token_vault_1.to_account_info()),
                rw(&self.tick_array_lower.to_account_info()),
                rw(&self.tick_array_upper.to_account_info()),
                rw(&self.token_account_0.to_account_info()),
                rw(&self.token_account_1.to_account_info()),
                ro(&self.token_program.to_account_info()),
                ro(&self.token_program_2022.to_account_info()),
                ro(&self.memo_program.to_account_info()),
                ro(&self.vault_0_mint.to_account_info()),
                ro(&self.vault_1_mint.to_account_info()),
            ],
            remaining,
            raydium::decrease_liquidity_v2_data(liquidity, amount_0_min, amount_1_min),
            &[seeds],
        )
    }

    fn close_nft(&self) -> Result<()> {
        let vault_key = self.vault.key();
        let seeds: &[&[u8]] = &[AUTHORITY_SEED, vault_key.as_ref(), &[self.vault.authority_bump]];
        raydium::invoke_clmm(
            &self.clmm_program.to_account_info(),
            vec![
                signer(&self.authority.to_account_info(), true), // nft_owner (получает ренту)
                rw(&self.position_nft_mint.to_account_info()),
                rw(&self.position_nft_account.to_account_info()),
                rw(&self.personal_position.to_account_info()),
                ro(&self.system_program.to_account_info()),
                ro(&self.token_program.to_account_info()),
            ],
            &[],
            raydium::close_position_data(),
            &[seeds],
        )
    }

    fn balances(&mut self) -> Result<(u64, u64)> {
        self.token_account_0.reload()?;
        self.token_account_1.reload()?;
        Ok((self.token_account_0.amount, self.token_account_1.amount))
    }
}

/// Собрать накопленные комиссии позиции (decrease_liquidity_v2 c liquidity = 0).
pub fn collect_fees_handler<'info>(
    ctx: Context<'_, '_, 'info, 'info, ManagePosition<'info>>,
) -> Result<()> {
    ctx.accounts.validate()?;
    let (b0, b1) = ctx.accounts.balances()?;
    ctx.accounts.decrease(ctx.remaining_accounts, 0, 0, 0)?;
    let (a0, a1) = ctx.accounts.balances()?;
    emit!(FeesCollected {
        vault: ctx.accounts.vault.key(),
        position_nft_mint: ctx.accounts.vault.position_nft_mint,
        amount_0: a0.saturating_sub(b0),
        amount_1: a1.saturating_sub(b1),
    });
    Ok(())
}

/// Вывести всю ликвидность (+ комиссии) и закрыть позицию (сжечь NFT).
/// `only_if_out_of_range = true` — режим ребалансировки: закрыть, только если цена вне диапазона.
pub fn close_position_handler<'info>(
    ctx: Context<'_, '_, 'info, 'info, ManagePosition<'info>>,
    amount_0_min: u64,
    amount_1_min: u64,
    only_if_out_of_range: bool,
) -> Result<()> {
    let (pool, pos) = ctx.accounts.validate()?;
    if only_if_out_of_range {
        require!(
            !raydium::in_range(pool.tick_current, pos.tick_lower_index, pos.tick_upper_index),
            VaultError::PositionInRange
        );
    }

    let (b0, b1) = ctx.accounts.balances()?;
    // Даже при liquidity == 0 вызываем decrease, чтобы забрать остаток комиссий
    ctx.accounts
        .decrease(ctx.remaining_accounts, pos.liquidity, amount_0_min, amount_1_min)?;
    ctx.accounts.close_nft()?;
    let (a0, a1) = ctx.accounts.balances()?;

    let nft = ctx.accounts.vault.position_nft_mint;
    let v = &mut ctx.accounts.vault;
    v.position_nft_mint = Pubkey::default();
    v.position_pool = Pubkey::default();
    v.position_tick_lower = 0;
    v.position_tick_upper = 0;

    emit!(PositionClosed {
        vault: v.key(),
        position_nft_mint: nft,
        amount_0: a0.saturating_sub(b0),
        amount_1: a1.saturating_sub(b1),
        tick_current: pool.tick_current,
    });
    Ok(())
}
