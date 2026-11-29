/**
 * Неделя 9 — депозит в vault и получение share-токенов.
 *
 *   npm run w09:deposit -- 1000      # внести 1000 TOKEN_A
 */
import { BN } from "@coral-xyz/anchor";
import { PublicKey } from "@solana/web3.js";
import { getAccount, getAssociatedTokenAddressSync, getMint, TOKEN_PROGRAM_ID } from "@solana/spl-token";
import Decimal from "decimal.js";
import { explorer, fetchVault, loadState, main, need, setup, userPda, vaultPdas } from "./common";

main(async () => {
  const { connection, program, payer } = setup();
  const state = loadState();
  const mintA = new PublicKey(need(state, "mintA", "npm run w11:tokens"));
  const pdas = vaultPdas(program.programId, mintA);
  const decimals = (await getMint(connection, mintA)).decimals;
  const amount = new BN(
    new Decimal(process.argv[2] ?? "1000").mul(new Decimal(10).pow(decimals)).toFixed(0),
  );

  // Предварительный расчёт долей (та же формула, что и в программе) + 0.5% допуск
  const vault = await fetchVault(program, pdas.vault);
  const idle = (await getAccount(connection, pdas.assetAccount)).amount;
  const supply = (await getMint(connection, pdas.shareMint)).supply;
  const totalAssets = new BN(idle.toString()).add(vault.deployedAssets);
  const expected = amount.mul(new BN(supply.toString()).addn(1)).div(totalAssets.addn(1));
  const minShares = expected.muln(995).divn(1000);

  const userShareAta = getAssociatedTokenAddressSync(pdas.shareMint, payer.publicKey);
  const sig = await program.methods
    .deposit(amount, minShares)
    .accountsPartial({
      user: payer.publicKey,
      vault: pdas.vault,
      authority: pdas.authority,
      userAccount: userPda(program.programId, pdas.vault, payer.publicKey),
      assetMint: mintA,
      shareMint: pdas.shareMint,
      userAssetAccount: getAssociatedTokenAddressSync(mintA, payer.publicKey),
      userShareAccount: userShareAta,
      assetAccount: pdas.assetAccount,
      tokenProgram: TOKEN_PROGRAM_ID,
    })
    .rpc();

  const shares = (await getAccount(connection, userShareAta)).amount;
  console.log("deposit:", explorer(sig));
  console.log(`Внесено ${amount.toString()} (raw), ожидалось долей ≈ ${expected.toString()}`);
  console.log(`Баланс share-токенов: ${shares}`);
});
