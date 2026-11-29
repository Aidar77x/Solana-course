/**
 * Неделя 13 — собрать накопленные комиссии позиции vault.
 *
 *   npm run w13:collect
 */
import { PublicKey } from "@solana/web3.js";
import { loadState, main, need, setup, vaultPdas } from "./common";
import { collectFees } from "./position";

main(async () => {
  const { connection, program, payer } = setup();
  const state = loadState();
  const mintA = new PublicKey(need(state, "mintA", "npm run w11:tokens"));
  const poolId = new PublicKey(need(state, "poolId", "npm run w11:pool"));
  const { vault, authority } = vaultPdas(program.programId, mintA);
  await collectFees({ connection, program, admin: payer, vault, authority, poolId });
  console.log("Суммы комиссий — в событии FeesCollected (логи транзакции).");
});
