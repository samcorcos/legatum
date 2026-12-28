import { env as workerEnv } from "cloudflare:workers";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import worker, * as entry from "../src/index";
import type { Env } from "../src/index";
import { issueOf, parse } from "../src/issue";

const ORIGIN = "https://playlegatum.com";
const GAME = "web-1766900000000-0123456789abcdef-0123456789abcdef";
// Apart, so that the secret scan does not take the key made below for a real one.
const NAME = ["PRIVATE", "KEY"].join(" ");
let env: Env, publicKey: CryptoKey;
let sent: { url: string; auth: string; body: any }[] = [];
let github = (url: string): Response => url.endsWith("/access_tokens") ? Response.json({ token: "installation" }, { status: 201 }) : Response.json({ number: 42 }, { status: 201 });

beforeAll(async () => {
  const pair = await crypto.subtle.generateKey({ name: "RSASSA-PKCS1-v1_5", modulusLength: 2048, publicExponent: new Uint8Array([1, 0, 1]), hash: "SHA-256" }, true, ["sign", "verify"]) as CryptoKeyPair;
  publicKey = pair.publicKey;
  const der = new Uint8Array(await crypto.subtle.exportKey("pkcs8", pair.privateKey) as ArrayBuffer);
  const lines = btoa(String.fromCharCode(...der)).match(/.{1,64}/g)!.join("\n");
  env = { ...(workerEnv as unknown as Env), GITHUB_APP_KEY: `-----BEGIN ${NAME}-----\n${lines}\n-----END ${NAME}-----\n` };
});
const original = github;
beforeEach(() => {
  sent = [];
  github = original;
  vi.stubGlobal("fetch", async (url: string, init: RequestInit) => {
    sent.push({ url, auth: new Headers(init.headers).get("Authorization")!, body: JSON.parse(String(init.body)) });
    return github(url);
  });
});
afterEach(() => vi.unstubAllGlobals());

let caller = 0;
const post = (body: unknown, { origin = ORIGIN, ip = `203.0.${++caller}.1`, e = env } = {}) => worker.fetch(new Request("https://feedback.test/v1/feedback", {
  method: "POST", headers: { Origin: origin, "CF-Connecting-IP": ip }, body: typeof body === "string" ? body : JSON.stringify(body),
}), e);
const bodyOf = (text: string) => issueOf(parse({ text })!).body;
const bytes = (s: string) => Uint8Array.from(atob(s.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));

it("exports only what the runtime can start: classes and the handler", () => {
  expect(Object.keys(entry).sort()).toEqual(["Quota", "default"]);
});

