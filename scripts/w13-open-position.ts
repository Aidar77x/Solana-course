/**
 * Неделя 13 — открыть позицию vault в CLMM-пуле Raydium в выбранном ценовом диапазоне.
 *
 *   npm run w13:open                 # диапазон ±5% от текущей цены
 *   npm run w13:open -- 10           # ±10%
 *   npm run w13:open -- 0.9 1.1      # явный диапазон цен token1/token0
 */
import { PublicKey } from "@solana/web3.js";
import { fetchPool, loadState, main, need, priceToTick, saveState, setup, vaultPdas } from "./common";
import { openPosition, rangeAroundPrice } from "./position";

main(async () => {
  const { connection, program, payer } = setup();
  const state = loadState();
  const mintA = new PublicKey(need(state, "mintA", "npm run w11:tokens"));
  const poolId = new PublicKey(need(state, "poolId", "npm run w11:pool"));
  const { vault, authority } = vaultPdas(program.programId, mintA);
  const pool = await fetchPool(connection, poolId);

  let range;
  if (process.argv[3]) {
    const lo = priceToTick(process.argv[2], pool.decimals0, pool.decimals1, pool.tickSpacing);
    const hi = priceToTick(process.argv[3], pool.decimals0, pool.decimals1, pool.tickSpacing);
    range = { tickLower: lo, tickUpper: hi === lo ? hi + pool.tickSpacing : hi };
  } else {
    range = rangeAroundPrice(pool, Number(process.argv[2] ?? "5"));
  }

  const nft = await openPosition(
    { connection, program, admin: payer, vault, authority, poolId },
    range.tickLower,
    range.tickUpper,
  );
  saveState({ positionNft: nft.toBase58() });
  console.log("NFT позиции:", nft.toBase58());
});
