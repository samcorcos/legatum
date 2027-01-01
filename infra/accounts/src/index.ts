/**
 * Legatum accounts and cloud saves Worker (infra/accounts).
 *
 * - Passwordless email one-time code sign-in via Resend (no passwords stored).
 * - Revocable 90-day bearer session tokens (only SHA-256 stored in D1).
 * - Cross-device cloud saves: gzipped save blobs in R2 keyed by (account_id, campaign_id),
 *   metadata in D1, capped at MAX_CLOUD_SAVES campaigns per account (oldest pruned).
 * - Full account deletion (`DELETE /v1/account`) deletes R2 blobs and all D1 rows.
 * - Never joins with anonymous game uploads (infra/games) or online relay rooms (infra/relay).
 */

import { constantTimeEqual, generateSixDigitCode, gunzipToString, gzipBytes, randomHex, sha256Hex } from "./crypto";
import { sendSignInCodeEmail } from "./email";
import { RateLimit, capFrom, clientIp } from "./rateLimit";

export { RateLimit };

export interface Env {
  DB: D1Database;
  SAVES: R2Bucket;
  RATE_LIMIT: DurableObjectNamespace<RateLimit>;
  ALLOWED_ORIGINS: string;
  EMAIL_FROM?: string;
  MAX_CLOUD_SAVES?: string;
  MAX_CODES_PER_IP_PER_HOUR?: string;
  MAX_CODES_PER_EMAIL_PER_HOUR?: string;
  /** Secret (`wrangler secret put RESEND_API_KEY`). */
  RESEND_API_KEY?: string;
  /** Local dev / automated test only: when "1" and RESEND_API_KEY is unset, returns `dev_code` in JSON. */
  DEV_ECHO_CODE?: string;
}

const CODE_TTL_MS = 10 * 60 * 1000;
const MAX_CODE_ATTEMPTS = 5;
const SESSION_TTL_MS = 90 * 24 * 60 * 60 * 1000;
/** How long a deleted save refuses uploads from devices that had synced it. */
const DELETED_SAVE_TTL_MS = 90 * 24 * 60 * 60 * 1000;
const MAX_GZIP_SAVE_BYTES = 4 * 1024 * 1024;
const MAX_JSON_SAVE_BYTES = 16 * 1024 * 1024;
const CAMPAIGN_ID_RE = /^[A-Za-z0-9_-]{1,64}$/;
const EMAIL_RE = /^[^\s@]+@[^\s@]+\.[^\s@]{2,}$/;

interface AccountRow {
  id: string;
  email: string;
  created_at: string;
  advisor_enabled: number;
  live_feedback_allowed: number;
}

function accountInfo(row: AccountRow) {
  return {
    id: row.id,
    email: row.email,
    createdAt: row.created_at,
    advisorEnabled: row.advisor_enabled === 1,
    liveFeedbackAllowed: row.live_feedback_allowed === 1,
  };
}

interface CloudSaveRow {
  campaign_id: string;
  object_key: string;
  revision: number;
  content_hash: string;
  predecessor_hash: string;
  turn: number;
  saved_at: string;
  label: string;
  faction: string;
  rules_version: number;
  size_bytes: number;
  updated_at: number;
}

/** Origin patterns: exact, `*.host` for any subdomain, `http://host:*` for any port. */
function originAllowed(origin: string | null, allowed: string): boolean {
  if (!origin) return false;
  return allowed
    .split(",")
    .map((p) => p.trim())
    .filter(Boolean)
    .some((pattern) => {
      if (pattern === origin) return true;
      if (pattern.startsWith("*.")) {
        try {
          const u = new URL(origin);
          return u.protocol === "https:" && u.hostname.endsWith(pattern.slice(1));
        } catch {
          return false;
        }
      }
      if (pattern.endsWith(":*")) {
        return new RegExp(`^${pattern.slice(0, -2).replace(/[.]/g, "\\.")}:\\d{1,5}$`).test(origin);
      }
      return false;
    });
}

function cors(origin: string | null, resp: Response): Response {
  const out = new Response(resp.body, resp);
  if (origin) {
    out.headers.set("Access-Control-Allow-Origin", origin);
    out.headers.set("Vary", "Origin");
  }
  out.headers.set("Cache-Control", "no-store");
  return out;
}

const json = (body: unknown, status = 200, extraHeaders?: Record<string, string>): Response =>
  new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json", ...extraHeaders },
  });

function normalizeEmail(raw: unknown): string | null {
  if (typeof raw !== "string") return null;
  const email = raw.trim().toLowerCase();
  if (email.length < 5 || email.length > 254 || !EMAIL_RE.test(email)) return null;
  return email;
}

function bearerToken(request: Request): string | null {
  const header = request.headers.get("Authorization");
  if (!header) return null;
  const match = /^Bearer\s+([0-9a-f]{64})$/i.exec(header.trim());
  return match ? match[1]!.toLowerCase() : null;
}

