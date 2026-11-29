/**
 * Неделя 13 — ребалансировка: если цена вышла из диапазона позиции,
 * закрыть её (on-chain проверка `only_if_out_of_range = true`) и открыть новую вокруг текущей цены.
 *
 *   npm run w13:rebalance            # новый диапазон ±5%
 *   npm run w13:rebalance -- 10      # ±10%
 *   npm run w13:rebalance -- 5 watch # проверять каждые 60 секунд
 */
import { PublicKey } from "@solana/web3.js";
import { fetchPool, loadState, main, need, saveState, setup, vaultPdas } from "./common";
import { closePosition, manageAccounts, openPosition, rangeAroundPrice, VaultCtx } from "./position";

async function tick(ctx: VaultCtx, widthPct: number) {
  const m = await manageAccounts(ctx);
  const t = m.pool.tickCurrent;
  const inRange = t >= m.lower && t < m.upper;
  console.log(
    `[${new Date().toISOString()}] тик ${t}, диапазон [${m.lower}, ${m.upper}) → ${inRange ? "в диапазоне" : "ВНЕ диапазона"}`,
  );
  if (inRange) return;

  await closePosition(ctx, true);
  const pool = await fetchPool(ctx.connection, ctx.poolId);
  const r = rangeAroundPrice(pool, widthPct);
  const nft = await openPosition(ctx, r.tickLower, r.tickUpper);
  saveState({ positionNft: nft.toBase58() });
  console.log("Позиция переставлена, новый NFT:", nft.toBase58());
}

main(async () => {
  const { connection, program, payer } = setup();
  const state = loadState();
  const mintA = new PublicKey(need(state, "mintA", "npm run w11:tokens"));
  const poolId = new PublicKey(need(state, "poolId", "npm run w11:pool"));
  const { vault, authority } = vaultPdas(program.programId, mintA);
  const ctx: VaultCtx = { connection, program, admin: payer, vault, authority, poolId };
  const width = Number(process.argv[2] ?? "5");

  await tick(ctx, width);
  if (process.argv[3] === "watch") {
    for (;;) {
      await new Promise((r) => setTimeout(r, 60_000));
      await tick(ctx, width).catch((e) => console.error("Ошибка ребалансировки:", e.message ?? e));
    }
  }
});
