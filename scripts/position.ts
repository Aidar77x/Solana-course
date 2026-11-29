/**
 * Общие функции для недели 13: открыть / собрать комиссии / закрыть позицию vault в CLMM-пуле.
 */
import { BN, Idl, Program } from "@coral-xyz/anchor";
import { AccountMeta, Connection, Keypair, PublicKey, SYSVAR_RENT_PUBKEY } from "@solana/web3.js";
import {
  ASSOCIATED_TOKEN_PROGRAM_ID,
  getAccount,
  getAssociatedTokenAddressSync,
  TOKEN_2022_PROGRAM_ID,
  TOKEN_PROGRAM_ID,
} from "@solana/spl-token";
import Decimal from "decimal.js";
import {
  amountsForLiquidity,
  CLMM_PROGRAM_ID,
  clmmPda,
  computeBudget,
  explorer,
  fetchPersonalPosition,
  fetchPool,
  fetchVault,
  liquidityFromAmounts,
  MEMO_PROGRAM_ID,
  METADATA_PROGRAM_ID,
  PoolState,
  priceToTick,
  tickArrayStart,
  tickToPrice,
} from "./common";

export interface VaultCtx {
  connection: Connection;
  program: Program<Idl>;
  admin: Keypair;
  vault: PublicKey;
  authority: PublicKey;
  poolId: PublicKey;
}

const ata = (mint: PublicKey, owner: PublicKey) =>
  getAssociatedTokenAddressSync(mint, owner, true);

/** Текущая цена token1 за token0 (человекочитаемая). */
export function poolPrice(pool: PoolState): Decimal {
  return new Decimal(pool.sqrtPriceX64.toString())
    .div(new Decimal(2).pow(64))
    .pow(2)
    .mul(new Decimal(10).pow(pool.decimals0 - pool.decimals1));
}

/** Диапазон ±widthPct% вокруг текущей цены, выровненный по tick_spacing. */
export function rangeAroundPrice(pool: PoolState, widthPct: number) {
  const p = poolPrice(pool);
  const lower = priceToTick(p.mul(1 - widthPct / 100), pool.decimals0, pool.decimals1, pool.tickSpacing);
  let upper =
    priceToTick(p.mul(1 + widthPct / 100), pool.decimals0, pool.decimals1, pool.tickSpacing) +
    pool.tickSpacing;
  if (upper <= lower) upper = lower + pool.tickSpacing;
  return { tickLower: lower, tickUpper: upper };
}

/**
 * Открыть позицию vault. `share` — какую долю свободных балансов vault использовать (0..1].
 */
export async function openPosition(
  ctx: VaultCtx,
  tickLower: number,
  tickUpper: number,
  share = 0.9,
) {
  const { connection, program, admin, vault, authority, poolId } = ctx;
  const pool = await fetchPool(connection, poolId);
  const acc0 = ata(pool.mint0, authority);
  const acc1 = ata(pool.mint1, authority);
  const bal0 = new BN((await getAccount(connection, acc0)).amount.toString());
  const bal1 = new BN((await getAccount(connection, acc1)).amount.toString());
  const max0 = bal0.muln(Math.round(share * 1000)).divn(1000);
  const max1 = bal1.muln(Math.round(share * 1000)).divn(1000);

  const liquidity = liquidityFromAmounts(pool.sqrtPriceX64, tickLower, tickUpper, max0, max1);
  if (liquidity.isZero()) throw new Error("Недостаточно токенов в vault для позиции в этом диапазоне");
  const need = amountsForLiquidity(pool.sqrtPriceX64, tickLower, tickUpper, liquidity);

  const nft = Keypair.generate();
  const startLower = tickArrayStart(tickLower, pool.tickSpacing);
  const startUpper = tickArrayStart(tickUpper, pool.tickSpacing);

  console.log(
    `Позиция [${tickLower}, ${tickUpper}) ≈ цены [${tickToPrice(tickLower, pool.decimals0, pool.decimals1).toSignificantDigits(6)}, ` +
      `${tickToPrice(tickUpper, pool.decimals0, pool.decimals1).toSignificantDigits(6)}), текущий тик ${pool.tickCurrent}`,
  );
  console.log(`liquidity=${liquidity}, нужно ≈ token0 ${need.amount0}, token1 ${need.amount1}`);

  const remaining: AccountMeta[] = [
    { pubkey: clmmPda.exBitmap(poolId), isSigner: false, isWritable: true },
  ];

  const sig = await program.methods
    .openPosition(tickLower, tickUpper, startLower, startUpper, liquidity, max0, max1)
    .accountsPartial({
      admin: admin.publicKey,
      vault,
      authority,
      clmmProgram: CLMM_PROGRAM_ID,
      positionNftMint: nft.publicKey,
      positionNftAccount: getAssociatedTokenAddressSync(nft.publicKey, authority, true),
      metadataAccount: clmmPda.metadata(nft.publicKey),
      poolState: poolId,
      protocolPosition: clmmPda.protocolPosition(poolId, tickLower, tickUpper),
      tickArrayLower: clmmPda.tickArray(poolId, startLower),
      tickArrayUpper: clmmPda.tickArray(poolId, startUpper),
      personalPosition: clmmPda.personalPosition(nft.publicKey),
      tokenAccount0: acc0,
      tokenAccount1: acc1,
      tokenVault0: pool.vault0,
      tokenVault1: pool.vault1,
      rent: SYSVAR_RENT_PUBKEY,
      tokenProgram: TOKEN_PROGRAM_ID,
      associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
      metadataProgram: METADATA_PROGRAM_ID,
      tokenProgram2022: TOKEN_2022_PROGRAM_ID,
      vault0Mint: pool.mint0,
      vault1Mint: pool.mint1,
    })
    .remainingAccounts(remaining)
    .preInstructions(computeBudget(1_000_000))
    .signers([nft])
    .rpc();
  console.log("open_position:", explorer(sig));
  return nft.publicKey;
}