function newSaveObjectKey(accountId: string, campaignId: string): string {
  return `saves/${accountId}/${campaignId}/${crypto.randomUUID()}.json.gz`;
}

function accountSavesPrefix(accountId: string): string {
  return `saves/${accountId}/`;
}

function toSaveSummary(r: CloudSaveRow) {
  return {
    campaignId: r.campaign_id,
    revision: r.revision,
    contentHash: r.content_hash,
    turn: r.turn,
    savedAt: r.saved_at,
    label: r.label,
    faction: r.faction || undefined,
    rulesVersion: r.rules_version,
    sizeBytes: r.size_bytes,
    updatedAt: r.updated_at,
  };
}

async function deleteAccountPrefix(bucket: R2Bucket, prefix: string): Promise<void> {
  let cursor: string | undefined;
  for (;;) {
    const listed = await bucket.list({ prefix, cursor, limit: 1000 });
    if (listed.objects.length > 0) {
      await bucket.delete(listed.objects.map((o) => o.key));
    }
    if (!listed.truncated) break;
    cursor = listed.cursor;
  }
}

async function drainPendingR2Deletes(env: Env): Promise<void> {
  const rows = await env.DB.prepare("SELECT prefix FROM pending_r2_deletes ORDER BY created_at ASC LIMIT 5")
    .all<{ prefix: string }>();
  for (const row of rows.results) {
    try {
      if (row.prefix.endsWith("/")) {
        await deleteAccountPrefix(env.SAVES, row.prefix);
      } else {
        await env.SAVES.delete(row.prefix);
      }
      await env.DB.prepare("DELETE FROM pending_r2_deletes WHERE prefix = ?").bind(row.prefix).run();
    } catch {
      // Leave the durable row in pending_r2_deletes for the next retry.
    }
  }
}

async function removeQueuedDelete(env: Env, key: string): Promise<void> {
  await env.DB.prepare("DELETE FROM pending_r2_deletes WHERE prefix = ?").bind(key).run();
}

async function deleteObjectAndClearQueue(env: Env, objectKey: string): Promise<void> {
  try {
    await env.SAVES.delete(objectKey);
    await removeQueuedDelete(env, objectKey);
  } catch {
    // Durable obligation remains in pending_r2_deletes for automatic drain.
  }
}

async function readJsonBody(request: Request, maxBytes = 16_384): Promise<Record<string, unknown> | null> {
  try {
    const buf = await request.arrayBuffer();
    if (buf.byteLength === 0 || buf.byteLength > maxBytes) return null;
    const parsed: unknown = JSON.parse(new TextDecoder().decode(buf));
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return null;
    return parsed as Record<string, unknown>;
  } catch {
    return null;
  }
}

async function authenticate(request: Request, env: Env): Promise<{ account: AccountRow; sessionId: string } | null> {
  const token = bearerToken(request);
  if (!token) return null;
  const tokenHash = await sha256Hex(token);
  const now = Date.now();
  const row = await env.DB.prepare(
    `SELECT s.id AS session_id, s.expires_at, a.id, a.email, a.created_at, a.advisor_enabled, a.live_feedback_allowed
     FROM sessions s
     JOIN accounts a ON a.id = s.account_id
     WHERE s.token_hash = ?`,
  )
    .bind(tokenHash)
    .first<AccountRow & { session_id: string; expires_at: number }>();
  if (!row) return null;
  const { session_id: sessionId, expires_at: expiresAt, ...account } = row;
  if (expiresAt <= now) {
    await env.DB.prepare("DELETE FROM sessions WHERE id = ?").bind(sessionId).run();
    return null;
  }
  // Touch last_used_at opportunistically (best effort).
  await env.DB.prepare("UPDATE sessions SET last_used_at = ? WHERE id = ?").bind(now, sessionId).run();
  return { sessionId, account };
}

function extractSaveMetadata(saveText: string): {
  turn: number;
  savedAt: string;
  label: string;
  faction: string;
  rulesVersion: number;
} | null {
  try {
    const outer = JSON.parse(saveText) as Record<string, unknown>;
    if (!outer || typeof outer !== "object" || Array.isArray(outer)) return null;
    if (typeof outer.game !== "string" || outer.game.length === 0) return null;
    const turn = typeof outer.turn === "number" && Number.isInteger(outer.turn) && outer.turn >= 0 && outer.turn <= 100_000
      ? outer.turn
      : null;
    if (turn === null) return null;
    const savedAt = typeof outer.savedAt === "string" && !Number.isNaN(Date.parse(outer.savedAt))
      ? outer.savedAt
      : new Date().toISOString();
    const names = Array.isArray(outer.names)
      ? outer.names.filter((n): n is string => typeof n === "string").slice(0, 8)
      : [];
    const label = (names.join(" & ") || "Saved game").slice(0, 120);
    let rulesVersion = 0;
    const match = /"save_version"\s*:\s*(\d+)/.exec(outer.game);
    if (match) rulesVersion = Number(match[1]);
    return { turn, savedAt, label, faction: "", rulesVersion };
  } catch {
    return null;
  }
}

