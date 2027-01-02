/**
 * Legatum's typed questions. The command bar sends `POST /v1/ask` with one question and facts the player can already
 * read in the bar; Claude Haiku answers from those facts and the in-game Guide. The reply is checked before it goes
 * back: known sources only, and no number that its sources do not hold. Anything else is an error, and the page shows
 * its own written answer instead. Questions and answers are never stored or logged.
 */
import { originAllowed } from "../../games/src/index";
import { Quota, capFrom, clientIp } from "../../games/src/quota";
import { guideFor } from "./guide.ts";
import { Ask, askModel, check, troubleOf } from "./model.ts";

export { Quota };

export interface Env {
  QUOTA: DurableObjectNamespace<Quota>;
  ALLOWED_ORIGINS: string;
  MAX_QUESTIONS_PER_DAY?: string;
  /** Secret. Without it every question gets 503, so deleting it is the off switch. */
  ANTHROPIC_API_KEY?: string;
}

const MAX_BODY_BYTES = 16 * 1024;
const QUESTIONS_PER_ADDRESS = 40;
const DEFAULT_QUESTIONS_PER_DAY = 300;

const json = (body: unknown, status = 200, headers: Record<string, string> = {}): Response =>
  new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json", ...headers } });

async function ask(request: Request, env: Env): Promise<Response> {
  if (!env.ANTHROPIC_API_KEY) return json({ error: "off" }, 503);
  if (Number(request.headers.get("content-length") ?? "0") > MAX_BODY_BYTES) return json({ error: "too large" }, 413);
  const bytes = await request.arrayBuffer();
  if (bytes.byteLength > MAX_BODY_BYTES) return json({ error: "too large" }, 413);
  let body: unknown;
  try { body = JSON.parse(new TextDecoder().decode(bytes)); } catch { return json({ error: "body must be JSON" }, 400); }
  const { rules, ...question } = Object(body) as Record<string, unknown>;
  const parsed = Ask.safeParse(question);
  if (!parsed.success) return json({ error: "bad question" }, 422);
  if (typeof rules !== "number" || !Number.isInteger(rules)) return json({ error: "rules" }, 409);
  let sections: Awaited<ReturnType<typeof guideFor>>;
  try { sections = await guideFor(rules); } catch { return json({ error: "guide" }, 503); }
  // Retired or unknown rules versions are no longer among the builds the site serves.
  if (!sections) return json({ error: "rules" }, 409);
  const taken = await env.QUOTA.getByName("quota").take(
    clientIp(request), QUESTIONS_PER_ADDRESS, Date.now(), capFrom(env.MAX_QUESTIONS_PER_DAY, DEFAULT_QUESTIONS_PER_DAY));
  if (!taken.ok) return json({ error: "today", retry_after: taken.retryAfter }, 429, { "Retry-After": String(taken.retryAfter) });
  try {
    const checked = check(await askModel(env.ANTHROPIC_API_KEY, parsed.data, sections), parsed.data.facts, sections);
    return typeof checked === "string" ? json({ error: "answer", why: checked }, 502) : json(checked);
  } catch (e) {
    // Not logged: the SDK's error can hold the request.
    const error = troubleOf(e);
    return json({ error }, error === "failed" ? 502 : 503);
  }
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const origin = request.headers.get("Origin");
    if (!originAllowed(origin, env.ALLOWED_ORIGINS)) return json({ error: "origin not allowed" }, 403);
    const cors = { "Access-Control-Allow-Origin": origin!, Vary: "Origin", "Cache-Control": "no-store" };
    const reply = request.method === "OPTIONS"
      ? new Response(null, { status: 204, headers: { "Access-Control-Allow-Methods": "POST, OPTIONS", "Access-Control-Allow-Headers": "Content-Type", "Access-Control-Max-Age": "86400" } })
      : new URL(request.url).pathname !== "/v1/ask" ? json({ error: "not found" }, 404)
      : request.method !== "POST" ? json({ error: "method not allowed" }, 405)
      : await ask(request, env);
    for (const [k, v] of Object.entries(cors)) reply.headers.set(k, v);
    return reply;
  },
};
