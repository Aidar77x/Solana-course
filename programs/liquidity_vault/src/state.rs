use anchor_lang::prelude::*;

/// Аккаунт настроек vault (PDA ["vault", asset_mint]).
#[account]
#[derive(InitSpace)]
pub struct Vault {
    /// Администратор / менеджер стратегии
    pub admin: Pubkey,
    /// Базовый токен, который принимает vault
    pub asset_mint: Pubkey,
    /// Mint share-токенов (доли пользователей)
    pub share_mint: Pubkey,
    /// Токен-аккаунт vault с базовым токеном (ATA authority)
    pub asset_account: Pubkey,
    /// PDA-подписант: владеет токенами, mint authority share-токенов, payer для Raydium
    pub authority: Pubkey,
    /// Разрешённая программа Raydium CLMM
    pub clmm_program: Pubkey,
    /// Максимум активов под управлением (0 = без лимита)
    pub deposit_cap: u64,
    /// Оценка активов, размещённых вне asset_account (в пуле / в другом токене),
    /// выраженная в базовом токене. Обновляется админом через `report_deployed_assets`.
    pub deployed_assets: u64,
    /// NFT текущей CLMM-позиции (Pubkey::default(), если позиции нет)
    pub position_nft_mint: Pubkey,
    /// Пул текущей позиции
    pub position_pool: Pubkey,
    pub position_tick_lower: i32,
    pub position_tick_upper: i32,
    pub paused: bool,
    pub bump: u8,
    pub authority_bump: u8,
    pub share_mint_bump: u8,
}

impl Vault {
    pub fn has_position(&self) -> bool {
        self.position_nft_mint != Pubkey::default()
    }

    /// Активы под управлением = свободный остаток + размещённые в стратегии.
    pub fn total_assets(&self, idle: u64) -> Option<u64> {
        idle.checked_add(self.deployed_assets)
    }
}

/// PDA пользователя (["user", vault, owner]) — статистика его операций.
/// Сами доли — это share-токены в кошельке пользователя (их можно переводить).
#[account]
#[derive(InitSpace)]
pub struct UserAccount {
    pub owner: Pubkey,
    pub vault: Pubkey,
    pub total_deposited: u64,
    pub total_withdrawn: u64,
    pub shares_minted: u64,
    pub shares_burned: u64,
    pub last_action_ts: i64,
    pub bump: u8,
}