async function handleRequestCode(request: Request, env: Env): Promise<Response> {
  const body = await readJsonBody(request);
  const email = normalizeEmail(body?.email);
  if (!email) return json({ error: "Enter a valid email address." }, 400);

  const limiter = env.RATE_LIMIT.get(env.RATE_LIMIT.idFromName("global"));
  const ip = clientIp(request) || "local";
  const ipCap = capFrom(env.MAX_CODES_PER_IP_PER_HOUR, 10);
  const ipCheck = await limiter.take("ip", ip, ipCap);
  if (!ipCheck.allowed) {
    return json(
      { error: "Too many sign-in requests from your connection. Try again later." },
      429,
      { "Retry-After": String(ipCheck.retryAfterSec) },
    );
  }
  const emailCap = capFrom(env.MAX_CODES_PER_EMAIL_PER_HOUR, 5);
  const emailCheck = await limiter.take("email", email, emailCap);
  if (!emailCheck.allowed) {
    return json(
      { error: "Too many codes sent to this email. Try again later." },
      429,
      { "Retry-After": String(emailCheck.retryAfterSec) },
    );
  }

  const code = generateSixDigitCode();
  const salt = randomHex(16);
  const codeHash = await sha256Hex(`${salt}|${email}|${code}`);
  const now = Date.now();
  const expiresAt = now + CODE_TTL_MS;
  const codeId = crypto.randomUUID();

  // Replace any older pending codes for this email.
  await env.DB.batch([
    env.DB.prepare("DELETE FROM auth_codes WHERE email = ?").bind(email),
    env.DB.prepare(
      "INSERT INTO auth_codes (id, email, code_hash, salt, expires_at, attempts, created_at) VALUES (?, ?, ?, ?, ?, 0, ?)",
    ).bind(codeId, email, codeHash, salt, expiresAt, now),
  ]);

  if (env.RESEND_API_KEY) {
    const from = env.EMAIL_FROM?.trim() || "Legatum <noreply@playlegatum.com>";
    const sent = await sendSignInCodeEmail({ apiKey: env.RESEND_API_KEY, from, to: email, code });
    if (!sent.ok) {
      await env.DB.prepare("DELETE FROM auth_codes WHERE id = ?").bind(codeId).run();
      return json({ error: "Could not send the sign-in email right now. Please try again." }, 502);
    }
    return json({ ok: true });
  }

  if (env.DEV_ECHO_CODE === "1") {
    return json({ ok: true, dev_code: code });
  }

  await env.DB.prepare("DELETE FROM auth_codes WHERE id = ?").bind(codeId).run();
  return json({ error: "Email sign-in is not configured on this server yet." }, 503);
}

async function handleVerifyCode(request: Request, env: Env): Promise<Response> {
  const body = await readJsonBody(request);
  const email = normalizeEmail(body?.email);
  const rawCode = typeof body?.code === "string" ? body.code.replace(/\s+/g, "") : "";
  if (!email || !/^\d{6}$/.test(rawCode)) {
    return json({ error: "Enter the 6-digit code from your email." }, 400);
  }

  const now = Date.now();
  const row = await env.DB.prepare(
    "SELECT id, code_hash, salt, expires_at, attempts FROM auth_codes WHERE email = ? ORDER BY created_at DESC LIMIT 1",
  )
    .bind(email)
    .first<{ id: string; code_hash: string; salt: string; expires_at: number; attempts: number }>();

  if (!row || row.expires_at <= now) {
    if (row) await env.DB.prepare("DELETE FROM auth_codes WHERE id = ?").bind(row.id).run();
    return json({ error: "That code has expired. Request a new code." }, 401);
  }

  const candidateHash = await sha256Hex(`${row.salt}|${email}|${rawCode}`);
  if (!constantTimeEqual(candidateHash, row.code_hash)) {
    const nextAttempts = row.attempts + 1;
    if (nextAttempts >= MAX_CODE_ATTEMPTS) {
      await env.DB.prepare("DELETE FROM auth_codes WHERE id = ?").bind(row.id).run();
      return json({ error: "Too many wrong codes. Request a new code." }, 401);
    }
    await env.DB.prepare("UPDATE auth_codes SET attempts = ? WHERE id = ?").bind(nextAttempts, row.id).run();
    return json({ error: "That code does not match. Check your email and try again." }, 401);
  }

  // Consume the code.
  await env.DB.prepare("DELETE FROM auth_codes WHERE email = ?").bind(email).run();

  // Upsert the account.
  let account = await env.DB.prepare("SELECT id, email, created_at, advisor_enabled, live_feedback_allowed FROM accounts WHERE email = ?")
    .bind(email)
    .first<AccountRow>();
  if (!account) {
    const newId = crypto.randomUUID();
    const createdAt = new Date(now).toISOString();
    await env.DB.prepare("INSERT INTO accounts (id, email, created_at) VALUES (?, ?, ?)").bind(newId, email, createdAt).run();
    account = { id: newId, email, created_at: createdAt, advisor_enabled: 1, live_feedback_allowed: 0 };
  }

  // Issue a fresh bearer session token.
  const token = randomHex(32);
  const tokenHash = await sha256Hex(token);
  const sessionId = crypto.randomUUID();
  await env.DB.prepare(
    "INSERT INTO sessions (id, account_id, token_hash, created_at, expires_at, last_used_at) VALUES (?, ?, ?, ?, ?, ?)",
  )
    .bind(sessionId, account.id, tokenHash, now, now + SESSION_TTL_MS, now)
    .run();

  return json({ token, account: accountInfo(account) });
}

