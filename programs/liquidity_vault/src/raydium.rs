//! Минимальный CPI-клиент для Raydium CLMM (без зависимости от крейта raydium-amm-v3,
//! чтобы не тянуть его версию Anchor). Инструкции собираются вручную:
//! 8 байт дискриминатора Anchor (`sha256("global:<name>")[..8]`) + аргументы в Borsh.
//!
//! Порядок аккаунтов совпадает с исходниками https://github.com/raydium-io/raydium-clmm
//! (`programs/amm/src/instructions/*`).
use crate::errors::VaultError;
use anchor_lang::prelude::*;
use anchor_lang::solana_program::{
    hash::hash,
    instruction::{AccountMeta, Instruction},
    program::invoke_signed,
};

pub fn sighash(name: &str) -> [u8; 8] {
    let h = hash(format!("global:{name}").as_bytes()).to_bytes();
    let mut out = [0u8; 8];
    out.copy_from_slice(&h[..8]);
    out
}

/// Описание аккаунта для CPI: сам AccountInfo + флаги.
pub struct Acc<'a, 'info> {
    pub info: &'a AccountInfo<'info>,
    pub writable: bool,
    pub signer: bool,
}

pub fn ro<'a, 'info>(info: &'a AccountInfo<'info>) -> Acc<'a, 'info> {
    Acc { info, writable: false, signer: false }
}
pub fn rw<'a, 'info>(info: &'a AccountInfo<'info>) -> Acc<'a, 'info> {
    Acc { info, writable: true, signer: false }
}
pub fn signer<'a, 'info>(info: &'a AccountInfo<'info>, writable: bool) -> Acc<'a, 'info> {
    Acc { info, writable, signer: true }
}

/// Собрать и вызвать инструкцию Raydium с подписью PDA vault.
/// `remaining` пробрасываются как есть (tick arrays, bitmap extension, reward-аккаунты).
pub fn invoke_clmm<'info>(
    program: &AccountInfo<'info>,
    accounts: Vec<Acc<'_, 'info>>,
    remaining: &[AccountInfo<'info>],
    data: Vec<u8>,
    signer_seeds: &[&[&[u8]]],
) -> Result<()> {
    let mut metas = Vec::with_capacity(accounts.len() + remaining.len());
    let mut infos = Vec::with_capacity(accounts.len() + remaining.len() + 1);
    for a in accounts.iter() {
        metas.push(if a.writable {
            AccountMeta::new(*a.info.key, a.signer)
        } else {
            AccountMeta::new_readonly(*a.info.key, a.signer)
        });
        infos.push(a.info.clone());
    }
    for r in remaining.iter() {
        metas.push(if r.is_writable {
            AccountMeta::new(*r.key, false)
        } else {
            AccountMeta::new_readonly(*r.key, false)
        });
        infos.push(r.clone());
    }
    infos.push(program.clone());
    let ix = Instruction { program_id: *program.key, accounts: metas, data };
    invoke_signed(&ix, &infos, signer_seeds).map_err(Into::into)
}

// ---------------------------------------------------------------- data builders

pub fn swap_v2_data(
    amount: u64,
    other_amount_threshold: u64,
    sqrt_price_limit_x64: u128,
    is_base_input: bool,
) -> Vec<u8> {
    let mut d = sighash("swap_v2").to_vec();
    d.extend_from_slice(&amount.to_le_bytes());
    d.extend_from_slice(&other_amount_threshold.to_le_bytes());
    d.extend_from_slice(&sqrt_price_limit_x64.to_le_bytes());
    d.push(is_base_input as u8);
    d
}

