//! Математика долей в стиле ERC-4626 с виртуальными активами/долями.
//! Округление всегда в пользу vault (вниз для пользователя).
use crate::constants::{VIRTUAL_ASSETS, VIRTUAL_SHARES};
use crate::errors::VaultError;
use anchor_lang::prelude::*;

/// Сколько долей получит пользователь за `assets` токенов.
pub fn assets_to_shares(assets: u64, total_assets: u64, total_shares: u64) -> Result<u64> {
    let num = (assets as u128)
        .checked_mul(total_shares as u128 + VIRTUAL_SHARES)
        .ok_or(VaultError::MathOverflow)?;
    let den = total_assets as u128 + VIRTUAL_ASSETS;
    u64::try_from(num / den).map_err(|_| VaultError::MathOverflow.into())
}

/// Сколько токенов получит пользователь за сжигание `shares` долей.
pub fn shares_to_assets(shares: u64, total_assets: u64, total_shares: u64) -> Result<u64> {
    let num = (shares as u128)
        .checked_mul(total_assets as u128 + VIRTUAL_ASSETS)
        .ok_or(VaultError::MathOverflow)?;
    let den = total_shares as u128 + VIRTUAL_SHARES;
    u64::try_from(num / den).map_err(|_| VaultError::MathOverflow.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_deposit_is_one_to_one() {
        assert_eq!(assets_to_shares(1_000_000, 0, 0).unwrap(), 1_000_000);
        assert_eq!(shares_to_assets(1_000_000, 1_000_000, 1_000_000).unwrap(), 1_000_000);
    }

    #[test]
    fn proportional_after_profit() {
        // 1000 долей, активов стало 2000 → 1 доля ≈ 2 токена, округление вниз
        assert_eq!(assets_to_shares(200, 2_000, 1_000).unwrap(), 100);
        assert_eq!(shares_to_assets(100, 2_000, 1_000).unwrap(), 199);
    }

    #[test]
    fn roundtrip_never_profits_user() {
        let (ta, ts) = (123_456_789u64, 98_765_432u64);
        for a in [1u64, 7, 1_000, 55_555, 10_000_000] {
            let s = assets_to_shares(a, ta, ts).unwrap();
            let back = shares_to_assets(s, ta + a, ts + s).unwrap();
            assert!(back <= a, "a={a} s={s} back={back}");
        }
    }

    #[test]
    fn donation_attack_is_not_profitable() {
        // атакующий: депозит 1, затем "донат" 1_000_000 напрямую на счёт vault
        let attacker_shares = assets_to_shares(1, 0, 0).unwrap();
        let ta = 1 + 1_000_000;
        let ts = attacker_shares;
        // жертва вносит 1_500_000
        let victim_shares = assets_to_shares(1_500_000, ta, ts).unwrap();
        let ta2 = ta + 1_500_000;
        let ts2 = ts + victim_shares;
        let attacker_out = shares_to_assets(attacker_shares, ta2, ts2).unwrap();
        assert!(attacker_out < 1_000_001, "атака не должна окупаться");
    }

    #[test]
    fn no_overflow_on_large_values() {
        let s = assets_to_shares(u64::MAX / 2, u64::MAX / 2, u64::MAX / 2).unwrap();
        assert!(s > 0);
    }
}