async function handleGetAccount(auth: { account: AccountRow }, env: Env): Promise<Response> {
  const countRow = await env.DB.prepare("SELECT COUNT(*) AS count FROM cloud_saves WHERE account_id = ?")
    .bind(auth.account.id)
    .first<{ count: number }>();
  return json({
    account: accountInfo(auth.account),
    cloudSavesCount: countRow?.count ?? 0,
  });
}

async function handlePutPreferences(request: Request, auth: { account: AccountRow }, env: Env): Promise<Response> {
  const advisorEnabled = (await readJsonBody(request))?.advisorEnabled;
  if (typeof advisorEnabled !== "boolean") return json({ error: "Choose whether to show the advisor." }, 400);
  const result = await env.DB.prepare("UPDATE accounts SET advisor_enabled = ? WHERE id = ?")
    .bind(Number(advisorEnabled), auth.account.id)
    .run();
  if (!result.meta.changes) return json({ error: "Account was deleted." }, 401);
  return json({ advisorEnabled });
}

async function handleSignOut(auth: { sessionId: string }, env: Env): Promise<Response> {
  await env.DB.prepare("DELETE FROM sessions WHERE id = ?").bind(auth.sessionId).run();
  return json({ ok: true });
}

async function handleDeleteAccount(auth: { account: AccountRow }, env: Env): Promise<Response> {
  const prefix = accountSavesPrefix(auth.account.id);
  const now = Date.now();
  // Delete D1 rows and durably record R2 prefix cleanup in one atomic batch.
  // Concurrent save writes will fail their EXISTS(accounts) check and clean up their own blobs.
  await env.DB.batch([
    env.DB.prepare("DELETE FROM auth_codes WHERE email = ?").bind(auth.account.email),
    env.DB.prepare("DELETE FROM sessions WHERE account_id = ?").bind(auth.account.id),
    env.DB.prepare("DELETE FROM cloud_saves WHERE account_id = ?").bind(auth.account.id),
    env.DB.prepare("DELETE FROM deleted_saves WHERE account_id = ?").bind(auth.account.id),
    env.DB.prepare("DELETE FROM links WHERE account_id = ?").bind(auth.account.id),
    env.DB.prepare("DELETE FROM entitlements WHERE account_id = ?").bind(auth.account.id),
    env.DB.prepare("DELETE FROM accounts WHERE id = ?").bind(auth.account.id),
    env.DB.prepare("INSERT OR REPLACE INTO pending_r2_deletes (prefix, created_at) VALUES (?, ?)").bind(prefix, now),
  ]);
  // Clean the entire account prefix in R2; if R2 fails transiently, pending_r2_deletes retains the work for retry.
  try {
    await deleteAccountPrefix(env.SAVES, prefix);
    await env.DB.prepare("DELETE FROM pending_r2_deletes WHERE prefix = ?").bind(prefix).run();
  } catch {
    // Durable retry record remains in pending_r2_deletes.
  }
  return json({ ok: true });
}

async function handleListSaves(auth: { account: AccountRow }, env: Env): Promise<Response> {
  const maxSaves = capFrom(env.MAX_CLOUD_SAVES, 10);
  const rows = await env.DB.prepare(
    `SELECT campaign_id, object_key, revision, content_hash, predecessor_hash, turn, saved_at, label, faction, rules_version, size_bytes, updated_at
     FROM cloud_saves
     WHERE account_id = ?
     ORDER BY updated_at DESC, turn DESC
     LIMIT ?`,
  )
    .bind(auth.account.id, maxSaves)
    .all<CloudSaveRow>();
  return json({
    saves: rows.results.map(toSaveSummary),
  });
}

