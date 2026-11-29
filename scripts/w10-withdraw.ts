/**
 * Неделя 10 — вывод: сжигаем share-токены, vault возвращает TOKEN_A через CPI с подписью PDA.
 *
 *   npm run w10:withdraw            # вывести половину долей
 *   npm run w10:withdraw -- all     # вывести всё
 *   npm run w10:withdraw -- 250     # сжечь 250 долей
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
  const shareMint = await getMint(connection, pdas.shareMint);
  const userShareAta = getAssociatedTokenAddressSync(pdas.shareMint, payer.publicKey);
  const userAssetAta = getAssociatedTokenAddressSync(mintA, payer.publicKey);
  const balance = new BN((await getAccount(connection, userShareAta)).amount.toString());

  const arg = process.argv[2];
  const shares =
    arg === "all"
      ? balance
      : arg
        ? new BN(new Decimal(arg).mul(new Decimal(10).pow(shareMint.decimals)).toFixed(0))
        : balance.divn(2);
  if (shares.isZero()) throw new Error("Нет долей для вывода");

  const vault = await fetchVault(program, pdas.vault);
  const idle = new BN((await getAccount(connection, pdas.assetAccount)).amount.toString());
  const totalAssets = idle.add(vault.deployedAssets);
  const expected = shares
    .mul(totalAssets.addn(1))
    .div(new BN(shareMint.supply.toString()).addn(1));
  const minAssets = expected.muln(995).divn(1000);

  const before = (await getAccount(connection, userAssetAta)).amount;
  const sig = await program.methods
    .withdraw(shares, minAssets)
    .accountsPartial({
      user: payer.publicKey,
      vault: pdas.vault,
      authority: pdas.authority,
      userAccount: userPda(program.programId, pdas.vault, payer.publicKey),
      assetMint: mintA,
      shareMint: pdas.shareMint,
      userAssetAccount: userAssetAta,
      userShareAccount: userShareAta,
      assetAccount: pdas.assetAccount,
      tokenProgram: TOKEN_PROGRAM_ID,
    })
    .rpc();
  const after = (await getAccount(connection, userAssetAta)).amount;

  console.log("withdraw:", explorer(sig));
  console.log(`Сожжено долей: ${shares.toString()}, получено TOKEN_A (raw): ${after - before}`);
});
