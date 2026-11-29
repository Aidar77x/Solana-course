use anchor_lang::prelude::*;

/// Seed аккаунта настроек vault: ["vault", asset_mint]
#[constant]
pub const VAULT_SEED: &[u8] = b"vault";
/// Seed PDA-подписанта vault: ["authority", vault]
#[constant]
pub const AUTHORITY_SEED: &[u8] = b"authority";
/// Seed mint-а share-токена: ["shares", vault]
#[constant]
pub const SHARE_MINT_SEED: &[u8] = b"shares";
/// Seed PDA пользователя: ["user", vault, owner]
#[constant]
pub const USER_SEED: &[u8] = b"user";

/// "Виртуальные" активы и доли (защита от inflation / donation-атаки первого депозитора).
pub const VIRTUAL_ASSETS: u128 = 1;
pub const VIRTUAL_SHARES: u128 = 1;

/// Минимальный депозит в минимальных единицах токена.
#[constant]
pub const MIN_DEPOSIT: u64 = 1_000;

/// Raydium CLMM program id (devnet).
pub const RAYDIUM_CLMM_DEVNET: Pubkey = pubkey!("devi51mZmdwUJGU9hjN27vEz64Gps7uUefqxg27EAtH");
/// Raydium CLMM program id (mainnet-beta).
pub const RAYDIUM_CLMM_MAINNET: Pubkey = pubkey!("CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VXaW7grrKgrWqK");
/// SPL Memo program (нужен Raydium в *_v2 инструкциях).
pub const MEMO_PROGRAM_ID: Pubkey = pubkey!("MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr");
/// Metaplex Token Metadata program.
pub const METADATA_PROGRAM_ID: Pubkey = pubkey!("metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s");