function isIncomingNewer(
  existing: CloudSaveRow,
  incoming: { turn: number; savedAt: string },
  isRewind: boolean,
): boolean {
  const incomingMs = Date.parse(incoming.savedAt) || 0;
  const existingMs = Date.parse(existing.saved_at) || 0;
  // A save with an older saved_at timestamp is always stale (e.g., a delayed pre-rewind turn arriving after a rewind).
  if (incomingMs < existingMs) return false;
  if (isRewind) return true;
  if (incoming.turn > existing.turn) return true;
  if (incoming.turn === existing.turn && incomingMs >= existingMs) return true;
  return false;
}

async function handlePutSave(
  request: Request,
  auth: { account: AccountRow },
  campaignId: string,
  env: Env,
): Promise<Response> {
  if (!CAMPAIGN_ID_RE.test(campaignId)) {
    return json({ error: "Invalid campaign id." }, 400);
  }

  const rawBuf = await request.arrayBuffer();
  if (rawBuf.byteLength === 0) return json({ error: "Empty save body." }, 400);

  const isGzip = request.headers.get("Content-Encoding")?.toLowerCase() === "gzip";
  let saveText: string | null;
  let gzBytes: Uint8Array;

  if (isGzip) {
    if (rawBuf.byteLength > MAX_GZIP_SAVE_BYTES) return json({ error: "Save file is too large." }, 413);
    saveText = await gunzipToString(rawBuf, MAX_JSON_SAVE_BYTES);
    if (!saveText) return json({ error: "Could not read gzipped save." }, 400);
    gzBytes = new Uint8Array(rawBuf);
  } else {
    if (rawBuf.byteLength > MAX_JSON_SAVE_BYTES) return json({ error: "Save file is too large." }, 413);
    try {
      saveText = new TextDecoder("utf-8", { fatal: true, ignoreBOM: false }).decode(rawBuf);
    } catch {
      return json({ error: "Save file must be UTF-8 JSON." }, 400);
    }
    gzBytes = await gzipBytes(saveText);
    if (gzBytes.byteLength > MAX_GZIP_SAVE_BYTES) return json({ error: "Save file is too large." }, 413);
  }

  const meta = extractSaveMetadata(saveText);
  if (!meta) return json({ error: "Invalid Legatum save file." }, 400);

  // Extract player label exclusively from the UTF-8 JSON save body so non-Latin names work without header encoding errors.
  const factionHeader = (request.headers.get("X-Save-Faction") ?? "").replace(/[^\x20-\x7e]/g, "").trim().slice(0, 120);
  const isRewind = request.headers.get("X-Save-Rewind") === "1";
  const rawBaseRev = request.headers.get("X-Save-Base-Revision");
  const baseRevision = rawBaseRev && /^\d+$/.test(rawBaseRev.trim()) ? Number(rawBaseRev.trim()) : null;
  const rawPredHash = request.headers.get("X-Save-Predecessor-Hash")?.trim().toLowerCase() ?? "";
  const predecessorHash = /^[0-9a-f]{64}$/.test(rawPredHash) ? rawPredHash : null;
  const faction = factionHeader || meta.faction;
  const label = meta.label;
  const now = Date.now();

  const contentHash = await sha256Hex(saveText);
  const objectKey = newSaveObjectKey(auth.account.id, campaignId);
  await env.SAVES.put(objectKey, gzBytes, {
    httpMetadata: { contentType: "application/json", contentEncoding: "gzip" },
  });

  let nextRevision = 1;
  let supersededKey: string | null = null;
  let committed = false;

  // Retry optimistic-concurrency updates up to 3 times if another writer raced from the same revision.
  for (let attempt = 0; attempt < 3; attempt++) {
    const existing = await env.DB.prepare(
      `SELECT campaign_id, object_key, revision, content_hash, predecessor_hash, turn, saved_at, label, faction, rules_version, size_bytes, updated_at
       FROM cloud_saves
       WHERE account_id = ? AND campaign_id = ?`,
    )
      .bind(auth.account.id, campaignId)
      .first<CloudSaveRow>();

    if (existing) {
      // Exact replay after a lost 200 acknowledgement (including after an evicted-predecessor advance of +2 revisions):
      // return the already-committed revision without a second write.
      const replayMatchesEvicted =
        predecessorHash !== null &&
        baseRevision === existing.revision - 2 &&
        existing.predecessor_hash.length === 64 &&
        constantTimeEqual(existing.predecessor_hash, predecessorHash);
      if (
        existing.content_hash === contentHash &&
        (baseRevision === null ||
          baseRevision === existing.revision - 1 ||
          baseRevision === existing.revision ||
          replayMatchesEvicted)
      ) {
        await env.SAVES.delete(objectKey);
        return json({ ok: true, save: toSaveSummary(existing) });
      }
      if (baseRevision !== null) {
        // Allow advancing past a lost-ack predecessor whose payload was evicted from local rolling storage
        // ONLY when the client supplies the exact SHA-256 digest of the committed revision (baseRevision + 1).
        const matchesEvictedPredecessor =
          predecessorHash !== null &&
          existing.revision === baseRevision + 1 &&
          existing.content_hash.length === 64 &&
          constantTimeEqual(existing.content_hash, predecessorHash);
        // Explicit base revision mismatch means divergent lineage (e.g., remote rewind): reject before timestamp fallback.
        if (baseRevision !== existing.revision && !matchesEvictedPredecessor) {
          await env.SAVES.delete(objectKey);
          return json({ error: "Save conflicts with a newer cloud revision.", reason: "conflict", save: toSaveSummary(existing) }, 409);
        }
        // Even with a matching base revision, never allow a silent rollback to a lower turn without explicit rewind.
        if (!isRewind && meta.turn < existing.turn) {
          await env.SAVES.delete(objectKey);
          return json({ error: "A newer save already exists.", reason: "stale", save: toSaveSummary(existing) }, 409);
        }
      } else if (!isIncomingNewer(existing, { turn: meta.turn, savedAt: meta.savedAt }, isRewind)) {
        await env.SAVES.delete(objectKey);
        return json({ error: "A newer save already exists.", reason: "stale", save: toSaveSummary(existing) }, 409);
      }
    }

    if (!existing) {
      // A base revision means this device had synced the game: if the player deleted it since, it stays deleted.
      // No base revision means a new sync, which is let in and clears the marker.
      const deletedAfter = now - DELETED_SAVE_TTL_MS;
      try {
        const [insertRes] = await env.DB.batch([
          env.DB.prepare(
            `INSERT INTO cloud_saves (account_id, campaign_id, object_key, revision, content_hash, turn, saved_at, label, faction, rules_version, size_bytes, updated_at)
             SELECT ?, ?, ?, 1, ?, ?, ?, ?, ?, ?, ?, ?
             WHERE EXISTS (SELECT 1 FROM accounts WHERE id = ?)
               AND (? = 1 OR NOT EXISTS (
                 SELECT 1 FROM deleted_saves WHERE account_id = ? AND campaign_id = ? AND deleted_at > ?))`,
          ).bind(
            auth.account.id,
            campaignId,
            objectKey,
            contentHash,
            meta.turn,
            meta.savedAt,
            label,
            faction,
            meta.rulesVersion,
            gzBytes.byteLength,
            now,
            auth.account.id,
            baseRevision === null ? 1 : 0,
            auth.account.id,
            campaignId,
            deletedAfter,
          ),
          env.DB.prepare(
            `DELETE FROM deleted_saves WHERE account_id = ? AND campaign_id = ?
               AND EXISTS (SELECT 1 FROM cloud_saves WHERE account_id = ? AND campaign_id = ?)`,
          ).bind(auth.account.id, campaignId, auth.account.id, campaignId),
        ]);
        if ((insertRes?.meta.changes ?? 0) > 0) {
          nextRevision = 1;
          supersededKey = null;
          committed = true;
          break;
        }
      } catch {
        // Unique constraint race: loop and re-evaluate against the winning row.
      }
      if (baseRevision !== null) {
        const marker = await env.DB.prepare(
          "SELECT 1 AS ok FROM deleted_saves WHERE account_id = ? AND campaign_id = ? AND deleted_at > ?",
        )
          .bind(auth.account.id, campaignId, deletedAfter)
          .first<{ ok: number }>();
        if (marker) {
          await env.SAVES.delete(objectKey);
          return json({ error: "This cloud save was deleted.", reason: "deleted" }, 409);
        }
      }
    } else {
      const candidateRevision = existing.revision + 1;
      // Atomically record cleanup obligation for the superseded R2 key alongside the conditional revision update.
      const batchResults = await env.DB.batch([
        env.DB.prepare(
          `INSERT OR REPLACE INTO pending_r2_deletes (prefix, created_at)
           SELECT object_key, ? FROM cloud_saves
           WHERE account_id = ? AND campaign_id = ? AND revision = ?
             AND EXISTS (SELECT 1 FROM accounts WHERE id = ?)`,
        ).bind(now, auth.account.id, campaignId, existing.revision, auth.account.id),
        env.DB.prepare(
          `UPDATE cloud_saves
           SET object_key = ?, revision = ?, content_hash = ?, predecessor_hash = ?, turn = ?, saved_at = ?, label = ?, faction = ?, rules_version = ?, size_bytes = ?, updated_at = ?
           WHERE account_id = ? AND campaign_id = ? AND revision = ?
             AND EXISTS (SELECT 1 FROM accounts WHERE id = ?)`,
        ).bind(
          objectKey,
          candidateRevision,
          contentHash,
          existing.content_hash,
          meta.turn,
          meta.savedAt,
          label,
          faction,
          meta.rulesVersion,
          gzBytes.byteLength,
          now,
          auth.account.id,
          campaignId,
          existing.revision,
          auth.account.id,
        ),
      ]);
      const updateRes = batchResults[1];
      if ((updateRes?.meta.changes ?? 0) > 0) {
        nextRevision = candidateRevision;
        supersededKey = existing.object_key;
        committed = true;
        break;
      }
    }

    // Check whether the account was deleted concurrently.
    const accountStillExists = await env.DB.prepare("SELECT 1 AS ok FROM accounts WHERE id = ?")
      .bind(auth.account.id)
      .first<{ ok: number }>();
    if (!accountStillExists) {
      await env.SAVES.delete(objectKey);
      return json({ error: "Account was deleted." }, 401);
    }
  }

  if (!committed) {
    await env.SAVES.delete(objectKey);
    const latest = await env.DB.prepare(
      `SELECT campaign_id, object_key, revision, content_hash, predecessor_hash, turn, saved_at, label, faction, rules_version, size_bytes, updated_at
       FROM cloud_saves
       WHERE account_id = ? AND campaign_id = ?`,
    )
      .bind(auth.account.id, campaignId)
      .first<CloudSaveRow>();
    if (latest && !isIncomingNewer(latest, { turn: meta.turn, savedAt: meta.savedAt }, isRewind)) {
      return json({ error: "A newer save already exists.", reason: "stale", save: toSaveSummary(latest) }, 409);
    }
    return json({ error: "Save conflicted with another update. Please retry.", reason: "retry" }, 503);
  }

  // Delete the superseded R2 object and clear its durably recorded cleanup obligation.
  if (supersededKey && supersededKey !== objectKey) {
    await deleteObjectAndClearQueue(env, supersededKey);
  }

  // Prune oldest campaigns beyond MAX_CLOUD_SAVES: transactionally queue R2 cleanup + delete matching revision.
  const maxSaves = capFrom(env.MAX_CLOUD_SAVES, 10);
  const overflow = await env.DB.prepare(
    `SELECT campaign_id, revision, object_key FROM cloud_saves
     WHERE account_id = ?
     ORDER BY updated_at DESC, turn DESC
     LIMIT -1 OFFSET ?`,
  )
    .bind(auth.account.id, maxSaves)
    .all<{ campaign_id: string; revision: number; object_key: string }>();

  for (const row of overflow.results) {
    const pruneBatch = await env.DB.batch([
      env.DB.prepare(
        `INSERT OR REPLACE INTO pending_r2_deletes (prefix, created_at)
         SELECT object_key, ? FROM cloud_saves WHERE account_id = ? AND campaign_id = ? AND revision = ?`,
      ).bind(now, auth.account.id, row.campaign_id, row.revision),
      env.DB.prepare(
        "DELETE FROM cloud_saves WHERE account_id = ? AND campaign_id = ? AND revision = ?",
      ).bind(auth.account.id, row.campaign_id, row.revision),
    ]);
    if ((pruneBatch[1]?.meta.changes ?? 0) > 0) {
      await deleteObjectAndClearQueue(env, row.object_key);
    }
  }

  return json({
    ok: true,
    save: {
      campaignId,
      revision: nextRevision,
      contentHash,
      turn: meta.turn,
      savedAt: meta.savedAt,
      label,
      faction: faction || undefined,
      rulesVersion: meta.rulesVersion,
      sizeBytes: gzBytes.byteLength,
      updatedAt: now,
    },
  });
}

