/**
 * Неделя 11 (шаг 2) — создать CLMM-пул Raydium TOKEN_A/TOKEN_B на devnet
 * и добавить в него стартовую ликвидность с кошелька (широкий диапазон ±50%).
 *
 *   npm run w11:pool               # начальная цена 1 TOKEN_A = 1 TOKEN_B
 *   npm run w11:pool -- 2.5        # своя начальная цена
 */
import { BN } from "@coral-xyz/anchor";
import { Connection, PublicKey } from "@solana/web3.js";
import { getMint, TOKEN_PROGRAM_ID } from "@solana/spl-token";
import {
  ApiV3Token,
  ClmmConfigInfo,
  DEVNET_PROGRAM_ID,
  Raydium,
  TxVersion,
} from "@raydium-io/raydium-sdk-v2";
import Decimal from "decimal.js";
import {
  clmmPda,
  explorer,
  fetchPool,
  liquidityFromAmounts,
  loadState,
  main,
  need,
  priceToTick,
  saveState,
  setup,
} from "./common";

const WANT_TICK_SPACING = 60; // fee tier 0.25%

/** Найти AmmConfig на devnet: PDA ["amm_config", index u16 BE]. */
async function findAmmConfig(connection: Connection): Promise<ClmmConfigInfo> {
  const found: ClmmConfigInfo[] = [];
  for (let index = 0; index < 16; index++) {
    const id = clmmPda.ammConfig(index);
    const info = await connection.getAccountInfo(id);
    if (!info) continue;
    const d = info.data;
    // 8 disc | 1 bump | index u16 | owner 32 | protocol_fee u32 @43 | trade_fee u32 @47 | tick_spacing u16 @51 | fund_fee u32 @53
    found.push({
      id,
      index: d.readUInt16LE(9),
      protocolFeeRate: d.readUInt32LE(43),
      tradeFeeRate: d.readUInt32LE(47),
      tickSpacing: d.readUInt16LE(51),
      fundFeeRate: d.readUInt32LE(53),
      fundOwner: "",
      description: "",
    });
  }
  if (!found.length) throw new Error("На devnet не найдено ни одного AmmConfig Raydium CLMM");
  const cfg = found.find((c) => c.tickSpacing === WANT_TICK_SPACING) ?? found[0];
  console.log(
    `AmmConfig ${cfg.id.toBase58()}: tickSpacing=${cfg.tickSpacing}, fee=${cfg.tradeFeeRate / 1e4}%`,
  );
  return cfg;
}

async function apiToken(connection: Connection, mint: PublicKey, symbol: string): Promise<ApiV3Token> {
  const m = await getMint(connection, mint);
  return {
    chainId: 103,
    address: mint.toBase58(),
    programId: TOKEN_PROGRAM_ID.toBase58(),
    logoURI: "",
    symbol,
    name: symbol,
    decimals: m.decimals,
    tags: [],
    extensions: {},
  };
}

main(async () => {
  const { connection, payer } = setup();
  const state = loadState();
  const mintA = new PublicKey(need(state, "mintA", "npm run w11:tokens"));
  const mintB = new PublicKey(need(state, "mintB", "npm run w11:tokens"));
  const initialPrice = new Decimal(process.argv[2] ?? "1");

  const raydium = await Raydium.load({
    connection,
    owner: payer,
    cluster: "devnet",
    disableFeatureCheck: true,
    disableLoadToken: true,
    blockhashCommitment: "finalized",
  });

  // 1. Создание пула. SDK сам упорядочит mint0 < mint1 и пересчитает цену.
  let poolId = state.poolId;
  if (!poolId) {
    const { execute, extInfo } = await raydium.clmm.createPool({
      programId: DEVNET_PROGRAM_ID.CLMM_PROGRAM_ID,
      mint1: await apiToken(connection, mintA, "TOKEN_A"),
      mint2: await apiToken(connection, mintB, "TOKEN_B"),
      ammConfig: await findAmmConfig(connection),
      initialPrice,
      txVersion: TxVersion.LEGACY,
    });
    const { txId } = await execute({ sendAndConfirm: true });
    poolId = extInfo.address.id;
    saveState({ poolId });
    console.log("Пул создан:", poolId, explorer(txId));
  } else {
    console.log("Пул уже создан:", poolId);
  }

  // 2. Стартовая ликвидность с кошелька: диапазон ±50% от текущей цены
  const pool = await fetchPool(connection, new PublicKey(poolId));
  const price = new Decimal(pool.sqrtPriceX64.toString()).div(new Decimal(2).pow(64)).pow(2)
    .mul(new Decimal(10).pow(pool.decimals0 - pool.decimals1));
  const tickLower = priceToTick(price.mul(0.5), pool.decimals0, pool.decimals1, pool.tickSpacing);
  const tickUpper =
    priceToTick(price.mul(1.5), pool.decimals0, pool.decimals1, pool.tickSpacing) + pool.tickSpacing;
  console.log(`Текущая цена token1/token0 = ${price.toSignificantDigits(8)}, тик ${pool.tickCurrent}`);
  console.log(`Стартовая ликвидность в диапазоне тиков [${tickLower}, ${tickUpper})`);

  const amount0 = new BN(100_000).mul(new BN(10).pow(new BN(pool.decimals0)));
  const amount1Max = new BN(500_000).mul(new BN(10).pow(new BN(pool.decimals1)));
  const liquidity = liquidityFromAmounts(pool.sqrtPriceX64, tickLower, tickUpper, amount0, amount1Max);

  const { poolInfo, poolKeys } = await raydium.clmm.getPoolInfoFromRpc(poolId);
  const { execute } = await raydium.clmm.openPositionFromBase({
    poolInfo,
    poolKeys,
    tickLower,
    tickUpper,
    base: "MintA",
    baseAmount: amount0,
    otherAmountMax: amount1Max,
    liquidity,
    ownerInfo: { useSOLBalance: false },
    withMetadata: "no-create",
    txVersion: TxVersion.LEGACY,
    computeBudgetConfig: { units: 600_000, microLamports: 50_000 },
  });
  const { txId } = await execute({ sendAndConfirm: true });
  console.log("Ликвидность добавлена:", explorer(txId));
});
