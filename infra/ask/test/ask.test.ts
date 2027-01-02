import { env as workerEnv } from "cloudflare:workers";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import guide from "../../../app/public/guide/phone.json";
import { REPO, SITE } from "../src/guide";
import worker, { type Env } from "../src/index";
import { MODEL, check as checkWith, type Ask, type Reply } from "../src/model";
import { sectionsOf, systemFor } from "../src/prompt";
import { right, set } from "./questionSet";

const env = { ...(workerEnv as unknown as Env), ANTHROPIC_API_KEY: "test-key" };
const SECTIONS = sectionsOf(guide), SYSTEM = systemFor(SECTIONS), RULES = 183;
const check = (reply: Reply, facts: Ask["facts"]) => checkWith(reply, facts, SECTIONS);
const ORIGIN = "https://playlegatum.com";
const facts = [
  { id: "siege", question: "What units are good for attacking cities?", text: "Land units with Siege. It uses 1 Iron and the unit’s turn.", can_show: true },
  { id: "gold", question: "How do I get more Gold?", text: "You have 1,240 Gold.", can_show: false },
];
const good: Reply = { answer: "Units with Siege. It uses 1 Iron.", sources: ["siege"], show: "siege", next: ["gold", "made-up"] };

let sent: { url: string; body: any }[] = [];
// The live site and repository: the builds `versions.json` names (one snapshot per read; the last one stays), every file read, and optional commit Guides.
let builds: { id: string; rules: number; commit?: string }[][] = [], read: string[] = [], file: unknown = guide, commits: Record<string, unknown> = {};
const claude = (answer: (request: Request) => Promise<Response>) => vi.stubGlobal("fetch", async (url: any, init: any) => {
  const request = new Request(url, init);
  if (request.url.startsWith(SITE)) {
    const path = request.url.slice(SITE.length + 1);
    read.push(path);
    if (path === "versions.json") return Response.json({ builds: builds.length > 1 ? builds.shift() : builds[0] });
    return Response.json(file);
  }
  if (request.url.startsWith(REPO)) {
    const path = request.url.slice(REPO.length + 1);
    read.push(`repo:${path}`);
    const m = /^([0-9a-f]+)\/app\/public\/guide\/phone\.json$/.exec(path);
    const entry = m?.[1] ? commits[m[1]] : undefined;
    if (entry instanceof Response) return entry;
    if (entry === undefined) return new Response("not found", { status: 404 });
    return Response.json(entry);
  }
  return answer(request);
});
const model = (reply: unknown, stop_reason = "end_turn") => claude(async (request) => {
  sent.push({ url: request.url, body: await request.json() });
  return Response.json({ id: "m", type: "message", role: "assistant", model: MODEL, stop_reason, stop_sequence: null,
    content: [{ type: "text", text: typeof reply === "string" ? reply : JSON.stringify(reply) }], usage: { input_tokens: 1, output_tokens: 1 } });
});
let caller = 0;
const post = (body: unknown, { origin = ORIGIN, ip = `203.0.${++caller}.1`, e = env as Env } = {}) => worker.fetch(new Request("https://ask.test/v1/ask", {
  method: "POST", headers: { Origin: origin, "CF-Connecting-IP": ip }, body: typeof body === "string" ? body : JSON.stringify({ rules: RULES, ...(body as object) }),
}), e);