#[allow(clippy::too_many_arguments)]
pub fn open_position_v2_data(
    tick_lower_index: i32,
    tick_upper_index: i32,
    tick_array_lower_start_index: i32,
    tick_array_upper_start_index: i32,
    liquidity: u128,
    amount_0_max: u64,
    amount_1_max: u64,
    with_metadata: bool,
    base_flag: Option<bool>,
) -> Vec<u8> {
    let mut d = sighash("open_position_v2").to_vec();
    d.extend_from_slice(&tick_lower_index.to_le_bytes());
    d.extend_from_slice(&tick_upper_index.to_le_bytes());
    d.extend_from_slice(&tick_array_lower_start_index.to_le_bytes());
    d.extend_from_slice(&tick_array_upper_start_index.to_le_bytes());
    d.extend_from_slice(&liquidity.to_le_bytes());
    d.extend_from_slice(&amount_0_max.to_le_bytes());
    d.extend_from_slice(&amount_1_max.to_le_bytes());
    d.push(with_metadata as u8);
    match base_flag {
        None => d.push(0),
        Some(b) => {
            d.push(1);
            d.push(b as u8);
        }
    }
    d
}

pub fn decrease_liquidity_v2_data(liquidity: u128, amount_0_min: u64, amount_1_min: u64) -> Vec<u8> {
    let mut d = sighash("decrease_liquidity_v2").to_vec();
    d.extend_from_slice(&liquidity.to_le_bytes());
    d.extend_from_slice(&amount_0_min.to_le_bytes());
    d.extend_from_slice(&amount_1_min.to_le_bytes());
    d
}

pub fn close_position_data() -> Vec<u8> {
    sighash("close_position").to_vec()
}

// ---------------------------------------------------------------- account readers

/// Нужные поля `PoolState` (zero-copy, `repr(C, packed)`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoolSnapshot {
    pub amm_config: Pubkey,
    pub token_mint_0: Pubkey,
    pub token_mint_1: Pubkey,
    pub token_vault_0: Pubkey,
    pub token_vault_1: Pubkey,
    pub observation_key: Pubkey,
    pub tick_spacing: u16,
    pub liquidity: u128,
    pub sqrt_price_x64: u128,
    pub tick_current: i32,
}

fn pk(d: &[u8], off: usize) -> Pubkey {
    Pubkey::new_from_array(d[off..off + 32].try_into().unwrap())
}

/// Разбор байтов PoolState. Смещения:
/// 8 discriminator | 1 bump | amm_config 9 | owner 41 | mint0 73 | mint1 105 | vault0 137 |
/// vault1 169 | observation 201 | decimals 233,234 | tick_spacing 235 | liquidity 237 |
/// sqrt_price_x64 253 | tick_current 269
pub fn parse_pool(d: &[u8]) -> Result<PoolSnapshot> {
    require!(d.len() >= 273, VaultError::InvalidAccountData);
    Ok(PoolSnapshot {
        amm_config: pk(d, 9),
        token_mint_0: pk(d, 73),
        token_mint_1: pk(d, 105),
        token_vault_0: pk(d, 137),
        token_vault_1: pk(d, 169),
        observation_key: pk(d, 201),
        tick_spacing: u16::from_le_bytes(d[235..237].try_into().unwrap()),
        liquidity: u128::from_le_bytes(d[237..253].try_into().unwrap()),
        sqrt_price_x64: u128::from_le_bytes(d[253..269].try_into().unwrap()),
        tick_current: i32::from_le_bytes(d[269..273].try_into().unwrap()),
    })
}

pub fn read_pool(info: &AccountInfo, clmm_program: &Pubkey) -> Result<PoolSnapshot> {
    require_keys_eq!(*info.owner, *clmm_program, VaultError::InvalidPool);
    let data = info.try_borrow_data()?;
    parse_pool(&data)
}

/// Нужные поля `PersonalPositionState` (Borsh):
/// 8 discriminator | 1 bump | nft_mint 9 | pool_id 41 | tick_lower 73 | tick_upper 77 | liquidity 81
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PersonalPositionSnapshot {
    pub nft_mint: Pubkey,
    pub pool_id: Pubkey,
    pub tick_lower_index: i32,
    pub tick_upper_index: i32,
    pub liquidity: u128,
}

