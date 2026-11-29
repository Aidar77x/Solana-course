/**
 * Интеграционные тесты недель 8–10 (localnet): `anchor test`
 * Недели 11–13 требуют настоящего Raydium CLMM и проверяются devnet-скриптами из scripts/.
 */
import * as anchor from "@coral-xyz/anchor";
import { BN, Program } from "@coral-xyz/anchor";
import { Keypair, LAMPORTS_PER_SOL, PublicKey } from "@solana/web3.js";
import {
  createAssociatedTokenAccount,
  createMint,
  getAccount,
  getAssociatedTokenAddressSync,
  getMint,
  mintTo,
  TOKEN_PROGRAM_ID,
  transfer,
} from "@solana/spl-token";
import { expect } from "chai";
import { LiquidityVault } from "../target/types/liquidity_vault";

const CLMM_DEVNET = new PublicKey("devi51mZmdwUJGU9hjN27vEz64Gps7uUefqxg27EAtH");

/** Та же формула, что и в programs/liquidity_vault/src/math.rs */
const toShares = (a: bigint, ta: bigint, ts: bigint) => (a * (ts + 1n)) / (ta + 1n);
const toAssets = (s: bigint, ta: bigint, ts: bigint) => (s * (ta + 1n)) / (ts + 1n);

async function expectError(p: Promise<unknown>, code: string) {
  try {
    await p;
  } catch (e: any) {
    const got = e?.error?.errorCode?.code ?? e?.message ?? String(e);
    expect(String(got)).to.include(code);
    return;
  }
  expect.fail(`ожидалась ошибка ${code}`);
}

