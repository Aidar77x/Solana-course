/**
 * Общие хелперы для devnet-скриптов: провайдер, программа, PDA, разбор аккаунтов Raydium
 * и математика CLMM (тик <-> цена, ликвидность <-> суммы).
 */
import { AnchorProvider, BN, Idl, Program, Wallet } from "@coral-xyz/anchor";
import {
  ComputeBudgetProgram,
  Connection,
  Keypair,
  PublicKey,
  SystemProgram,
  Transaction,
} from "@solana/web3.js";
import { getAssociatedTokenAddressSync, TOKEN_PROGRAM_ID } from "@solana/spl-token";
import Decimal from "decimal.js";
import fs from "fs";
import os from "os";
import path from "path";

Decimal.set({ precision: 60 });

export const RPC_URL = process.env.RPC_URL ?? "https://api.devnet.solana.com";
export const CLMM_PROGRAM_ID = new PublicKey("devi51mZmdwUJGU9hjN27vEz64Gps7uUefqxg27EAtH");
export const MEMO_PROGRAM_ID = new PublicKey("MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr");
export const METADATA_PROGRAM_ID = new PublicKey("metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s");

// ------------------------------------------------------------------ провайдер / программа

export function loadWallet(): Keypair {
  const file =
    process.env.ANCHOR_WALLET ?? path.join(os.homedir(), ".config", "solana", "id.json");
  const secret = JSON.parse(fs.readFileSync(file, "utf8")) as number[];
  return Keypair.fromSecretKey(Uint8Array.from(secret));
}

export function setup() {
  const connection = new Connection(RPC_URL, "confirmed");
  const payer = loadWallet();
  const provider = new AnchorProvider(connection, new Wallet(payer), {
    commitment: "confirmed",
  });
  const idlPath = path.join(__dirname, "..", "target", "idl", "liquidity_vault.json");
  if (!fs.existsSync(idlPath)) {
    throw new Error("IDL не найден. Сначала выполните `anchor build` и `anchor deploy`.");
  }
  const idl = JSON.parse(fs.readFileSync(idlPath, "utf8")) as Idl;
  const program = new Program(idl, provider);
  return { connection, payer, provider, program };
}

/** Прочитать аккаунт Vault (IDL загружается в рантайме, поэтому без статических типов). */
export async function fetchVault(program: Program<Idl>, address: PublicKey): Promise<any> {
  return (program.account as any).vault.fetch(address);
}

// ------------------------------------------------------------------ состояние между скриптами

export interface DevnetState {
  mintA?: string; // базовый токен vault
  mintB?: string; // второй токен пары
  vault?: string;
  poolId?: string;
  positionNft?: string;
}

const STATE_FILE = path.join(__dirname, ".devnet-state.json");

export function loadState(): DevnetState {
  return fs.existsSync(STATE_FILE) ? JSON.parse(fs.readFileSync(STATE_FILE, "utf8")) : {};
}

export function saveState(patch: Partial<DevnetState>) {
  const next = { ...loadState(), ...patch };
  fs.writeFileSync(STATE_FILE, JSON.stringify(next, null, 2));
  return next;
}

export function need<K extends keyof DevnetState>(s: DevnetState, key: K, hint: string): string {
  const v = s[key];
  if (!v) throw new Error(`В scripts/.devnet-state.json нет "${key}". Сначала запустите ${hint}.`);
  return v;
}

// ------------------------------------------------------------------ PDA vault

export function vaultPdas(programId: PublicKey, assetMint: PublicKey) {
  const [vault] = PublicKey.findProgramAddressSync(
    [Buffer.from("vault"), assetMint.toBuffer()],
    programId,
  );
  const [authority] = PublicKey.findProgramAddressSync(
    [Buffer.from("authority"), vault.toBuffer()],
    programId,
  );
  const [shareMint] = PublicKey.findProgramAddressSync(
    [Buffer.from("shares"), vault.toBuffer()],
    programId,
  );
  const assetAccount = getAssociatedTokenAddressSync(assetMint, authority, true);
  return { vault, authority, shareMint, assetAccount };
}