async function handleGetSave(auth: { account: AccountRow }, campaignId: string, env: Env): Promise<Response> {
  if (!CAMPAIGN_ID_RE.test(campaignId)) return json({ error: "Invalid campaign id." }, 400);
  const row = await env.DB.prepare("SELECT object_key FROM cloud_saves WHERE account_id = ? AND campaign_id = ?")
    .bind(auth.account.id, campaignId)
    .first<{ object_key: string }>();
  if (!row) return json({ error: "Saved game not found." }, 404);
  const obj = await env.SAVES.get(row.object_key);
  if (!obj) return json({ error: "Saved game not found." }, 404);
  const gzBuf = await obj.arrayBuffer();
  const text = await gunzipToString(gzBuf, MAX_JSON_SAVE_BYTES);
  if (!text) return json({ error: "Saved game is unreadable." }, 500);
  return new Response(text, {
    status: 200,
    headers: { "content-type": "application/json; charset=utf-8" },
  });
}

async function handleDeleteSave(auth: { account: AccountRow }, campaignId: string, env: Env): Promise<Response> {
  if (!CAMPAIGN_ID_RE.test(campaignId)) return json({ error: "Invalid campaign id." }, 400);
  // Transactionally record the R2 cleanup obligation alongside removing the row so a crash never leaks an R2 blob.
  const current = await env.DB.prepare(
    "SELECT revision, object_key FROM cloud_saves WHERE account_id = ? AND campaign_id = ?",
  )
    .bind(auth.account.id, campaignId)
    .first<{ revision: number; object_key: string }>();
  if (!current) return json({ ok: true });
  const now = Date.now();
  const delBatch = await env.DB.batch([
    env.DB.prepare(
      `INSERT OR REPLACE INTO pending_r2_deletes (prefix, created_at)
       SELECT object_key, ? FROM cloud_saves WHERE account_id = ? AND campaign_id = ? AND revision = ?`,
    ).bind(now, auth.account.id, campaignId, current.revision),
    // Same condition as the delete below, so a delete that lost to a newer upload leaves no marker.
    env.DB.prepare(
      `INSERT OR REPLACE INTO deleted_saves (account_id, campaign_id, deleted_at)
       SELECT account_id, campaign_id, ? FROM cloud_saves WHERE account_id = ? AND campaign_id = ? AND revision = ?`,
    ).bind(now, auth.account.id, campaignId, current.revision),
    env.DB.prepare(
      "DELETE FROM cloud_saves WHERE account_id = ? AND campaign_id = ? AND revision = ?",
    ).bind(auth.account.id, campaignId, current.revision),
    env.DB.prepare("DELETE FROM deleted_saves WHERE deleted_at <= ?").bind(now - DELETED_SAVE_TTL_MS),
  ]);
  if ((delBatch[2]?.meta.changes ?? 0) > 0) {
    await deleteObjectAndClearQueue(env, current.object_key);
    return json({ ok: true });
  }
  // Zero rows deleted: confirm whether the campaign is already absent or a newer revision landed concurrently.
  const stillThere = await env.DB.prepare(
    "SELECT revision FROM cloud_saves WHERE account_id = ? AND campaign_id = ?",
  )
    .bind(auth.account.id, campaignId)
    .first<{ revision: number }>();
  if (!stillThere) return json({ ok: true });
  return json({ error: "A newer save was uploaded while deleting.", reason: "conflict" }, 409);
}