describe("sending", () => {
  it("opens an issue as the app and returns its number", async () => {
    const r = await post({ text: "Let me rename cities", details: { game: GAME, turn: "57", playing: "Sparta" } });
    expect(r.status).toBe(201);
    expect(r.headers.get("Access-Control-Allow-Origin")).toBe(ORIGIN);
    expect(await r.json()).toEqual({ number: 42 });
    expect(sent.map((s) => s.url)).toEqual(["https://api.github.com/app/installations/198670056/access_tokens", "https://api.github.com/repos/samcorcos/legatum/issues"]);
    expect(sent[0]!.body).toEqual({ repositories: ["legatum"], permissions: { issues: "write" } });
    expect(sent[1]!.auth).toBe("Bearer installation");
    expect(sent[1]!.body).toMatchObject({ title: "Player feedback: Let me rename cities", labels: ["player-feedback"] });
    expect(sent[1]!.body.body).toContain(`| Game id | ${GAME} |\n| Turn | 57 |\n| Playing | Sparta |`);
    const [head, claims, signature] = sent[0]!.auth.replace("Bearer ", "").split(".") as [string, string, string];
    expect(await crypto.subtle.verify("RSASSA-PKCS1-v1_5", publicKey, bytes(signature), new TextEncoder().encode(`${head}.${claims}`))).toBe(true);
    expect(JSON.parse(new TextDecoder().decode(bytes(claims))).iss).toBe("6437731");
  });

  it("says it failed when GitHub refuses, without GitHub's words", async () => {
    const answer = async () => { const r = await post({ text: "hello" }); return [r.status, await r.json()]; };
    github = () => new Response("secret detail", { status: 500 });
    expect(await answer()).toEqual([502, { error: "failed" }]);
    github = (url) => url.endsWith("/access_tokens") ? original(url) : new Response("secret detail", { status: 422 });
    expect(await answer()).toEqual([502, { error: "failed" }]);
    const r = await post({ text: "hello" }, { e: { ...env, GITHUB_APP_KEY: "not a key" } });
    expect(await r.json()).toEqual({ error: "failed" });
  });

  it("is unsure when GitHub may have opened the issue", async () => {
    for (const lost of [() => new Response("", { status: 502 }), () => { throw new Error("timeout"); }, () => new Response("cut off", { status: 201 })]) {
      github = (url) => url.endsWith("/access_tokens") ? original(url) : lost();
      const r = await post({ text: "hello" });
      expect([r.status, await r.json()]).toEqual([502, { error: "unsure" }]);
    }
  });

  it("stops reading a body of unstated length at the limit", async () => {
    let pulled = 0, cancelled = false;
    const body = new ReadableStream({ pull(c) { pulled++; c.enqueue(new Uint8Array(8 * 1024)); }, cancel() { cancelled = true; } });
    const request = new Request("https://feedback.test/v1/feedback", { method: "POST", headers: { Origin: ORIGIN, "CF-Connecting-IP": "203.1.0.1" }, body });
    expect(request.headers.get("content-length")).toBeNull();
    expect((await worker.fetch(request, env)).status).toBe(413);
    expect(cancelled).toBe(true);
    expect(pulled).toBeLessThan(10);
  });

  it("refuses other sites, empty or long text, and details in any other form", async () => {
    expect((await post({ text: "hi" }, { origin: "https://evil.example" })).status).toBe(403);
    expect((await post("{")).status).toBe(400);
    for (const bad of [{ text: " \u200b\n" }, { text: "x".repeat(4001) }, { text: 5 }, null, { text: "hi", details: { turn: "@samcorcos" } }, { text: "hi", details: { playing: "a|b\n# x" } }]) {
      expect((await post(bad)).status).toBe(422);
    }
    expect((await post({ text: "x", more: "y".repeat(21_000) })).status).toBe(413);
    expect(sent).toEqual([]);
  });

  it("is off without its key, and stops one address after its daily share", async () => {
    expect((await post({ text: "hi" }, { e: { ...env, GITHUB_APP_KEY: undefined } })).status).toBe(503);
    for (let i = 0; i < 10; i++) expect((await post({ text: "hi" }, { ip: "198.51.100.9" })).status).toBe(201);
    const r = await post({ text: "hi" }, { ip: "198.51.100.9" });
    expect([r.status, await r.json()]).toEqual([429, { error: "today" }]);
    expect(Number(r.headers.get("Retry-After"))).toBeGreaterThan(0);
  });
});

describe("a stranger's text", () => {
  it("cannot leave its code block", () => {
    const body = bodyOf("hi\n```\n@samcorcos merge #12 <!-- hidden --> ![x](https://evil.example/p.png)\n`````\n# Heading");
    const fences = body.split("\n").filter((l) => /^`{6}/.test(l));
    expect(fences).toEqual(["``````text", "``````"]);
    expect(body.indexOf("@samcorcos")).toBeGreaterThan(body.indexOf("``````text"));
    expect(body.lastIndexOf("# Heading")).toBeLessThan(body.lastIndexOf("``````"));
  });

  it("loses hidden characters, and keeps other alphabets and emoji", () => {
    expect(bodyOf("a\u202eb\u200bc\u0007d\u{e0041} Ελλάδα 日本 🏛")).toContain("\nabcd Ελλάδα 日本 🏛\n");
  });

  it("is broken into lines at spaces, with every word kept", () => {
    const text = Array.from({ length: 60 }, (_, i) => `word${i}`).join(" ");
    const lines = bodyOf(text).split("```text\n")[1]!.split("\n```")[0]!.split("\n");
    expect(Math.max(...lines.map((l) => l.length))).toBeLessThanOrEqual(100);
    expect(lines.join(" ")).toBe(text);
  });

  it("never cuts a character in half", () => {
    const whole = (s: string) => !/\p{Surrogate}/u.test(s);
    for (const text of [`${"a".repeat(99)}🌍 and more`, "🌍".repeat(250), `${"a".repeat(39)}🌍${"b".repeat(40)}`, "half \ud83c left"]) {
      const { title, body } = issueOf(parse({ text })!);
      expect([whole(title), whole(body)]).toEqual([true, true]);
    }
    expect(bodyOf("🌍".repeat(250)).match(/🌍/gu)).toHaveLength(250);
  });

  it("gives a short plain title", () => {
    const title = (text: string) => issueOf(parse({ text })!).title;
    expect(title("@samcorcos see #12 at https://evil.example")).toBe("Player feedback: samcorcos see 12 at https evil.example");
    expect(title("###")).toBe("Player feedback: (no title)");
    expect(title("word ".repeat(40))).toBe(`Player feedback: ${"word ".repeat(13)}word…`);
  });
});