describe("liquidity_vault", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);
  const program = anchor.workspace.liquidityVault as Program<LiquidityVault>;
  const conn = provider.connection;
  const admin = (provider.wallet as anchor.Wallet).payer;

  const alice = Keypair.generate();
  const bob = Keypair.generate();
  let mint: PublicKey;
  let vault: PublicKey, authority: PublicKey, shareMint: PublicKey, assetAccount: PublicKey;

  const pda = (seeds: Buffer[]) => PublicKey.findProgramAddressSync(seeds, program.programId)[0];
  const userPda = (u: PublicKey) => pda([Buffer.from("user"), vault.toBuffer(), u.toBuffer()]);
  const bal = async (a: PublicKey) => (await getAccount(conn, a)).amount;
  const supply = async () => (await getMint(conn, shareMint)).supply;

  const accs = (u: Keypair) => ({
    user: u.publicKey,
    vault,
    authority,
    userAccount: userPda(u.publicKey),
    assetMint: mint,
    shareMint,
    userAssetAccount: getAssociatedTokenAddressSync(mint, u.publicKey),
    userShareAccount: getAssociatedTokenAddressSync(shareMint, u.publicKey),
    assetAccount,
    tokenProgram: TOKEN_PROGRAM_ID,
  });
  const deposit = (u: Keypair, amount: bigint, minShares = 0n) =>
    program.methods
      .deposit(new BN(amount.toString()), new BN(minShares.toString()))
      .accountsPartial(accs(u))
      .signers([u])
      .rpc();
  const withdraw = (u: Keypair, shares: bigint, minAssets = 0n) =>
    program.methods
      .withdraw(new BN(shares.toString()), new BN(minAssets.toString()))
      .accountsPartial(accs(u))
      .signers([u])
      .rpc();

  before(async () => {
    for (const k of [alice, bob]) {
      const sig = await conn.requestAirdrop(k.publicKey, 10 * LAMPORTS_PER_SOL);
      await conn.confirmTransaction(sig, "confirmed");
    }
    mint = await createMint(conn, admin, admin.publicKey, null, 6);
    for (const k of [alice, bob]) {
      const ata = await createAssociatedTokenAccount(conn, admin, mint, k.publicKey);
      await mintTo(conn, admin, mint, ata, admin, 1_000_000_000_000n);
    }
    vault = pda([Buffer.from("vault"), mint.toBuffer()]);
    authority = pda([Buffer.from("authority"), vault.toBuffer()]);
    shareMint = pda([Buffer.from("shares"), vault.toBuffer()]);
    assetAccount = getAssociatedTokenAddressSync(mint, authority, true);
  });

  // ------------------------------------------------------------------ неделя 8
  describe("неделя 8: каркас", () => {
    it("отклоняет неизвестную CLMM-программу", async () => {
      await expectError(
        program.methods
          .initializeVault(new BN(0), Keypair.generate().publicKey)
          .accountsPartial({ admin: admin.publicKey, assetMint: mint, tokenProgram: TOKEN_PROGRAM_ID })
          .rpc(),
        "InvalidClmmProgram",
      );
    });

    it("создаёт vault, share-mint и токен-аккаунт", async () => {
      await program.methods
        .initializeVault(new BN(0), CLMM_DEVNET)
        .accountsPartial({ admin: admin.publicKey, assetMint: mint, tokenProgram: TOKEN_PROGRAM_ID })
        .rpc();

      const v = await program.account.vault.fetch(vault);
      expect(v.admin.toBase58()).to.eq(admin.publicKey.toBase58());
      expect(v.assetMint.toBase58()).to.eq(mint.toBase58());
      expect(v.shareMint.toBase58()).to.eq(shareMint.toBase58());
      expect(v.authority.toBase58()).to.eq(authority.toBase58());
      expect(v.clmmProgram.toBase58()).to.eq(CLMM_DEVNET.toBase58());
      expect(v.paused).to.eq(false);

      const sm = await getMint(conn, shareMint);
      expect(sm.decimals).to.eq(6);
      expect(sm.mintAuthority!.toBase58()).to.eq(authority.toBase58());
      expect(sm.supply).to.eq(0n);
      expect((await getAccount(conn, assetAccount)).owner.toBase58()).to.eq(authority.toBase58());
    });

    it("создаёт PDA пользователей", async () => {
      for (const u of [alice, bob]) {
        await program.methods
          .openUserAccount()
          .accountsPartial({ owner: u.publicKey, vault })
          .signers([u])
          .rpc();
        const ua = await program.account.userAccount.fetch(userPda(u.publicKey));
        expect(ua.owner.toBase58()).to.eq(u.publicKey.toBase58());
        expect(ua.totalDeposited.toNumber()).to.eq(0);
      }
    });
  });

  // ------------------------------------------------------------------ неделя 9
  describe("неделя 9: депозит и share-токены", () => {
    it("первый депозит 1:1", async () => {
      await deposit(alice, 1_000_000n);
      expect(await bal(getAssociatedTokenAddressSync(shareMint, alice.publicKey))).to.eq(1_000_000n);
      expect(await bal(assetAccount)).to.eq(1_000_000n);
      const ua = await program.account.userAccount.fetch(userPda(alice.publicKey));
      expect(ua.totalDeposited.toNumber()).to.eq(1_000_000);
      expect(ua.sharesMinted.toNumber()).to.eq(1_000_000);
    });

    it("отклоняет слишком маленький депозит", async () => {
      await expectError(deposit(alice, 999n), "DepositTooSmall");
    });

    it("slippage: min_shares_out выше расчётного", async () => {
      await expectError(deposit(bob, 1_000_000n, 1_000_001n), "SharesSlippage");
    });

    it("после прибыли доля дорожает, новый депозит получает меньше долей", async () => {
      // «доход» vault: 500_000 токенов приходят на счёт напрямую
      await transfer(conn, admin, getAssociatedTokenAddressSync(mint, alice.publicKey), assetAccount, alice, 500_000n);
      const ta = await bal(assetAccount);
      const ts = await supply();
      const expected = toShares(1_500_000n, ta, ts);
      await deposit(bob, 1_500_000n, expected);
      expect(await bal(getAssociatedTokenAddressSync(shareMint, bob.publicKey))).to.eq(expected);
      expect(expected < 1_500_000n).to.eq(true);
    });

    it("лимит депозитов (deposit_cap)", async () => {
      const ta = await bal(assetAccount);
      await program.methods
        .updateConfig(new BN((ta + 10_000n).toString()), null, null)
        .accountsPartial({ admin: admin.publicKey, vault })
        .rpc();
      await expectError(deposit(bob, 20_000n), "DepositCapExceeded");
      await deposit(bob, 10_000n);
      await program.methods
        .updateConfig(new BN(0), null, null)
        .accountsPartial({ admin: admin.publicKey, vault })
        .rpc();
    });

    it("пауза блокирует депозиты", async () => {
      await program.methods.updateConfig(null, true, null).accountsPartial({ admin: admin.publicKey, vault }).rpc();
      await expectError(deposit(alice, 1_000_000n), "VaultPaused");
      await program.methods.updateConfig(null, false, null).accountsPartial({ admin: admin.publicKey, vault }).rpc();
    });

    it("не-админ не может менять настройки", async () => {
      await expectError(
        program.methods
          .updateConfig(null, true, null)
          .accountsPartial({ admin: alice.publicKey, vault })
          .signers([alice])
          .rpc(),
        "ConstraintHasOne",
      );
    });
  });

  // ------------------------------------------------------------------ неделя 10
  describe("неделя 10: вывод через CPI с подписью PDA", () => {
    it("сжигает доли и возвращает токены по курсу", async () => {
      const aliceShares = getAssociatedTokenAddressSync(shareMint, alice.publicKey);
      const aliceTokens = getAssociatedTokenAddressSync(mint, alice.publicKey);
      const shares = (await bal(aliceShares)) / 2n;
      const expected = toAssets(shares, await bal(assetAccount), await supply());
      const before = await bal(aliceTokens);

      await withdraw(alice, shares, expected);

      expect((await bal(aliceTokens)) - before).to.eq(expected);
      expect(expected > shares).to.eq(true); // доля подорожала после «дохода»
      const ua = await program.account.userAccount.fetch(userPda(alice.publicKey));
      expect(ua.sharesBurned.toString()).to.eq(shares.toString());
    });

    it("slippage: min_assets_out выше расчётного", async () => {
      const shares = 1_000n;
      const expected = toAssets(shares, await bal(assetAccount), await supply());
      await expectError(withdraw(bob, shares, expected + 1n), "AssetsSlippage");
    });

    it("нельзя сжечь больше долей, чем есть", async () => {
      const have = await bal(getAssociatedTokenAddressSync(shareMint, bob.publicKey));
      await expectError(withdraw(bob, have + 1n), "0x1"); // SPL Token: InsufficientFunds
    });

    it("нельзя вывести больше свободной ликвидности (средства в стратегии)", async () => {
      const idle = await bal(assetAccount);
      await program.methods
        .reportDeployedAssets(new BN((idle * 10n).toString()))
        .accountsPartial({ admin: admin.publicKey, vault })
        .rpc();
      const have = await bal(getAssociatedTokenAddressSync(shareMint, bob.publicKey));
      await expectError(withdraw(bob, have), "InsufficientIdleLiquidity");
      await program.methods
        .reportDeployedAssets(new BN(0))
        .accountsPartial({ admin: admin.publicKey, vault })
        .rpc();
    });

    it("все выходят — vault пуст, доли сожжены", async () => {
      for (const u of [alice, bob]) {
        const s = await bal(getAssociatedTokenAddressSync(shareMint, u.publicKey));
        await withdraw(u, s);
      }
      expect(await supply()).to.eq(0n);
      // остаток — только «пыль» от округления в пользу vault
      expect(await bal(assetAccount) < 100n).to.eq(true);
    });
  });
});
