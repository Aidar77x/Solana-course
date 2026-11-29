/**
 * Состояние vault: настройки, балансы, доли, текущая позиция и пул.
 *
 *   npm run status
 */
import { PublicKey } from "@solana/web3.js";
import { getAccount, getAssociatedTokenAddressSync, getMint } from "@solana/spl-token";
import { fetchPool, fetchVault, loadState, main, need, setup, vaultPdas } from "./common";
import { poolPrice } from "./position";

main(async () => {
  const { connection, program } = setup();
  const state = loadState();
  const mintA = new PublicKey(need(state, "mintA", "npm run w11:tokens"));
  const pdas = vaultPdas(program.programId, mintA);
  const v = await fetchVault(program, pdas.vault);

  const bal = async (mint: PublicKey) => {
    try {
      return (await getAccount(connection, getAssociatedTokenAddressSync(mint, pdas.authority, true))).amount;
    } catch {
      return 0n;
    }
  };
  const supply = (await getMint(connection, pdas.shareMint)).supply;
  const idleA = await bal(mintA);

  console.log("Vault           :", pdas.vault.toBase58());
  console.log("Admin           :", v.admin.toBase58());
  console.log("Paused          :", v.paused, " cap:", v.depositCap.toString());
  console.log("Share supply    :", supply.toString());
  console.log("Idle TOKEN_A    :", idleA.toString());
  if (state.mintB) console.log("Idle TOKEN_B    :", (await bal(new PublicKey(state.mintB))).toString());
  console.log("Deployed (оценка):", v.deployedAssets.toString());
  console.log("SOL authority   :", (await connection.getBalance(pdas.authority)) / 1e9);

  if (state.poolId) {
    const pool = await fetchPool(connection, new PublicKey(state.poolId));
    console.log(`Пул ${state.poolId}: тик ${pool.tickCurrent}, цена token1/token0 ${poolPrice(pool).toSignificantDigits(8)}`);
  }
  if (!v.positionNftMint.equals(PublicKey.default)) {
    console.log(
      `Позиция NFT ${v.positionNftMint.toBase58()} [${v.positionTickLower}, ${v.positionTickUpper})`,
    );
  } else {
    console.log("Открытой позиции нет");
  }
});
