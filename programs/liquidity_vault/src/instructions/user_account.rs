//! Неделя 8 — PDA пользователя.
use crate::constants::USER_SEED;
use crate::state::{UserAccount, Vault};
use anchor_lang::prelude::*;

#[derive(Accounts)]
pub struct OpenUserAccount<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,

    pub vault: Box<Account<'info, Vault>>,

    #[account(
        init,
        payer = owner,
        space = 8 + UserAccount::INIT_SPACE,
        seeds = [USER_SEED, vault.key().as_ref(), owner.key().as_ref()],
        bump
    )]
    pub user_account: Box<Account<'info, UserAccount>>,

    pub system_program: Program<'info, System>,
}

pub fn handler(ctx: Context<OpenUserAccount>) -> Result<()> {
    let ua = &mut ctx.accounts.user_account;
    ua.owner = ctx.accounts.owner.key();
    ua.vault = ctx.accounts.vault.key();
    ua.total_deposited = 0;
    ua.total_withdrawn = 0;
    ua.shares_minted = 0;
    ua.shares_burned = 0;
    ua.last_action_ts = Clock::get()?.unix_timestamp;
    ua.bump = ctx.bumps.user_account;
    Ok(())
}