/** Аккаунты для collect_fees / close_position. */
export async function manageAccounts(ctx: VaultCtx) {
  const { connection, program, admin, vault, authority } = ctx;
  const v = await fetchVault(program, vault);
  const nft: PublicKey = v.positionNftMint;
  if (nft.equals(PublicKey.default)) throw new Error("У vault нет открытой позиции");
  const poolId: PublicKey = v.positionPool;
  const pool = await fetchPool(connection, poolId);
  const lower: number = v.positionTickLower;
  const upper: number = v.positionTickUpper;
  return {
    pool,
    nft,
    lower,
    upper,
    accounts: {
      admin: admin.publicKey,
      vault,
      authority,
      clmmProgram: CLMM_PROGRAM_ID,
      positionNftMint: nft,
      positionNftAccount: getAssociatedTokenAddressSync(nft, authority, true),
      personalPosition: clmmPda.personalPosition(nft),
      poolState: poolId,
      protocolPosition: clmmPda.protocolPosition(poolId, lower, upper),
      tokenVault0: pool.vault0,
      tokenVault1: pool.vault1,
      tickArrayLower: clmmPda.tickArray(poolId, tickArrayStart(lower, pool.tickSpacing)),
      tickArrayUpper: clmmPda.tickArray(poolId, tickArrayStart(upper, pool.tickSpacing)),
      tokenAccount0: ata(pool.mint0, authority),
      tokenAccount1: ata(pool.mint1, authority),
      tokenProgram: TOKEN_PROGRAM_ID,
      tokenProgram2022: TOKEN_2022_PROGRAM_ID,
      memoProgram: MEMO_PROGRAM_ID,
      vault0Mint: pool.mint0,
      vault1Mint: pool.mint1,
    },
    remaining: [
      { pubkey: clmmPda.exBitmap(poolId), isSigner: false, isWritable: true },
    ] as AccountMeta[],
  };
}

export async function collectFees(ctx: VaultCtx) {
  const m = await manageAccounts(ctx);
  const sig = await ctx.program.methods
    .collectFees()
    .accountsPartial(m.accounts)
    .remainingAccounts(m.remaining)
    .preInstructions(computeBudget(400_000))
    .rpc();
  console.log("collect_fees:", explorer(sig));
  return sig;
}

export async function closePosition(ctx: VaultCtx, onlyIfOutOfRange: boolean) {
  const m = await manageAccounts(ctx);
  // Минимальные суммы при выводе ликвидности: 98% от расчётных (защита от сэндвича)
  const pos = await fetchPersonalPosition(ctx.connection, m.accounts.personalPosition);
  const exp = amountsForLiquidity(m.pool.sqrtPriceX64, m.lower, m.upper, pos.liquidity);
  const min0 = exp.amount0.muln(98).divn(100);
  const min1 = exp.amount1.muln(98).divn(100);
  console.log(`Вывод liquidity=${pos.liquidity}, минимум token0 ${min0}, token1 ${min1}`);
  const sig = await ctx.program.methods
    .closePosition(min0, min1, onlyIfOutOfRange)
    .accountsPartial(m.accounts)
    .remainingAccounts(m.remaining)
    .preInstructions(computeBudget(600_000))
    .rpc();
  console.log("close_position:", explorer(sig));
  return sig;
}
