import { env, SELF } from "cloudflare:test";
import { beforeAll, beforeEach, describe, expect, it } from "vitest";
import schemaSql from "../migrations/0001_init.sql?raw";
import { gzipBytes } from "../src/crypto";
import type { Env } from "../src/index";

const ORIGIN = "https://playlegatum.com";

function makeSaveJson(turn: number, savedAt = "2026-12-13T12:00:00.000Z", rulesVersion = 148): string {
  return JSON.stringify({
    version: 1,
    turn,
    savedAt,
    names: ["Sam"],
    game: JSON.stringify({ save_version: rulesVersion, turn, players: [] }),
  });
}

async function applySchema(db: D1Database): Promise<void> {
  const statements = schemaSql
    .replace(/^--.*$/gm, "")
    .split(";")
    .map((s) => s.trim())
    .filter((s) => s.length > 0);
  for (const stmt of statements) {
    await db.prepare(stmt).run();
  }
}

async function signIn(email: string, ip = "203.0.113.10"): Promise<{ token: string; account: { id: string; email: string } }> {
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
  return (await verifyResp.json()) as { token: string; account: { id: string; email: string } };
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
      testEnv.DB.prepare("DELETE FROM cloud_saves"),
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

  it("uploads, lists, downloads, deletes, and isolates cloud saves per account", async () => {
    const alice = await signIn("alice@example.com");
    const bob = await signIn("bob@example.com");

    const saveText = makeSaveJson(14, "2026-12-13T10:30:00.000Z", 148);
    const gz = await gzipBytes(saveText);

    const putResp = await SELF.fetch("https://accounts.playlegatum.com/v1/saves/camp-1", {
      method: "PUT",
      headers: {
        Origin: ORIGIN,
        Authorization: `Bearer ${alice.token}`,
        "Content-Type": "application/json",
        "Content-Encoding": "gzip",
        "X-Save-Faction": "Rome",
        "X-Save-Label": "Alice",
      },
      body: gz,
    });
    expect(putResp.status).toBe(200);

    const listResp = await SELF.fetch("https://accounts.playlegatum.com/v1/saves", {
      headers: { Origin: ORIGIN, Authorization: `Bearer ${alice.token}` },
    });
    expect(listResp.status).toBe(200);
    const listed = (await listResp.json()) as { saves: Array<{ campaignId: string; turn: number; faction?: string; rulesVersion: number }> };
    expect(listed.saves).toHaveLength(1);
    expect(listed.saves[0]).toMatchObject({
      campaignId: "camp-1",
      turn: 14,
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

    // Delete account wipes R2 objects and revokes session.
    const delResp = await SELF.fetch("https://accounts.playlegatum.com/v1/account", {
      method: "DELETE",
      headers: { Origin: ORIGIN, Authorization: `Bearer ${alice.token}` },
    });
    expect(delResp.status).toBe(200);

    const r2Obj = await testEnv.SAVES.get(`saves/${alice.account.id}/camp-1.json.gz`);
    expect(r2Obj).toBeNull();

    const afterDel = await SELF.fetch("https://accounts.playlegatum.com/v1/account", {
      headers: { Origin: ORIGIN, Authorization: `Bearer ${alice.token}` },
    });
    expect(afterDel.status).toBe(401);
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
    expect(await testEnv.SAVES.get(`saves/${user.account.id}/camp-1.json.gz`)).toBeNull();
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
});
