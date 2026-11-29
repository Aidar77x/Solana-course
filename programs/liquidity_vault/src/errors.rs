use anchor_lang::prelude::*;

#[error_code]
pub enum VaultError {
    #[msg("Сумма должна быть больше нуля")]
    ZeroAmount,
    #[msg("Депозит меньше минимально допустимого")]
    DepositTooSmall,
    #[msg("Превышен лимит депозитов vault")]
    DepositCapExceeded,
    #[msg("Vault поставлен на паузу")]
    VaultPaused,
    #[msg("Получено меньше долей, чем минимально допустимо (slippage)")]
    SharesSlippage,
    #[msg("Получено меньше токенов, чем минимально допустимо (slippage)")]
    AssetsSlippage,
    #[msg("Недостаточно свободной ликвидности в vault: часть средств размещена в стратегии")]
    InsufficientIdleLiquidity,
    #[msg("Арифметическое переполнение")]
    MathOverflow,
    #[msg("Неверный mint токена")]
    InvalidMint,
    #[msg("Неверный владелец токен-аккаунта")]
    InvalidTokenOwner,
    #[msg("Неверная программа Raydium CLMM")]
    InvalidClmmProgram,
    #[msg("Неверный аккаунт пула")]
    InvalidPool,
    #[msg("Своп вернул меньше минимальной суммы (slippage)")]
    SwapSlippage,
    #[msg("Неверный диапазон: tick_lower < tick_upper, оба кратны tick_spacing")]
    InvalidTickRange,
    #[msg("У vault уже есть открытая позиция")]
    PositionAlreadyOpen,
    #[msg("У vault нет открытой позиции")]
    NoOpenPosition,
    #[msg("Неверная позиция")]
    InvalidPosition,
    #[msg("Цена ещё внутри диапазона: ребалансировка не нужна")]
    PositionInRange,
    #[msg("Не удалось прочитать данные аккаунта Raydium")]
    InvalidAccountData,
}