export function userPda(programId: PublicKey, vault: PublicKey, owner: PublicKey) {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("user"), vault.toBuffer(), owner.toBuffer()],
    programId,
  )[0];
}

// ------------------------------------------------------------------ PDA Raydium CLMM

function i32be(n: number): Buffer {
  const b = Buffer.alloc(4);
  b.writeInt32BE(n);
  return b;
}

export const clmmPda = {
  tickArray: (pool: PublicKey, start: number) =>
    PublicKey.findProgramAddressSync(
      [Buffer.from("tick_array"), pool.toBuffer(), i32be(start)],
      CLMM_PROGRAM_ID,
    )[0],
  protocolPosition: (pool: PublicKey, lower: number, upper: number) =>
    PublicKey.findProgramAddressSync(
      [Buffer.from("position"), pool.toBuffer(), i32be(lower), i32be(upper)],
      CLMM_PROGRAM_ID,
    )[0],
  personalPosition: (nftMint: PublicKey) =>
    PublicKey.findProgramAddressSync(
      [Buffer.from("position"), nftMint.toBuffer()],
      CLMM_PROGRAM_ID,
    )[0],
  exBitmap: (pool: PublicKey) =>
    PublicKey.findProgramAddressSync(
      [Buffer.from("pool_tick_array_bitmap_extension"), pool.toBuffer()],
      CLMM_PROGRAM_ID,
    )[0],
  ammConfig: (index: number) => {
    const b = Buffer.alloc(2);
    b.writeUInt16BE(index);
    return PublicKey.findProgramAddressSync(
      [Buffer.from("amm_config"), b],
      CLMM_PROGRAM_ID,
    )[0];
  },
  metadata: (mint: PublicKey) =>
    PublicKey.findProgramAddressSync(
      [Buffer.from("metadata"), METADATA_PROGRAM_ID.toBuffer(), mint.toBuffer()],
      METADATA_PROGRAM_ID,
    )[0],
};

// ------------------------------------------------------------------ разбор аккаунтов Raydium
// Те же смещения, что и в programs/liquidity_vault/src/raydium.rs

const pk = (d: Buffer, o: number) => new PublicKey(d.subarray(o, o + 32));
const u128 = (d: Buffer, o: number) => new BN(d.subarray(o, o + 16), "le");

export interface PoolState {
  ammConfig: PublicKey;
  mint0: PublicKey;
  mint1: PublicKey;
  vault0: PublicKey;
  vault1: PublicKey;
  observation: PublicKey;
  decimals0: number;
  decimals1: number;
  tickSpacing: number;
  liquidity: BN;
  sqrtPriceX64: BN;
  tickCurrent: number;
}

export function decodePool(d: Buffer): PoolState {
  return {
    ammConfig: pk(d, 9),
    mint0: pk(d, 73),
    mint1: pk(d, 105),
    vault0: pk(d, 137),
    vault1: pk(d, 169),
    observation: pk(d, 201),
    decimals0: d.readUInt8(233),
    decimals1: d.readUInt8(234),
    tickSpacing: d.readUInt16LE(235),
    liquidity: u128(d, 237),
    sqrtPriceX64: u128(d, 253),
    tickCurrent: d.readInt32LE(269),
  };
}

export async function fetchPool(connection: Connection, pool: PublicKey): Promise<PoolState> {
  const info = await connection.getAccountInfo(pool);
  if (!info) throw new Error(`Пул ${pool.toBase58()} не найден`);
  return decodePool(info.data);
}

export interface PersonalPosition {
  nftMint: PublicKey;
  poolId: PublicKey;
  tickLower: number;
  tickUpper: number;
  liquidity: BN;
}

export async function fetchPersonalPosition(
  connection: Connection,
  address: PublicKey,
): Promise<PersonalPosition> {
  const info = await connection.getAccountInfo(address);
  if (!info) throw new Error(`Позиция ${address.toBase58()} не найдена`);
  const d = info.data;
  return {
    nftMint: pk(d, 9),
    poolId: pk(d, 41),
    tickLower: d.readInt32LE(73),
    tickUpper: d.readInt32LE(77),
    liquidity: u128(d, 81),
  };
}

// ------------------------------------------------------------------ математика CLMM

