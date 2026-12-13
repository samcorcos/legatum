import { DurableObject } from "cloudflare:workers";
import { randomHex, sha256Hex } from "./crypto";

/**
 * Cut IPv6 addresses to /64 so one residential line cannot bypass rate limits by rotating interface IDs.
 * Matches infra/games/src/quota.ts.
 */
export function addressKey(ip: string): string {
  if (!ip.includes(":")) return ip;
  const mapped = /^::ffff:(\d{1,3}(?:\.\d{1,3}){3})$/i.exec(ip);
  if (mapped) return mapped[1]!;
  const [head = "", tail] = ip.split("::");
  const h = head ? head.split(":") : [];
  const t = tail ? tail.split(":") : [];
  const groups = tail === undefined ? h : [...h, ...new Array<string>(Math.max(0, 8 - h.length - t.length)).fill("0"), ...t];
  return `${groups.slice(0, 4).map((g) => g.toLowerCase().replace(/^0+(?=.)/, "")).join(":")}::/64`;
}

export const clientIp = (request: Request): string => request.headers.get("CF-Connecting-IP") ?? "";

export function capFrom(raw: string | undefined, fallback: number): number {
  const n = Number(raw);
  return raw !== undefined && /^\d{1,6}$/.test(raw.trim()) && n >= 1 ? n : fallback;
}

const HOUR_MS = 60 * 60 * 1000;

/**
 * SQLite-backed Durable Object for salted-hash hourly rate limiting.
 * Never stores raw IP addresses or emails; only salted SHA-256 hashes for the current UTC hour.
 */
export class RateLimit extends DurableObject {
  private salt: string | null = null;

  constructor(ctx: DurableObjectState, env: unknown) {
    super(ctx, env as never);
    this.ctx.storage.sql.exec(`
      CREATE TABLE IF NOT EXISTS meta (k TEXT PRIMARY KEY, v TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS hits (bucket TEXT NOT NULL, key_hash TEXT NOT NULL, count INTEGER NOT NULL, PRIMARY KEY (bucket, key_hash));
    `);
  }

  private getSalt(): string {
    if (this.salt) return this.salt;
    const row = this.ctx.storage.sql.exec<{ v: string }>("SELECT v FROM meta WHERE k = 'salt'").toArray()[0];
    if (row) {
      this.salt = row.v;
      return this.salt;
    }
    const created = randomHex(16);
    this.ctx.storage.sql.exec("INSERT INTO meta (k, v) VALUES ('salt', ?)", created);
    this.salt = created;
    return created;
  }

  async take(kind: "ip" | "email", rawKey: string, limit: number): Promise<{ allowed: boolean; retryAfterSec: number }> {
    const now = Date.now();
    const hourIndex = Math.floor(now / HOUR_MS);
    const bucket = `${kind}:${hourIndex}`;
    const key = kind === "ip" ? addressKey(rawKey) : rawKey.trim().toLowerCase();
    const keyHash = (await sha256Hex(`${this.getSalt()}|${kind}|${key}`)).slice(0, 32);

    // Prune older hour buckets for this kind.
    this.ctx.storage.sql.exec("DELETE FROM hits WHERE bucket LIKE ? AND bucket != ?", `${kind}:%`, bucket);

    const existing = this.ctx.storage.sql
      .exec<{ count: number }>("SELECT count FROM hits WHERE bucket = ? AND key_hash = ?", bucket, keyHash)
      .toArray()[0];
    const current = existing?.count ?? 0;
    if (current >= limit) {
      const nextHourMs = (hourIndex + 1) * HOUR_MS;
      return { allowed: false, retryAfterSec: Math.max(1, Math.ceil((nextHourMs - now) / 1000)) };
    }
    this.ctx.storage.sql.exec(
      "INSERT INTO hits (bucket, key_hash, count) VALUES (?, ?, 1) ON CONFLICT(bucket, key_hash) DO UPDATE SET count = count + 1",
      bucket,
      keyHash,
    );
    return { allowed: true, retryAfterSec: 0 };
  }
}
