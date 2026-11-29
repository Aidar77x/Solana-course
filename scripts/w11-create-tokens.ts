/**
 * Неделя 11 (шаг 1) — создать два тестовых SPL-токена на devnet и намайнить их себе.
 * TOKEN_A — базовый токен vault, TOKEN_B — второй токен пары CLMM.
 *
 *   npm run w11:tokens
 */
import { createMint, getOrCreateAssociatedTokenAccount, mintTo } from "@solana/spl-token";
import { main, saveState, setup } from "./common";

const DECIMALS = 6;
const SUPPLY = 1_000_000n * 10n ** BigInt(DECIMALS); // 1 000 000 токенов каждого вида

main(async () => {
  const { connection, payer } = setup();
  console.log("Кошелёк:", payer.publicKey.toBase58());

  const mints = [];
  for (const name of ["TOKEN_A", "TOKEN_B"]) {
    const mint = await createMint(connection, payer, payer.publicKey, null, DECIMALS);
    const ata = await getOrCreateAssociatedTokenAccount(connection, payer, mint, payer.publicKey);
    await mintTo(connection, payer, mint, ata.address, payer, SUPPLY);
    console.log(`${name}: ${mint.toBase58()} (намайнено ${SUPPLY / 10n ** BigInt(DECIMALS)})`);
    mints.push(mint.toBase58());
  }

  saveState({ mintA: mints[0], mintB: mints[1] });
  console.log("Сохранено в scripts/.devnet-state.json");
});