const Q64 = new Decimal(2).pow(64);
export const TICK_ARRAY_SIZE = 60;

/** Цена token1 за token0 (в человекочитаемых единицах) -> тик, округлённый вниз к tick_spacing. */
export function priceToTick(price: Decimal.Value, dec0: number, dec1: number, spacing: number) {
  const raw = new Decimal(price).mul(new Decimal(10).pow(dec1 - dec0));
  const tick = Math.floor(raw.ln().div(new Decimal(1.0001).ln()).toNumber());
  return Math.floor(tick / spacing) * spacing;
}

export function tickToPrice(tick: number, dec0: number, dec1: number): Decimal {
  return new Decimal(1.0001).pow(tick).div(new Decimal(10).pow(dec1 - dec0));
}

export function tickArrayStart(tick: number, spacing: number): number {
  const size = spacing * TICK_ARRAY_SIZE;
  return Math.floor(tick / size) * size;
}

const sqrtAtTick = (tick: number) => new Decimal(1.0001).pow(tick).sqrt();

/** Ликвидность для заданных максимальных сумм (raw), с запасом `safety` (например 0.98). */
export function liquidityFromAmounts(
  sqrtPriceX64: BN,
  tickLower: number,
  tickUpper: number,
  amount0: BN,
  amount1: BN,
  safety = 0.98,
): BN {
  const sp = new Decimal(sqrtPriceX64.toString()).div(Q64);
  const sa = sqrtAtTick(tickLower);
  const sb = sqrtAtTick(tickUpper);
  const a0 = new Decimal(amount0.toString());
  const a1 = new Decimal(amount1.toString());
  const l0 = (lo: Decimal) => a0.mul(lo).mul(sb).div(sb.sub(lo));
  const l1 = (hi: Decimal) => a1.div(hi.sub(sa));
  let l: Decimal;
  if (sp.lte(sa)) l = l0(sa);
  else if (sp.lt(sb)) l = Decimal.min(l0(sp), l1(sp));
  else l = l1(sb);
  return new BN(l.mul(safety).floor().toFixed(0));
}

/** Суммы токенов для ликвидности L в диапазоне (raw, округление вверх). */
export function amountsForLiquidity(
  sqrtPriceX64: BN,
  tickLower: number,
  tickUpper: number,
  liquidity: BN,
): { amount0: BN; amount1: BN } {
  const sp = new Decimal(sqrtPriceX64.toString()).div(Q64);
  const sa = sqrtAtTick(tickLower);
  const sb = sqrtAtTick(tickUpper);
  const L = new Decimal(liquidity.toString());
  const cur = Decimal.min(Decimal.max(sp, sa), sb);
  const a0 = L.mul(sb.sub(cur)).div(cur.mul(sb));
  const a1 = L.mul(cur.sub(sa));
  return { amount0: new BN(a0.ceil().toFixed(0)), amount1: new BN(a1.ceil().toFixed(0)) };
}

// ------------------------------------------------------------------ разное

export const computeBudget = (units = 1_000_000) => [
  ComputeBudgetProgram.setComputeUnitLimit({ units }),
  ComputeBudgetProgram.setComputeUnitPrice({ microLamports: 50_000 }),
];

/** Перевести SOL на PDA authority vault (он платит ренту за аккаунты позиции Raydium). */
export async function fundAuthority(provider: AnchorProvider, authority: PublicKey, lamports: number) {
  const bal = await provider.connection.getBalance(authority);
  if (bal >= lamports) return null;
  const tx = new Transaction().add(
    SystemProgram.transfer({
      fromPubkey: provider.wallet.publicKey,
      toPubkey: authority,
      lamports: lamports - bal,
    }),
  );
  return provider.sendAndConfirm(tx);
}

export async function tokenProgramOf(connection: Connection, mint: PublicKey) {
  const info = await connection.getAccountInfo(mint);
  return info?.owner ?? TOKEN_PROGRAM_ID;
}

export const explorer = (sig: string) =>
  `https://explorer.solana.com/tx/${sig}?cluster=devnet`;

export function main(fn: () => Promise<void>) {
  fn().then(
    () => process.exit(0),
    (e) => {
      console.error(e);
      process.exit(1);
    },
  );
}
