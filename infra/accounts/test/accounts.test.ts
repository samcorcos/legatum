import { env, SELF } from "cloudflare:test";
import { beforeAll, beforeEach, describe, expect, it } from "vitest";
import schemaSql from "../migrations/0001_init.sql?raw";
import deletedSavesSql from "../migrations/0002_deleted_saves.sql?raw";
import advisorSql from "../migrations/0003_advisor.sql?raw";
import liveFeedbackSql from "../migrations/0004_live_feedback.sql?raw";
import { gzipBytes } from "../src/crypto";
import type { Env } from "../src/index";

const ORIGIN = "https://playlegatum.com";

function makeSaveJson(turn: number, savedAt = "2026-12-13T12:00:00.000Z", rulesVersion = 148, names = ["Sam"]): string {
  return JSON.stringify({
    version: 1,
    turn,
    savedAt,
    names,
    game: JSON.stringify({ save_version: rulesVersion, turn, players: [] }),
  });
}

async function applySchema(db: D1Database): Promise<void> {
  const statements = `${schemaSql}\n${deletedSavesSql}\n${advisorSql}\n${liveFeedbackSql}`
    .replace(/^--.*$/gm, "")
    .split(";")
    .map((s) => s.trim())
    .filter((s) => s.length > 0);
  for (const stmt of statements) {
    await db.prepare(stmt).run();
  }
}

async function signIn(email: string, ip = "203.0.113.10") {
  const reqResp = await SELF.fetch("https://accounts.playlegatum.com/v1/auth/request-code", {
    method: "POST",
    headers: { Origin: ORIGIN, "Content-Type": "application/json", "CF-Connecting-IP": ip },
    body: JSON.stringify({ email }),
  });
  expect(reqResp.status).toBe(200);
  const reqData = (await reqResp.json()) as { ok: boolean; dev_code?: string };
  expect(reqData.ok).toBe(true);
  expect(reqData.dev_code).toMatch(/^\d{6}$/);

  const verifyResp = await SELF.fetch("https://accounts.playlegatum.com/v1/auth/verify-code", {
    method: "POST",
    headers: { Origin: ORIGIN, "Content-Type": "application/json", "CF-Connecting-IP": ip },
    body: JSON.stringify({ email, code: reqData.dev_code }),
  });
  expect(verifyResp.status).toBe(200);
  return (await verifyResp.json()) as { token: string; account: { id: string; email: string; advisorEnabled: boolean; liveFeedbackAllowed: boolean } };
}

