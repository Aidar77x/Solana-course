/**
 * Админ: сообщить vault оценку активов вне asset_account (в TOKEN_A, raw-единицы).
 * Влияет на цену доли: total_assets = idle TOKEN_A + deployed_assets.
 *
 *   npx ts-node scripts/report-deployed.ts 123456789
 */
import { BN } from "@coral-xyz/anchor";
import { PublicKey } from "@solana/web3.js";
import { explorer, loadState, main, need, setup, vaultPdas } from "./common";

main(async () => {
  const { program, payer } = setup();
  const mintA = new PublicKey(need(loadState(), "mintA", "npm run w11:tokens"));
  const { vault } = vaultPdas(program.programId, mintA);
  const value = new BN(process.argv[2] ?? "0");
  const sig = await program.methods
    .reportDeployedAssets(value)
    .accountsPartial({ admin: payer.publicKey, vault })
    .rpc();
  console.log(`deployed_assets = ${value}:`, explorer(sig));
});