pub fn parse_personal_position(d: &[u8]) -> Result<PersonalPositionSnapshot> {
    require!(d.len() >= 97, VaultError::InvalidAccountData);
    Ok(PersonalPositionSnapshot {
        nft_mint: pk(d, 9),
        pool_id: pk(d, 41),
        tick_lower_index: i32::from_le_bytes(d[73..77].try_into().unwrap()),
        tick_upper_index: i32::from_le_bytes(d[77..81].try_into().unwrap()),
        liquidity: u128::from_le_bytes(d[81..97].try_into().unwrap()),
    })
}

pub fn read_personal_position(
    info: &AccountInfo,
    clmm_program: &Pubkey,
) -> Result<PersonalPositionSnapshot> {
    require_keys_eq!(*info.owner, *clmm_program, VaultError::InvalidPosition);
    let data = info.try_borrow_data()?;
    parse_personal_position(&data)
}

/// Цена внутри диапазона позиции? (Raydium: активна, если lower <= tick_current < upper)
pub fn in_range(tick_current: i32, tick_lower: i32, tick_upper: i32) -> bool {
    tick_current >= tick_lower && tick_current < tick_upper
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discriminators_match_anchor() {
        // значения из IDL Raydium CLMM
        assert_eq!(sighash("swap_v2"), [43, 4, 237, 11, 26, 201, 30, 98]);
        assert_eq!(sighash("open_position_v2"), [77, 184, 74, 214, 112, 86, 241, 199]);
        assert_eq!(sighash("decrease_liquidity_v2"), [58, 127, 188, 62, 79, 82, 196, 96]);
        assert_eq!(sighash("close_position"), [123, 134, 81, 0, 49, 68, 98, 98]);
    }

    #[test]
    fn swap_data_layout() {
        let d = swap_v2_data(1, 2, 3, true);
        assert_eq!(d.len(), 8 + 8 + 8 + 16 + 1);
        assert_eq!(d[8], 1);
        assert_eq!(d[16], 2);
        assert_eq!(d[24], 3);
        assert_eq!(*d.last().unwrap(), 1);
    }

    #[test]
    fn open_position_data_layout() {
        let d = open_position_v2_data(-120, 120, -3600, 0, 5, 6, 7, false, None);
        assert_eq!(d.len(), 8 + 4 * 4 + 16 + 8 + 8 + 1 + 1);
        assert_eq!(i32::from_le_bytes(d[8..12].try_into().unwrap()), -120);
        let d2 = open_position_v2_data(0, 60, 0, 0, 1, 1, 1, true, Some(true));
        assert_eq!(&d2[d2.len() - 3..], &[1, 1, 1]);
    }

    #[test]
    fn parse_pool_offsets() {
        let mut d = vec![0u8; 1544];
        d[73..105].copy_from_slice(&[1u8; 32]);
        d[105..137].copy_from_slice(&[2u8; 32]);
        d[235..237].copy_from_slice(&60u16.to_le_bytes());
        d[253..269].copy_from_slice(&(1u128 << 64).to_le_bytes());
        d[269..273].copy_from_slice(&(-887i32).to_le_bytes());
        let p = parse_pool(&d).unwrap();
        assert_eq!(p.token_mint_0, Pubkey::new_from_array([1u8; 32]));
        assert_eq!(p.token_mint_1, Pubkey::new_from_array([2u8; 32]));
        assert_eq!(p.tick_spacing, 60);
        assert_eq!(p.sqrt_price_x64, 1u128 << 64);
        assert_eq!(p.tick_current, -887);
    }

    #[test]
    fn range_check() {
        assert!(in_range(0, -60, 60));
        assert!(in_range(-60, -60, 60));
        assert!(!in_range(60, -60, 60));
        assert!(!in_range(-61, -60, 60));
    }
}