describe("legatum-accounts worker", () => {
  const testEnv = env as unknown as Env;

  beforeAll(async () => {
    await applySchema(testEnv.DB);
  });

  beforeEach(async () => {
    testEnv.DEV_ECHO_CODE = "1";
    testEnv.RESEND_API_KEY = undefined;
    testEnv.MAX_CLOUD_SAVES = "10";
    testEnv.MAX_CODES_PER_IP_PER_HOUR = "100";
    testEnv.MAX_CODES_PER_EMAIL_PER_HOUR = "100";
    await testEnv.DB.batch([
      testEnv.DB.prepare("DELETE FROM pending_r2_deletes"),
      testEnv.DB.prepare("DELETE FROM cloud_saves"),
      testEnv.DB.prepare("DELETE FROM deleted_saves"),
      testEnv.DB.prepare("DELETE FROM sessions"),
      testEnv.DB.prepare("DELETE FROM auth_codes"),
      testEnv.DB.prepare("DELETE FROM accounts"),
    ]);
  });

  it("responds to /health and enforces CORS origin checks", async () => {
    const ok = await SELF.fetch("https://accounts.playlegatum.com/health", { headers: { Origin: ORIGIN } });
    expect(ok.status).toBe(200);
    expect(ok.headers.get("Access-Control-Allow-Origin")).toBe(ORIGIN);

    const bad = await SELF.fetch("https://accounts.playlegatum.com/v1/account", {
      headers: { Origin: "https://evil.example" },
    });
    expect(bad.status).toBe(403);
  });

  it("signs in with a 6-digit code, rejects wrong codes, and revokes on sign-out", async () => {
    const req = await SELF.fetch("https://accounts.playlegatum.com/v1/auth/request-code", {
      method: "POST",
      headers: { Origin: ORIGIN, "Content-Type": "application/json" },
      body: JSON.stringify({ email: "Player@Example.COM" }),
    });
    expect(req.status).toBe(200);
    const { dev_code } = (await req.json()) as { dev_code: string };

    // Wrong code is rejected.
    const wrong = await SELF.fetch("https://accounts.playlegatum.com/v1/auth/verify-code", {
      method: "POST",
      headers: { Origin: ORIGIN, "Content-Type": "application/json" },
      body: JSON.stringify({ email: "player@example.com", code: dev_code === "000000" ? "111111" : "000000" }),
    });
    expect(wrong.status).toBe(401);

    // Correct code signs in and normalizes email.
    const verify = await SELF.fetch("https://accounts.playlegatum.com/v1/auth/verify-code", {
      method: "POST",
      headers: { Origin: ORIGIN, "Content-Type": "application/json" },
      body: JSON.stringify({ email: "player@example.com", code: dev_code }),
    });
    expect(verify.status).toBe(200);
    const { token, account } = (await verify.json()) as { token: string; account: { id: string; email: string } };
    expect(account.email).toBe("player@example.com");

    // Reusing the same code fails.
    const replay = await SELF.fetch("https://accounts.playlegatum.com/v1/auth/verify-code", {
      method: "POST",
      headers: { Origin: ORIGIN, "Content-Type": "application/json" },
      body: JSON.stringify({ email: "player@example.com", code: dev_code }),
    });
    expect(replay.status).toBe(401);

    // Authenticated GET /v1/account succeeds.
    const me = await SELF.fetch("https://accounts.playlegatum.com/v1/account", {
      headers: { Origin: ORIGIN, Authorization: `Bearer ${token}` },
    });
    expect(me.status).toBe(200);
    const meJson = (await me.json()) as { account: { email: string }; cloudSavesCount: number };
    expect(meJson.account.email).toBe("player@example.com");
    expect(meJson.cloudSavesCount).toBe(0);

    // Sign out revokes the session token.
    const out = await SELF.fetch("https://accounts.playlegatum.com/v1/auth/sign-out", {
      method: "POST",
      headers: { Origin: ORIGIN, Authorization: `Bearer ${token}` },
    });
    expect(out.status).toBe(200);

    const afterOut = await SELF.fetch("https://accounts.playlegatum.com/v1/account", {
      headers: { Origin: ORIGIN, Authorization: `Bearer ${token}` },
    });
    expect(afterOut.status).toBe(401);
  });

  it("starts existing accounts with the advisor on and no live feedback permission", async () => {
    const db = testEnv.DB;
    await db.prepare("ALTER TABLE accounts DROP COLUMN live_feedback_allowed").run();
    await db.prepare("ALTER TABLE accounts DROP COLUMN advisor_enabled").run();
    await db.prepare("INSERT INTO accounts (id, email, created_at) VALUES (?, ?, ?)")
      .bind("old", "old@example.com", "2026-12-01T00:00:00Z").run();
    await db.prepare(advisorSql).run();
    await db.prepare(liveFeedbackSql).run();
    expect((await signIn("old@example.com")).account).toMatchObject({ id: "old", advisorEnabled: true, liveFeedbackAllowed: false });
  });

  it("only grants live feedback to the selected account and reflects revocation in existing sessions", async () => {
    const url = "https://accounts.playlegatum.com/v1/account";
    const setAccess = async (email: string, allowed: boolean) => {
      const result = await testEnv.DB.prepare("UPDATE accounts SET live_feedback_allowed = ? WHERE email = ?")
        .bind(Number(allowed), email).run();
      return result.meta.changes;
    };
    const read = async (token: string) => {
      const me = await SELF.fetch(url, { headers: { Origin: ORIGIN, Authorization: `Bearer ${token}` } });
      expect(me.status).toBe(200);
      return (await me.json() as { account: { liveFeedbackAllowed: boolean } }).account.liveFeedbackAllowed;
    };
    const email = "voice@example.com";
    expect(await setAccess(email, true)).toBe(0);
    const alice = await signIn(" Voice@Example.COM ");
    const bob = await signIn("other@example.com");
    expect(alice.account.liveFeedbackAllowed).toBe(false);
    const headers = { Origin: ORIGIN, Authorization: `Bearer ${alice.token}` };
    const update = await SELF.fetch(`${url}/preferences`, {
      method: "PUT", headers: { ...headers, "Content-Type": "application/json" },
      body: JSON.stringify({ advisorEnabled: false, liveFeedbackAllowed: true }),
    });
    expect(await update.json()).toEqual({ advisorEnabled: false });
    expect(await read(alice.token)).toBe(false);
    expect(await setAccess(email, true)).toBe(1);
    expect(await read(alice.token)).toBe(true);
    expect((await signIn(email)).account.liveFeedbackAllowed).toBe(true);
    expect(await read(bob.token)).toBe(false);
    expect(await setAccess(email, false)).toBe(1);
    expect(await read(alice.token)).toBe(false);

    expect(await setAccess(email, true)).toBe(1);
    expect((await SELF.fetch(url, { method: "DELETE", headers })).status).toBe(200);
    expect((await signIn(email)).account.liveFeedbackAllowed).toBe(false);
  });

  it("saves a boolean advisor default only for the signed-in account", async () => {
    const url = "https://accounts.playlegatum.com/v1/account";
    const alice = await signIn("advisor@example.com");
    const bob = await signIn("other@example.com");
    expect(alice.account.advisorEnabled).toBe(true);
    const put = (body: unknown, token?: string) => SELF.fetch(`${url}/preferences`, {
      method: "PUT",
      headers: { Origin: ORIGIN, "Content-Type": "application/json", ...(token && { Authorization: `Bearer ${token}` }) },
      body: JSON.stringify(body),
    });
    const read = async (token: string) => {
      const me = await SELF.fetch(url, { headers: { Origin: ORIGIN, Authorization: `Bearer ${token}` } });
      expect(me.status).toBe(200);
      return (await me.json() as { account: { advisorEnabled: boolean } }).account.advisorEnabled;
    };
    expect((await put({ advisorEnabled: false })).status).toBe(401);
    const saved = await put({ advisorEnabled: false, accountId: bob.account.id }, alice.token);
    expect(saved.status).toBe(200);
    expect(await saved.json()).toEqual({ advisorEnabled: false });
    for (const advisorEnabled of [undefined, null, "true", 1]) {
      expect((await put({ advisorEnabled }, alice.token)).status).toBe(400);
    }
    expect(await read(bob.token)).toBe(true);
    expect(await read(alice.token)).toBe(false);
    const next = await signIn(alice.account.email);
    expect(next.account.advisorEnabled).toBe(false);
    expect((await put({ advisorEnabled: true }, next.token)).status).toBe(200);
    expect(await read(alice.token)).toBe(true);
  });

  it("uploads, lists, downloads, deletes, and isolates cloud saves per account", async () => {
    const alice = await signIn("alice@example.com");
    const bob = await signIn("bob@example.com");

    const saveText = makeSaveJson(14, "2026-12-13T10:30:00.000Z", 148, ["王"]);
    const gz = await gzipBytes(saveText);

    const putResp = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-1", {
      method: "PUT",
      headers: {
        Origin: ORIGIN,
        Authorization: `Bearer ${alice.token}`,
        "Content-Type": "application/json",
        "Content-Encoding": "gzip",
        "X-Save-Faction": "Rome",
      },
      body: gz,
    });
    expect(putResp.status).toBe(200);

    const listResp = await SELF.fetch("https://accounts.playlegatum.com/v1/saves", {
      headers: { Origin: ORIGIN, Authorization: `Bearer ${alice.token}` },
    });
    expect(listResp.status).toBe(200);
    const listed = (await listResp.json()) as { saves: Array<{ campaignId: string; turn: number; label: string; faction?: string; rulesVersion: number }> };
    expect(listed.saves).toHaveLength(1);
    expect(listed.saves[0]).toMatchObject({
      campaignId: "camp-1",
      turn: 14,
      label: "王",
      faction: "Rome",
      rulesVersion: 148,
    });

    // Bob cannot read or see Alice's save.
    const bobList = await SELF.fetch("https://accounts.playlegatum.com/v1/saves", {
      headers: { Origin: ORIGIN, Authorization: `Bearer ${bob.token}` },
    });
    expect(((await bobList.json()) as { saves: unknown[] }).saves).toHaveLength(0);

    const bobGet = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-1", {
      headers: { Origin: ORIGIN, Authorization: `Bearer ${bob.token}` },
    });
    expect(bobGet.status).toBe(404);

    // Alice downloads exact save text.
    const getResp = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-1", {
      headers: { Origin: ORIGIN, Authorization: `Bearer ${alice.token}` },
    });
    expect(getResp.status).toBe(200);
    expect(await getResp.text()).toBe(saveText);

    // Seed an orphaned R2 blob (simulating an interrupted write before D1 commit) and verify DELETE /v1/account removes the whole prefix.
    await testEnv.SAVES.put(`saves/${alice.account.id}/camp-orphan/deadbeef.json.gz`, gz);

    // Delete account wipes all R2 objects under the account prefix and revokes session.
    const delResp = await SELF.fetch("https://accounts.playlegatum.com/v1/account", {
      method: "DELETE",
      headers: { Origin: ORIGIN, Authorization: `Bearer ${alice.token}` },
    });
    expect(delResp.status).toBe(200);

    const remaining = await testEnv.SAVES.list({ prefix: `saves/${alice.account.id}/` });
    expect(remaining.objects).toHaveLength(0);

    const afterDel = await SELF.fetch("https://accounts.playlegatum.com/v1/account", {
      headers: { Origin: ORIGIN, Authorization: `Bearer ${alice.token}` },
    });
    expect(afterDel.status).toBe(401);
  });

  it("rejects stale older-turn uploads with 409 and accepts explicit rewinds", async () => {
    const user = await signIn("order@example.com");
    const turn10 = makeSaveJson(10, "2026-12-13T12:10:00.000Z");
    const turn8Stale = makeSaveJson(8, "2026-12-13T12:08:00.000Z");
    const turn7Rewind = makeSaveJson(7, "2026-12-13T12:12:00.000Z");

    const r10 = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-ord", {
      method: "PUT",
      headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}`, "Content-Type": "application/json" },
      body: turn10,
    });
    expect(r10.status).toBe(200);

    // Stale older turn finishing late must NOT overwrite turn 10.
    const r8 = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-ord", {
      method: "PUT",
      headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}`, "Content-Type": "application/json" },
      body: turn8Stale,
    });
    expect(r8.status).toBe(409);

    const check10 = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-ord", {
      headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}` },
    });
    expect(await check10.text()).toBe(turn10);

    // Explicit rewind with a newer timestamp IS accepted and cleans up the old R2 object.
    const rRewind = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-ord", {
      method: "PUT",
      headers: {
        Origin: ORIGIN,
        Authorization: `Bearer ${user.token}`,
        "Content-Type": "application/json",
        "X-Save-Rewind": "1",
      },
      body: turn7Rewind,
    });
    expect(rRewind.status).toBe(200);

    const check7 = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-ord", {
      headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}` },
    });
    expect(await check7.text()).toBe(turn7Rewind);
    const objs = await testEnv.SAVES.list({ prefix: `saves/${user.account.id}/camp-ord/` });
    expect(objs.objects).toHaveLength(1);

    // A delayed pre-rewind turn 10 (with an older savedAt than the rewind) must be rejected as stale!
    const delayedPreRewind10 = makeSaveJson(10, "2026-12-13T12:11:00.000Z");
    const rDelayed = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-ord", {
      method: "PUT",
      headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}`, "Content-Type": "application/json" },
      body: delayedPreRewind10,
    });
    expect(rDelayed.status).toBe(409);
    expect(((await rDelayed.json()) as { reason?: string }).reason).toBe("stale");

    // A device whose clock is slightly behind still succeeds when it supplies the matching X-Save-Base-Revision.
    const skewedTurn8 = makeSaveJson(8, "2026-12-13T12:10:00.000Z");
    const rSkewed = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-ord", {
      method: "PUT",
      headers: {
        Origin: ORIGIN,
        Authorization: `Bearer ${user.token}`,
        "Content-Type": "application/json",
        "X-Save-Base-Revision": "2",
      },
      body: skewedTurn8,
    });
    expect(rSkewed.status).toBe(200);
  });

  it("prunes oldest cloud saves past MAX_CLOUD_SAVES", async () => {
    testEnv.MAX_CLOUD_SAVES = "3";
    const user = await signIn("prune@example.com");

    for (let i = 1; i <= 4; i++) {
      const resp = await SELF.fetch(`https://accounts.playlegatum.com/v1/saves/camp-${i}`, {
        method: "PUT",
        headers: {
          Origin: ORIGIN,
          Authorization: `Bearer ${user.token}`,
          "Content-Type": "application/json",
        },
        body: makeSaveJson(i * 5, `2026-12-13T10:0${i}:00.000Z`),
      });
      expect(resp.status).toBe(200);
      await new Promise((r) => setTimeout(r, 5));
    }

    const listResp = await SELF.fetch("https://accounts.playlegatum.com/v1/saves", {
      headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}` },
    });
    const { saves } = (await listResp.json()) as { saves: Array<{ campaignId: string }> };
    expect(saves.map((s) => s.campaignId)).toEqual(["camp-4", "camp-3", "camp-2"]);
    const prunedObjs = await testEnv.SAVES.list({ prefix: `saves/${user.account.id}/camp-1/` });
    expect(prunedObjs.objects).toHaveLength(0);
  });

  it("locks out a code after 5 wrong attempts and enforces hourly rate limits", async () => {
    testEnv.MAX_CODES_PER_EMAIL_PER_HOUR = "2";
    const req1 = await SELF.fetch("https://accounts.playlegatum.com/v1/auth/request-code", {
      method: "POST",
      headers: { Origin: ORIGIN, "Content-Type": "application/json", "CF-Connecting-IP": "198.51.100.5" },
      body: JSON.stringify({ email: "lockout@example.com" }),
    });
    expect(req1.status).toBe(200);
    const { dev_code } = (await req1.json()) as { dev_code: string };
    const badCode = dev_code === "123456" ? "654321" : "123456";

    for (let i = 0; i < 5; i++) {
      const attempt = await SELF.fetch("https://accounts.playlegatum.com/v1/auth/verify-code", {
        method: "POST",
        headers: { Origin: ORIGIN, "Content-Type": "application/json" },
        body: JSON.stringify({ email: "lockout@example.com", code: badCode }),
      });
      expect(attempt.status).toBe(401);
    }

    // Even the real code no longer works after 5 wrong tries.
    const late = await SELF.fetch("https://accounts.playlegatum.com/v1/auth/verify-code", {
      method: "POST",
      headers: { Origin: ORIGIN, "Content-Type": "application/json" },
      body: JSON.stringify({ email: "lockout@example.com", code: dev_code }),
    });
    expect(late.status).toBe(401);

    // 2nd code request allowed, 3rd rate-limited with 429.
    const req2 = await SELF.fetch("https://accounts.playlegatum.com/v1/auth/request-code", {
      method: "POST",
      headers: { Origin: ORIGIN, "Content-Type": "application/json", "CF-Connecting-IP": "198.51.100.5" },
      body: JSON.stringify({ email: "lockout@example.com" }),
    });
    expect(req2.status).toBe(200);

    const req3 = await SELF.fetch("https://accounts.playlegatum.com/v1/auth/request-code", {
      method: "POST",
      headers: { Origin: ORIGIN, "Content-Type": "application/json", "CF-Connecting-IP": "198.51.100.5" },
      body: JSON.stringify({ email: "lockout@example.com" }),
    });
    expect(req3.status).toBe(429);
    expect(req3.headers.get("Retry-After")).toBeTruthy();
  });

  it("rejects invalid save payloads and invalid campaign ids", async () => {
    const user = await signIn("validate@example.com");
    const badId = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/bad..id!", {
      method: "PUT",
      headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}`, "Content-Type": "application/json" },
      body: makeSaveJson(1),
    });
    expect(badId.status).toBe(400);

    const badPayload = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-ok", {
      method: "PUT",
      headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}`, "Content-Type": "application/json" },
      body: JSON.stringify({ hello: "world" }),
    });
    expect(badPayload.status).toBe(400);
  });

  it("handles two concurrent writers starting from the same revision so the newer turn wins cleanly", async () => {
    const user = await signIn("race@example.com");
    const put = (turn: number, savedAt: string) =>
      SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-race", {
        method: "PUT",
        headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}`, "Content-Type": "application/json" },
        body: makeSaveJson(turn, savedAt),
      });

    expect((await put(1, "2026-12-13T12:01:00.000Z")).status).toBe(200);

    // Fire Turn 2 and Turn 3 concurrently from revision 1; Turn 3 must win (not lose with a false 409).
    const [r2, r3] = await Promise.all([
      put(2, "2026-12-13T12:02:00.000Z"),
      put(3, "2026-12-13T12:03:00.000Z"),
    ]);
    expect(r3.status).toBe(200);
    expect([200, 409]).toContain(r2.status);

    const latest = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-race", {
      headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}` },
    });
    expect(JSON.parse(await latest.text()).turn).toBe(3);
    const objs = await testEnv.SAVES.list({ prefix: `saves/${user.account.id}/camp-race/` });
    expect(objs.objects).toHaveLength(1);
  });

  it("durably records R2 prefix cleanup in pending_r2_deletes and drains it on retry", async () => {
    const user = await signIn("drain@example.com");
    await testEnv.SAVES.put(`saves/${user.account.id}/camp-1/blob.json.gz`, await gzipBytes(makeSaveJson(4)));
    // Simulate a leftover pending_r2_deletes row from a transient R2 failure during DELETE /v1/account.
    await testEnv.DB.prepare("INSERT INTO pending_r2_deletes (prefix, created_at) VALUES (?, ?)")
      .bind(`saves/${user.account.id}/`, Date.now())
      .run();

    // Calling an authenticated endpoint (or /health) drains both prefix and exact-key pending_r2_deletes automatically.
    const exactKey = `saves/${user.account.id}/camp-2/single.json.gz`;
    await testEnv.SAVES.put(exactKey, await gzipBytes(makeSaveJson(5)));
    await testEnv.DB.prepare("INSERT INTO pending_r2_deletes (prefix, created_at) VALUES (?, ?)")
      .bind(exactKey, Date.now())
      .run();

    const listResp = await SELF.fetch("https://accounts.playlegatum.com/v1/saves", {
      headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}` },
    });
    expect(listResp.status).toBe(200);

    const objs = await testEnv.SAVES.list({ prefix: `saves/${user.account.id}/` });
    expect(objs.objects).toHaveLength(0);
    const pending = await testEnv.DB.prepare("SELECT COUNT(*) AS count FROM pending_r2_deletes").first<{ count: number }>();
    expect(pending?.count).toBe(0);
  });

  it("rejects silent lower-turn rollback on matching base revision and rejects obsolete base after remote rewind", async () => {
    const user = await signIn("lineage@example.com");

    // Case 1: Save turn 10 at 12:10 (rev 1), then PUT turn 7 at 12:17 on base 1 without rewind -> 409 stale.
    const r10 = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-silent", {
      method: "PUT",
      headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}`, "Content-Type": "application/json" },
      body: makeSaveJson(10, "2026-12-13T12:10:00.000Z"),
    });
    expect(r10.status).toBe(200);

    const r7Silent = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-silent", {
      method: "PUT",
      headers: {
        Origin: ORIGIN,
        Authorization: `Bearer ${user.token}`,
        "Content-Type": "application/json",
        "X-Save-Base-Revision": "1",
      },
      body: makeSaveJson(7, "2026-12-13T12:17:00.000Z"),
    });
    expect(r7Silent.status).toBe(409);
    expect(((await r7Silent.json()) as { reason?: string }).reason).toBe("stale");

    // Case 2: Save turn 10 at 12:10 (rev 1), explicitly rewind to turn 5 at 12:12 on base 1 (rev 2),
    // then PUT turn 11 at 12:17 on obsolete base 1 -> 409 conflict, preserving turn 5.
    expect(
      (
        await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-rewind-race", {
          method: "PUT",
          headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}`, "Content-Type": "application/json" },
          body: makeSaveJson(10, "2026-12-13T12:10:00.000Z"),
        })
      ).status,
    ).toBe(200);

    expect(
      (
        await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-rewind-race", {
          method: "PUT",
          headers: {
            Origin: ORIGIN,
            Authorization: `Bearer ${user.token}`,
            "Content-Type": "application/json",
            "X-Save-Rewind": "1",
            "X-Save-Base-Revision": "1",
          },
          body: makeSaveJson(5, "2026-12-13T12:12:00.000Z"),
        })
      ).status,
    ).toBe(200);

    const r11Obsolete = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-rewind-race", {
      method: "PUT",
      headers: {
        Origin: ORIGIN,
        Authorization: `Bearer ${user.token}`,
        "Content-Type": "application/json",
        "X-Save-Base-Revision": "1",
      },
      body: makeSaveJson(11, "2026-12-13T12:17:00.000Z"),
    });
    expect(r11Obsolete.status).toBe(409);
    expect(((await r11Obsolete.json()) as { reason?: string }).reason).toBe("conflict");

    const preserved = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-rewind-race", {
      headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}` },
    });
    expect(JSON.parse(await preserved.text()).turn).toBe(5);
  });

  it("handles concurrent PUT and DELETE safely without leaving dangling rows or orphaned blobs", async () => {
    const user = await signIn("delrace@example.com");
    expect(
      (
        await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-dr", {
          method: "PUT",
          headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}`, "Content-Type": "application/json" },
          body: makeSaveJson(1, "2026-12-13T12:01:00.000Z"),
        })
      ).status,
    ).toBe(200);

    const [delResp, putResp] = await Promise.all([
      SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-dr", {
        method: "DELETE",
        headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}` },
      }),
      SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-dr", {
        method: "PUT",
        headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}`, "Content-Type": "application/json" },
        body: makeSaveJson(2, "2026-12-13T12:02:00.000Z"),
      }),
    ]);
    expect([200, 409]).toContain(delResp.status);
    expect(putResp.status).toBe(200);

    // Whatever won, D1 and R2 stay consistent: either 0 rows & 0 blobs, or 1 readable row & 1 blob.
    const listResp = await SELF.fetch("https://accounts.playlegatum.com/v1/saves", {
      headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}` },
    });
    const { saves } = (await listResp.json()) as { saves: Array<{ campaignId: string }> };
    const objs = await testEnv.SAVES.list({ prefix: `saves/${user.account.id}/camp-dr/` });
    expect(objs.objects).toHaveLength(saves.length);
  });

  describe("a save deleted on one device (#2441)", () => {
    const put = (token: string, campaign: string, turn: number, base?: number) =>
      SELF.fetch(`https://accounts.playlegatum.com/v1/saves/${campaign}`, {
        method: "PUT",
        headers: {
          Origin: ORIGIN,
          Authorization: `Bearer ${token}`,
          "Content-Type": "application/json",
          ...(base === undefined ? {} : { "X-Save-Base-Revision": String(base) }),
        },
        body: makeSaveJson(turn, `2026-12-13T12:${String(turn).padStart(2, "0")}:00.000Z`),
      });
    const remove = (token: string, campaign: string) =>
      SELF.fetch(`https://accounts.playlegatum.com/v1/saves/${campaign}`, {
        method: "DELETE",
        headers: { Origin: ORIGIN, Authorization: `Bearer ${token}` },
      });
    const listed = async (token: string) => {
      const resp = await SELF.fetch("https://accounts.playlegatum.com/v1/saves", {
        headers: { Origin: ORIGIN, Authorization: `Bearer ${token}` },
      });
      return ((await resp.json()) as { saves: Array<{ campaignId: string }> }).saves.map((s) => s.campaignId);
    };

    it("stays deleted when another device uploads its next turn, and leaves no blob", async () => {
      const user = await signIn("elsewhere@example.com");
      const other = await signIn("bystander@example.com");
      expect((await put(user.token, "camp-x", 1)).status).toBe(200);
      expect((await remove(user.token, "camp-x")).status).toBe(200);

      const refused = await put(user.token, "camp-x", 2, 1);
      expect(refused.status).toBe(409);
      expect(((await refused.json()) as { reason: string }).reason).toBe("deleted");
      expect(await listed(user.token)).toEqual([]);
      expect((await testEnv.SAVES.list({ prefix: `saves/${user.account.id}/` })).objects).toHaveLength(0);

      // The marker belongs to one account.
      expect((await put(other.token, "camp-x", 2, 1)).status).toBe(200);
    });

    it("can be synced again without a base revision, and later turns then upload", async () => {
      const user = await signIn("again@example.com");
      await put(user.token, "camp-x", 1);
      await remove(user.token, "camp-x");
      expect((await put(user.token, "camp-x", 2)).status).toBe(200);
      expect((await put(user.token, "camp-x", 3, 1)).status).toBe(200);
      expect(await listed(user.token)).toEqual(["camp-x"]);
      const markers = await testEnv.DB.prepare("SELECT COUNT(*) AS n FROM deleted_saves").first<{ n: number }>();
      expect(markers?.n).toBe(0);
    });

    it("lets a game the server pruned upload again", async () => {
      testEnv.MAX_CLOUD_SAVES = "1";
      const user = await signIn("pruned@example.com");
      await put(user.token, "camp-old", 1);
      await new Promise((r) => setTimeout(r, 5));
      await put(user.token, "camp-new", 2);
      expect(await listed(user.token)).toEqual(["camp-new"]);
      await new Promise((r) => setTimeout(r, 5));
      expect((await put(user.token, "camp-old", 3, 1)).status).toBe(200);
      expect(await listed(user.token)).toEqual(["camp-old"]);
    });

    it("forgets the delete after 90 days, and with the account", async () => {
      const user = await signIn("forget@example.com");
      const count = async () =>
        (await testEnv.DB.prepare("SELECT COUNT(*) AS n FROM deleted_saves").first<{ n: number }>())?.n;
      await put(user.token, "camp-x", 1);
      await remove(user.token, "camp-x");
      await testEnv.DB.prepare("UPDATE deleted_saves SET deleted_at = ?")
        .bind(Date.now() - 91 * 24 * 60 * 60 * 1000)
        .run();
      expect((await put(user.token, "camp-x", 2, 1)).status).toBe(200);

      // Deleting any save clears expired markers; deleting the account clears its own.
      await testEnv.DB.prepare("INSERT INTO deleted_saves VALUES (?, 'camp-stale', 1)").bind(user.account.id).run();
      await remove(user.token, "camp-x");
      expect(await count()).toBe(1);
      await SELF.fetch("https://accounts.playlegatum.com/v1/account", {
        method: "DELETE",
        headers: { Origin: ORIGIN, Authorization: `Bearer ${user.token}` },
      });
      expect(await count()).toBe(0);
    });
  });

  it("reconciles exact replay after a lost acknowledgement and allows turn 12 on the recovered base", async () => {
    const user = await signIn("replay@example.com");
    const put = (body: string, baseRev?: number) =>
      SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-rep", {
        method: "PUT",
        headers: {
          Origin: ORIGIN,
          Authorization: `Bearer ${user.token}`,
          "Content-Type": "application/json",
          ...(baseRev !== undefined ? { "X-Save-Base-Revision": String(baseRev) } : {}),
        },
        body,
      });

    const t10 = makeSaveJson(10, "2026-12-13T12:10:00.000Z");
    const t11 = makeSaveJson(11, "2026-12-13T12:11:00.000Z");
    const t11Divergent = makeSaveJson(11, "2026-12-13T12:11:30.000Z", 148, ["Other"]);
    const t12 = makeSaveJson(12, "2026-12-13T12:12:00.000Z");

    const r10 = await put(t10);
    expect(r10.status).toBe(200);
    expect(((await r10.json()) as { save: { revision: number } }).save.revision).toBe(1);

    // Turn 11 commits as revision 2 (simulate client losing the 200 response).
    const r11First = await put(t11, 1);
    expect(r11First.status).toBe(200);
    expect(((await r11First.json()) as { save: { revision: number } }).save.revision).toBe(2);

    // Identical retry on base 1 returns 200 with committed revision 2 and leaves only 1 R2 blob.
    const r11Retry = await put(t11, 1);
    expect(r11Retry.status).toBe(200);
    const recoveredRev = ((await r11Retry.json()) as { save: { revision: number } }).save.revision;
    expect(recoveredRev).toBe(2);
    const objs = await testEnv.SAVES.list({ prefix: `saves/${user.account.id}/camp-rep/` });
    expect(objs.objects).toHaveLength(1);

    // Divergent turn 11 on stale base 1 is still rejected with 409 conflict.
    const r11Div = await put(t11Divergent, 1);
    expect(r11Div.status).toBe(409);
    expect(((await r11Div.json()) as { reason?: string }).reason).toBe("conflict");

    // Turn 12 succeeds using the recovered revision 2.
    const r12 = await put(t12, recoveredRev);
    expect(r12.status).toBe(200);
    expect(((await r12.json()) as { save: { revision: number } }).save.revision).toBe(3);

    // Evicted-predecessor digest verification: on a fresh campaign, commit turn 10 (rev 1) -> turn 11 (rev 2, lost ack),
    // then submit turn 22 on base 1 with X-Save-Predecessor-Hash = SHA-256(t11) -> 200 (rev 3),
    // while a wrong predecessor hash -> 409 conflict.
    const putEvict = (body: string, baseRev?: number, predHash?: string) =>
      SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-evict", {
        method: "PUT",
        headers: {
          Origin: ORIGIN,
          Authorization: `Bearer ${user.token}`,
          "Content-Type": "application/json",
          ...(baseRev !== undefined ? { "X-Save-Base-Revision": String(baseRev) } : {}),
          ...(predHash ? { "X-Save-Predecessor-Hash": predHash } : {}),
        },
        body,
      });
    expect((await putEvict(t10)).status).toBe(200);
    const rEv11 = await putEvict(t11, 1);
    expect(rEv11.status).toBe(200);
    const t11Hash = ((await rEv11.json()) as { save: { contentHash: string } }).save.contentHash;
    expect(t11Hash).toMatch(/^[0-9a-f]{64}$/);

    const t22 = makeSaveJson(22, "2026-12-13T12:22:00.000Z");
    const wrongHashResp = await putEvict(t22, 1, "0".repeat(64));
    expect(wrongHashResp.status).toBe(409);

    const matchingHashResp = await putEvict(t22, 1, t11Hash);
    expect(matchingHashResp.status).toBe(200);
    expect(((await matchingHashResp.json()) as { save: { revision: number } }).save.revision).toBe(3);

    // Repeating the exact evicted-predecessor recovery request after a lost 200 returns 200 with unchanged revision 3.
    const replayEvict = await putEvict(t22, 1, t11Hash);
    expect(replayEvict.status).toBe(200);
    expect(((await replayEvict.json()) as { save: { revision: number } }).save.revision).toBe(3);

    // Repeating with a wrong predecessor proof or divergent payload is still rejected with 409.
    expect((await putEvict(t22, 1, "0".repeat(64))).status).toBe(409);
    expect((await putEvict(makeSaveJson(22, "2026-12-13T12:22:30.000Z", 148, ["Divergent"]), 1, t11Hash)).status).toBe(409);
  });
});
