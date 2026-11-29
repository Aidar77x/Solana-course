/**
 * Неделя 8 — каркас vault на devnet:
 *  - initialize_vault (аккаунт настроек + share-mint + токен-аккаунт vault)
 *  - open_user_account (PDA пользователя)
 *  - create_vault_token_account для второго токена пары (понадобится в неделях 12–13)
 *  - пополнение PDA authority SOL-ами (рента за аккаунты позиции Raydium)
 *
 *   npm run w08:init
 */
import { BN } from "@coral-xyz/anchor";
import { LAMPORTS_PER_SOL, PublicKey } from "@solana/web3.js";
import { TOKEN_PROGRAM_ID } from "@solana/spl-token";
import {
  CLMM_PROGRAM_ID,
  explorer,
  fundAuthority,
  loadState,
  main,
  need,
  saveState,
  setup,
  userPda,
  vaultPdas,
} from "./common";

main(async () => {
  const { connection, provider, program, payer } = setup();
  const state = loadState();
  const mintA = new PublicKey(need(state, "mintA", "npm run w11:tokens"));
  const mintB = new PublicKey(need(state, "mintB", "npm run w11:tokens"));
  const pdas = vaultPdas(program.programId, mintA);

  if (!(await connection.getAccountInfo(pdas.vault))) {
    const sig = await program.methods
      .initializeVault(new BN(0), CLMM_PROGRAM_ID) // 0 = без лимита депозитов
      .accountsPartial({
        admin: payer.publicKey,
        assetMint: mintA,
        vault: pdas.vault,
        authority: pdas.authority,
        shareMint: pdas.shareMint,
        assetAccount: pdas.assetAccount,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .rpc();
    console.log("initialize_vault:", explorer(sig));
  } else {
    console.log("Vault уже существует:", pdas.vault.toBase58());
  }

  const user = userPda(program.programId, pdas.vault, payer.publicKey);
  if (!(await connection.getAccountInfo(user))) {
    const sig = await program.methods
      .openUserAccount()
      .accountsPartial({ owner: payer.publicKey, vault: pdas.vault, userAccount: user })
      .rpc();
    console.log("open_user_account:", explorer(sig));
  }

  const sig = await program.methods
    .createVaultTokenAccount()
    .accountsPartial({
      admin: payer.publicKey,
      vault: pdas.vault,
      authority: pdas.authority,
      mint: mintB,
      tokenProgram: TOKEN_PROGRAM_ID,
    })
    .rpc();
  console.log("create_vault_token_account (TOKEN_B):", explorer(sig));

  const fund = await fundAuthority(provider, pdas.authority, 0.2 * LAMPORTS_PER_SOL);
  if (fund) console.log("authority пополнен на SOL:", explorer(fund));

  saveState({ vault: pdas.vault.toBase58() });
  console.log({
    vault: pdas.vault.toBase58(),
    authority: pdas.authority.toBase58(),
    shareMint: pdas.shareMint.toBase58(),
    assetAccount: pdas.assetAccount.toBase58(),
    userAccount: user.toBase58(),
  });
});
