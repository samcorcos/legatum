import { env as workerEnv } from "cloudflare:workers";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import worker, { RULES, type Env } from "../src/index";
import { MODEL, check, type Reply } from "../src/model";
import { SECTIONS, SYSTEM } from "../src/prompt";

const env = { ...(workerEnv as unknown as Env), ANTHROPIC_API_KEY: "test-key" };
const ORIGIN = "https://playlegatum.com";
const facts = [
  { id: "siege", question: "What units are good for attacking cities?", text: "Land units with Siege. It uses 1 Iron and the unit’s turn.", can_show: true },
  { id: "gold", question: "How do I get more Gold?", text: "You have 1,240 Gold.", can_show: false },
];
const good: Reply = { answer: "Units with Siege. It uses 1 Iron.", sources: ["siege"], show: "siege", next: ["gold", "made-up"] };

let sent: { url: string; body: any }[] = [];
const model = (reply: unknown, stop_reason = "end_turn") => vi.stubGlobal("fetch", async (url: any, init: any) => {
  const request = new Request(url, init);
  sent.push({ url: request.url, body: await request.json() });
  return Response.json({ id: "m", type: "message", role: "assistant", model: MODEL, stop_reason, stop_sequence: null,
    content: [{ type: "text", text: typeof reply === "string" ? reply : JSON.stringify(reply) }], usage: { input_tokens: 1, output_tokens: 1 } });
});
let caller = 0;
const post = (body: unknown, { origin = ORIGIN, ip = `203.0.${++caller}.1`, e = env as Env } = {}) => worker.fetch(new Request("https://ask.test/v1/ask", {
  method: "POST", headers: { Origin: origin, "CF-Connecting-IP": ip }, body: typeof body === "string" ? body : JSON.stringify({ rules: RULES, ...(body as object) }),
}), e);

beforeEach(() => { sent = []; model(good); });
afterEach(() => vi.unstubAllGlobals());

describe("asking", () => {
  it("answers from the facts and keeps only ids the game sent", async () => {
    const r = await post({ question: "what is good against cities", facts });
    expect(r.status).toBe(200);
    expect(r.headers.get("Access-Control-Allow-Origin")).toBe(ORIGIN);
    expect(await r.json()).toEqual({ answer: good.answer, show: "siege", next: ["gold"] });
    expect(sent[0]!.url).toContain("api.anthropic.com");
    expect(sent[0]!.body).toMatchObject({ model: MODEL, system: [{ text: SYSTEM, cache_control: { type: "ephemeral" } }] });
  });

  it("passes on that it does not know", async () => {
    model({ answer: null, sources: [], show: null, next: ["siege"] });
    expect(await (await post({ question: "who was napoleon", facts })).json()).toEqual({ answer: null, show: null, next: ["siege"] });
  });

  it("sends no answer when the model fails, refuses or breaks its format", async () => {
    model(good, "refusal");
    expect((await post({ question: "q", facts })).status).toBe(502);
    model("{");
    expect((await post({ question: "q", facts })).status).toBe(502);
    vi.stubGlobal("fetch", async () => new Response("no", { status: 500 }));
    const r = await post({ question: "secret words", facts });
    expect(r.status).toBe(502);
    expect(await r.text()).not.toContain("secret");
  });

  it("asks nothing without a key, from another page, or for a body the game would not send", async () => {
    expect((await post({ question: "q", facts }, { e: { ...env, ANTHROPIC_API_KEY: undefined } })).status).toBe(503);
    expect((await post({ question: "q", facts }, { origin: "https://evil.example" })).status).toBe(403);
    expect((await post("{")).status).toBe(400);
    expect((await post("x".repeat(20_000))).status).toBe(413);
    for (const body of [{ question: "", facts }, { question: "x".repeat(201), facts }, { question: "q", facts: [] },
      { question: "q", facts, seed: 7 }, { question: "q", facts: [{ ...facts[0], owner: 3 }] }]) expect((await post(body)).status).toBe(422);
    expect(sent).toEqual([]);
  });

  it("asks nothing and counts nothing for a game on other rules than its Guide", async () => {
    const e = { ...env, MAX_QUESTIONS_PER_DAY: "1000" }, ip = "198.51.100.99";
    for (let i = 0; i < 41; i++) expect((await post({ rules: i ? RULES - 1 : undefined, question: "q", facts }, { ip, e })).status).toBe(409);
    expect(sent).toEqual([]);
    expect((await post({ question: "q", facts }, { ip, e })).status).toBe(200);
  });

  it("stops at the day's limits, for one address and for everyone", async () => {
    for (let i = 0; i < 40; i++) expect((await post({ question: "q", facts }, { ip: "198.51.100.7" })).status).toBe(200);
    const r = await post({ question: "q", facts }, { ip: "198.51.100.7" });
    expect(r.status).toBe(429);
    expect(Number(r.headers.get("Retry-After"))).toBeGreaterThan(0);
    expect((await post({ question: "q", facts }, { e: { ...env, MAX_QUESTIONS_PER_DAY: "1" } })).status).toBe(429);
    expect(sent).toHaveLength(40);
  });
});

describe("the check on a reply", () => {
  it.each([
    ["a number its sources do not hold", { answer: "It uses 977 Iron." }],
    ["a number its sources do not hold", { answer: "You have 1,250 Gold." }],
    ["unknown source", { sources: ["siege", "nope"] }],
    ["unknown source", { sources: [] }],
    ["unknown place", { show: "gold" }],
    ["not plain text", { answer: "See https://example.com" }],
    ["not plain text", { answer: "<b>Siege</b>" }],
    ["not plain text", { answer: "**Siege**" }],
    ["too long", { answer: "Siege ".repeat(200) }],
  ])("refuses %s", (why, change) => expect(check({ ...good, ...change }, facts)).toBe(why));

  it("accepts a number from the game's facts when only the Guide is cited", () => {
    const n = /\b\d+\b/.exec(facts.map((f) => f.text).join(" "))?.[0];
    expect(n).toBeTruthy();
    expect(check({ ...good, answer: `It is ${n}.`, sources: [SECTIONS[0]!.id] }, facts)).toMatchObject({ answer: `It is ${n}.` });
  });

  it("accepts a number from a cited part of the Guide", () => {
    const s = SECTIONS.find((x) => /\b\d+\b/.test(x.text))!;
    const n = /\b\d+\b/.exec(s.text)![0];
    expect(check({ ...good, answer: `It is ${n}.`, sources: [s.id] }, facts)).toMatchObject({ answer: `It is ${n}.` });
  });
});

it("keeps the Guide inside the low price band, without credits or another app's screens", () => {
  expect(SYSTEM.length).toBeLessThan(200_000);
  expect(SYSTEM).toContain("Siege");
  expect(SYSTEM).not.toMatch(/Classic screens|CC BY/);
});