beforeEach(() => { sent = []; read = []; file = guide; commits = {}; builds = [[{ id: "a", rules: RULES, commit: "aaaa111" }]]; model(good); });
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
    claude(async () => new Response("no", { status: 500 }));
    const r = await post({ question: "secret words", facts });
    expect(r.status).toBe(503);
    expect(await r.text()).not.toContain("secret");
  });

  it.each([
    ["credit", 402, "billing_error", "There is an issue with your billing."],
    ["credit", 429, "rate_limit_error", "You have reached your API usage limits: you will regain access on 2027-01-01."],
    ["credit", 400, "invalid_request_error", "You have reached your specified API usage limits."],
    ["credit", 400, "invalid_request_error", "Your credit balance is too low to access the API."],
    ["key", 401, "authentication_error", "invalid x-api-key"],
    ["busy", 429, "rate_limit_error", "Too many requests."],
    ["busy", 529, "overloaded_error", "Overloaded"],
    ["failed", 400, "invalid_request_error", "messages: bad"],
    ["failed", 404, "not_found_error", "model: claude-haiku"],
  ])("says %s for a %i %s", async (error, status, type, message) => {
    claude(async () => Response.json({ type: "error", error: { type, message } }, { status }));
    const r = await post({ question: "secret words", facts });
    expect(r.status).toBe(error === "failed" ? 502 : 503);
    expect(await r.json()).toEqual({ error });
  });

  it("knows a reached spending limit by its code, whatever the words", async () => {
    claude(async () => Response.json({ type: "error", error: { type: "rate_limit_error", message: "Try later.", details: { error_code: "enforced_spend_limit_reached" } } }, { status: 429 }));
    expect(await (await post({ question: "q", facts })).json()).toEqual({ error: "credit" });
  });

  it("lets Claude cite and offer only ids that exist", async () => {
    await post({ question: "q", facts });
    const { $defs, properties } = sent[0]!.body.output_config.format.schema;
    const ids = (field: string) => { const { items } = properties[field]; return (items.$ref ? $defs[items.$ref.split("/").at(-1)] : items).enum; };
    expect(ids("next")).toEqual(facts.map((f) => f.id));
    expect(ids("sources")).toEqual([...facts, ...SECTIONS].map((f) => f.id));
    expect(new Set(ids("sources")).size).toBe(ids("sources").length);
  });

  it("says busy when Claude can't be reached", async () => {
    claude(async () => { throw new TypeError("network"); });
    expect(await (await post({ question: "q", facts })).json()).toEqual({ error: "busy" });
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

  it("reads the Guide again when the site changes, and only then", async () => {
    const ask = async (rules: number) => (await post({ rules, question: "q", facts })).status;
    builds = [[{ id: "b", rules: RULES + 1 }]];
    file = { chapters: [{ id: "new", label: "New rules", blocks: [{ k: "p", t: "Siege is free." }] }] };
    expect(await ask(RULES + 1)).toBe(200);
    expect(sent[0]!.body.system[0].text).toContain("Siege is free.");
    expect(await ask(RULES)).toBe(409);
    expect(await ask(RULES + 1)).toBe(200);
    expect(read).toEqual(["versions.json", "guide/phone.json", "versions.json", "versions.json", "versions.json"]);
  });

  it("answers kept earlier rules versions from their commit’s exact Guide, and caches it", async () => {
    const ask = async (rules: number) => (await post({ rules, question: "q", facts })).status;
    builds = [[{ id: "new1", rules: RULES + 2, commit: "1111aaa" }, { id: "old1", rules: RULES + 1, commit: "2222bbb" }]];
    file = { chapters: [{ id: "new", label: "Latest", blocks: [{ k: "p", t: "Latest rules text." }] }] };
    commits = { "2222bbb": { chapters: [{ id: "old", label: "Older", blocks: [{ k: "p", t: "Older rules text." }] }] } };
    expect(await ask(RULES + 1)).toBe(200);
    expect(sent[0]!.body.system[0].text).toContain("Older rules text.");
    expect(sent[0]!.body.system[0].text).not.toContain("Latest rules text.");
    expect(await ask(RULES + 1)).toBe(200);
    expect(read).toEqual(["versions.json", "repo:2222bbb/app/public/guide/phone.json", "versions.json"]);
  });

  it("refuses retired, missing-guide, or invalid-commit builds with 409 without using quota, and gives 503 on transient commit fetch errors", async () => {
    const e = { ...env, MAX_QUESTIONS_PER_DAY: "1000" }, ip = "198.51.100.88";
    builds = [[
      { id: "new2", rules: RULES + 4, commit: "3333ccc" },
      { id: "old2", rules: RULES + 3, commit: "4444ddd" },
      { id: "badc", rules: RULES + 2, commit: "../evil" },
    ]];
    // Retired rules version (not listed while other older versions are) gets 409 without spending quota.
    for (let i = 0; i < 41; i++) expect((await post({ rules: RULES - 5, question: "q", facts }, { ip, e })).status).toBe(409);
    // Listed older build whose commit has no Guide (404) or invalid commit hash gets 409, never newer rules.
    expect((await post({ rules: RULES + 3, question: "q", facts }, { ip, e })).status).toBe(409);
    expect((await post({ rules: RULES + 2, question: "q", facts }, { ip, e })).status).toBe(409);
    expect(read).not.toContain("repo:../evil/app/public/guide/phone.json");
    expect(sent).toEqual([]);
    // Transient upstream failure fetching an older commit's Guide returns 503.
    commits = { "4444ddd": new Response("boom", { status: 500 }) };
    const r = await post({ rules: RULES + 3, question: "q", facts }, { ip, e });
    expect([r.status, await r.json()]).toEqual([503, { error: "guide" }]);
    // Quota was untouched by all 409/503 responses above.
    expect((await post({ rules: RULES + 4, question: "q", facts }, { ip, e })).status).toBe(200);
  });

  it("asks and counts nothing when the site changes under it or can't be read", async () => {
    const e = { ...env, MAX_QUESTIONS_PER_DAY: "1000" }, ip = "198.51.100.55";
    builds = [[{ id: "c", rules: RULES }], [{ id: "d", rules: RULES + 1 }]];
    const r = await post({ question: "q", facts }, { ip, e });
    expect([r.status, await r.json()]).toEqual([503, { error: "guide" }]);
    file = { chapters: [] };
    for (let i = 0; i < 41; i++) expect((await post({ rules: RULES + 1, question: "q", facts }, { ip, e })).status).toBe(503);
    expect(sent).toEqual([]);
    file = guide;
    expect((await post({ rules: RULES + 1, question: "q", facts }, { ip, e })).status).toBe(200);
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

  it("takes a number from the game's facts whatever is cited, and one from the Guide only with its section", () => {
    const gold = { ...good, answer: "You have 1,240 Gold." };
    const without = SECTIONS.find((s) => !s.text.includes("1240") && !s.text.includes("1,240"))!;
    expect(check({ ...gold, sources: [without.id] }, facts)).toMatchObject({ answer: gold.answer });
    const inFacts = facts.map((f) => f.text).join(" ");
    const s = SECTIONS.find((x) => (x.text.match(/\b\d+\b/g) ?? []).some((n) => !inFacts.includes(n)))!;
    const n = s.text.match(/\b\d+\b/g)!.find((x) => !inFacts.includes(x))!;
    expect(check({ ...good, answer: `It is ${n}.`, sources: ["siege"] }, facts)).toBe("a number its sources do not hold");
    expect(check({ ...good, answer: `It is ${n}.`, sources: [s.id] }, facts)).toMatchObject({ answer: `It is ${n}.` });
  });

  it("accepts a number from a cited part of the Guide", () => {
    const s = SECTIONS.find((x) => /\b\d+\b/.test(x.text))!;
    const n = /\b\d+\b/.exec(s.text)![0];
    expect(check({ ...good, answer: `It is ${n}.`, sources: [s.id] }, facts)).toMatchObject({ answer: `It is ${n}.` });
  });
});

// Most of the right ones are the model's own words.
describe("the question set tells a rule from its reverse", () => {
  it.each([
    ["is horse good against spears", true, "Mounted units counter ranged units, not spears. Spearmen belong to the melee line, which counters horse, so a horse attacking a Spearman is at a disadvantage."],
    ["is horse good against spears", true, "Mounted units counter ranged units, not spears: the melee line (Spearman, Phalangite, Pikeman) is the counter to horse. Spearmen hold off horse but die to arrows."],
    ["is horse good against spears", false, "Horse counters spears."],
    ["is horse good against spears", false, "Yes, spears counter horse."],
    ["is horse good against spears", false, "Yes. The melee line counters mounted units, so horse beat spears only by its strength."],
    ["are archers good against horses", true, "Archers are ranged, and the rules give mounted units the edge against ranged units, so horses beat Archers in a charge."],
    ["are archers good against horses", true, "Archers are ranged, and the rules say mounted units counter ranged units, so horse are strong against archers."],
    ["are archers good against horses", false, "Archers counter horses."],
    ["are archers good against horses", false, "Yes. Mounted units counter ranged units."],
    ["are archers good against horses", false, "Ranged units beat mounted units."],
    ["can a warrior take a city", true, "Only a melee or horse unit can take a city, and a Warrior is a melee unit. Attack until the city's health reaches 0, then move it in. Archers and other ranged units can't take a city at all."],
    ["can a warrior take a city", true, "Yes, a Warrior can take a city once its health is 0."],
    ["can a warrior take a city", false, "A Warrior cannot take a city because it is melee."],
    ["can a warrior take a city", false, "A Warrior is a melee unit. Melee units can't take cities."],
  ])("%s: %s", (question, ok, answer) => {
    const [, want, wrong] = set.find(([q]) => q === question)!;
    expect(right(answer, want, wrong)).toBe(ok);
  });
});

it("keeps the Guide inside the low price band, without credits or another app's screens", () => {
  expect(SYSTEM.length).toBeLessThan(200_000);
  expect(SYSTEM).toContain("Siege");
  expect(SYSTEM).not.toMatch(/Classic screens|CC BY/);
});