export default {
  async fetch(request: Request, env: Env, ctx?: ExecutionContext): Promise<Response> {
    const url = new URL(request.url);
    const origin = request.headers.get("Origin");

    if (request.method === "GET" && url.pathname === "/health") {
      await drainPendingR2Deletes(env);
      return cors(origin && originAllowed(origin, env.ALLOWED_ORIGINS) ? origin : null, json({ ok: true }));
    }

    if (origin && !originAllowed(origin, env.ALLOWED_ORIGINS)) {
      return json({ error: "Origin not allowed." }, 403);
    }

    if (request.method === "OPTIONS") {
      return cors(
        origin,
        new Response(null, {
          status: 204,
          headers: {
            "Access-Control-Allow-Methods": "GET, POST, PUT, DELETE, OPTIONS",
            "Access-Control-Allow-Headers": "Content-Type, Authorization, Content-Encoding, X-Save-Faction, X-Save-Rewind, X-Save-Base-Revision, X-Save-Predecessor-Hash",
            "Access-Control-Max-Age": "86400",
          },
        }),
      );
    }

    // Unauthenticated auth endpoints.
    if (request.method === "POST" && url.pathname === "/v1/auth/request-code") {
      return cors(origin, await handleRequestCode(request, env));
    }
    if (request.method === "POST" && url.pathname === "/v1/auth/verify-code") {
      return cors(origin, await handleVerifyCode(request, env));
    }

    // Authenticated endpoints: opportunistically drain any queued R2 deletes.
    const auth = await authenticate(request, env);
    if (!auth) {
      return cors(origin, json({ error: "Sign in required." }, 401));
    }
    await drainPendingR2Deletes(env);

    if (request.method === "GET" && url.pathname === "/v1/account") {
      return cors(origin, await handleGetAccount(auth, env));
    }
    if (request.method === "PUT" && url.pathname === "/v1/account/preferences") {
      return cors(origin, await handlePutPreferences(request, auth, env));
    }
    if (request.method === "POST" && url.pathname === "/v1/auth/sign-out") {
      return cors(origin, await handleSignOut(auth, env));
    }
    if (request.method === "DELETE" && url.pathname === "/v1/account") {
      return cors(origin, await handleDeleteAccount(auth, env));
    }
    if (request.method === "GET" && url.pathname === "/v1/saves") {
      return cors(origin, await handleListSaves(auth, env));
    }

    const saveMatch = /^\/v1\/saves\/([^/]+)$/.exec(url.pathname);
    if (saveMatch) {
      const campaignId = decodeURIComponent(saveMatch[1]!);
      if (request.method === "PUT") return cors(origin, await handlePutSave(request, auth, campaignId, env));
      if (request.method === "GET") return cors(origin, await handleGetSave(auth, campaignId, env));
      if (request.method === "DELETE") return cors(origin, await handleDeleteSave(auth, campaignId, env));
    }

    return cors(origin, json({ error: "Not found." }, 404));
  },
};
