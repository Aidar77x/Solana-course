/**
 * Неделя 12 — своп токенов из vault через CLMM-пул Raydium с ограничением slippage.
 * Котировка и список tick arrays считаются Raydium SDK, сам своп — CPI из нашей программы.
 *
 *   npm run w12:swap -- 100            # продать 100 TOKEN_A за TOKEN_B
 *   npm run w12:swap -- 50 B           # продать 50 TOKEN_B за TOKEN_A
 *   npm run w12:swap -- 100 A 0.5      # slippage 0.5% (по умолчанию 1%)
 */
import { BN } from "@coral-xyz/anchor";
import { AccountMeta, PublicKey } from "@solana/web3.js";
import {
  getAccount,
  getAssociatedTokenAddressSync,
  TOKEN_2022_PROGRAM_ID,
  TOKEN_PROGRAM_ID,
} from "@solana/spl-token";
import { PoolUtils, Raydium } from "@raydium-io/raydium-sdk-v2";
import Decimal from "decimal.js";
import {
  CLMM_PROGRAM_ID,
  clmmPda,
  computeBudget,
  explorer,
  fetchPool,
  loadState,
  main,
  MEMO_PROGRAM_ID,
  need,
  setup,
  vaultPdas,
} from "./common";

main(async () => {
  const { connection, program, payer } = setup();
  const state = loadState();
  const mintA = new PublicKey(need(state, "mintA", "npm run w11:tokens"));
  const mintB = new PublicKey(need(state, "mintB", "npm run w11:tokens"));
  const poolId = new PublicKey(need(state, "poolId", "npm run w11:pool"));
  const pdas = vaultPdas(program.programId, mintA);

  const sellB = (process.argv[3] ?? "A").toUpperCase() === "B";
  const slippagePct = Number(process.argv[4] ?? "1");
  const [inMint, outMint] = sellB ? [mintB, mintA] : [mintA, mintB];

  const pool = await fetchPool(connection, poolId);
  const inIs0 = inMint.equals(pool.mint0);
  const inDecimals = inIs0 ? pool.decimals0 : pool.decimals1;
  const amountIn = new BN(
    new Decimal(process.argv[2] ?? "100").mul(new Decimal(10).pow(inDecimals)).toFixed(0),
  );

  // Котировка: ожидаемый выход, минимальный выход (с учётом slippage) и нужные tick arrays
  const raydium = await Raydium.load({
    connection,
    owner: payer,
    cluster: "devnet",
    disableFeatureCheck: true,
    disableLoadToken: true,
  });
  const { poolInfo, computePoolInfo, tickData } = await raydium.clmm.getPoolInfoFromRpc(
    poolId.toBase58(),
  );
  const quote = PoolUtils.computeAmountOutFormat({
    poolInfo: computePoolInfo,
    tickArrayCache: tickData[poolId.toBase58()],
    tickarrayBitmapExtension: computePoolInfo.exBitmapInfo,
    amountIn,
    tokenOut: inIs0 ? poolInfo.mintB : poolInfo.mintA,
    slippage: slippagePct / 100,
    epochInfo: await connection.getEpochInfo(),
    blockTimestamp: Math.floor(Date.now() / 1000),
    catchLiquidityInsufficient: true,
  });
  const expectedOut = quote.amountOut.amount.raw;
  const minOut = quote.minAmountOut.amount.raw;
  console.log(
    `Продаём ${amountIn} → ожидаем ${expectedOut}, минимум ${minOut} (slippage ${slippagePct}%)`,
  );

  const remainingAccounts: AccountMeta[] = [
    { pubkey: clmmPda.exBitmap(poolId), isSigner: false, isWritable: true },
    ...quote.remainingAccounts.map((pubkey: PublicKey) => ({
      pubkey,
      isSigner: false,
      isWritable: true,
    })),
  ];

  const inputAta = getAssociatedTokenAddressSync(inMint, pdas.authority, true);
  const outputAta = getAssociatedTokenAddressSync(outMint, pdas.authority, true);
  const before = (await getAccount(connection, outputAta)).amount;

  const sig = await program.methods
    .raydiumSwap(amountIn, minOut, new BN(0)) // sqrt_price_limit = 0 → без лимита цены
    .accountsPartial({
      admin: payer.publicKey,
      vault: pdas.vault,
      authority: pdas.authority,
      clmmProgram: CLMM_PROGRAM_ID,
      ammConfig: pool.ammConfig,
      poolState: poolId,
      inputTokenAccount: inputAta,
      outputTokenAccount: outputAta,
      inputVault: inIs0 ? pool.vault0 : pool.vault1,
      outputVault: inIs0 ? pool.vault1 : pool.vault0,
      observationState: pool.observation,
      tokenProgram: TOKEN_PROGRAM_ID,
      tokenProgram2022: TOKEN_2022_PROGRAM_ID,
      memoProgram: MEMO_PROGRAM_ID,
      inputVaultMint: inMint,
      outputVaultMint: outMint,
    })
    .remainingAccounts(remainingAccounts)
    .preInstructions(computeBudget(400_000))
    .rpc();

  const after = (await getAccount(connection, outputAta)).amount;
  console.log("raydium_swap:", explorer(sig));
  console.log(`Получено ${after - before} (raw), минимум был ${minOut}`);
  console.log(
    "Не забудьте обновить оценку размещённых активов: report_deployed_assets (см. docs/week-12.md)",
  );
});
