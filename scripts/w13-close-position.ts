/**
 * Неделя 13 — закрыть позицию vault: вывести всю ликвидность и комиссии, сжечь NFT.
 *
 *   npm run w13:close
 */
import { PublicKey } from "@solana/web3.js";
import { loadState, main, need, saveState, setup, vaultPdas } from "./common";
import { closePosition } from "./position";

main(async () => {
  const { connection, program, payer } = setup();
  const state = loadState();
  const mintA = new PublicKey(need(state, "mintA", "npm run w11:tokens"));
  const poolId = new PublicKey(need(state, "poolId", "npm run w11:pool"));
  const { vault, authority } = vaultPdas(program.programId, mintA);
  await closePosition({ connection, program, admin: payer, vault, authority, poolId }, false);
  saveState({ positionNft: undefined });
});
