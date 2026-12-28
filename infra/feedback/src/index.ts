/**
 * Send feedback. The game sends `POST /v1/feedback` with what the player wrote and a few details of their game; this
 * posts it as a public issue on samcorcos/legatum, as the GitHub App "Legatum Player Feedback", and returns its number.
 * The feedback itself is not stored or logged here; `Quota` keeps daily counts against salted hashes of addresses.
 */
import { originAllowed } from "../../games/src/index";
import { Quota, capFrom, clientIp } from "../../games/src/quota";
import { Refused, openIssue } from "./github";
import { issueOf, parse } from "./issue";

export { Quota };

export interface Env {
  QUOTA: DurableObjectNamespace<Quota>;
  ALLOWED_ORIGINS: string;
  GITHUB_APP_ID: string;
  GITHUB_INSTALLATION_ID: string;
  MAX_FEEDBACK_PER_DAY?: string;
  /** Secret. Without it all feedback gets 503, so deleting it is the off switch. */
  GITHUB_APP_KEY?: string;
}

// Not exported: the runtime refuses to start a Worker whose entry file exports a plain value.
const MAX_BODY_BYTES = 20 * 1024;
const FEEDBACK_PER_ADDRESS = 10;
const DEFAULT_FEEDBACK_PER_DAY = 100;

const json = (body: unknown, status = 200, headers: Record<string, string> = {}): Response =>
  new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json", ...headers } });

/** The body, or null as soon as it passes the limit: a request need not say how long it is. */
async function bodyText(request: Request): Promise<string | null> {
  if (Number(request.headers.get("content-length") ?? "0") > MAX_BODY_BYTES) return null;
  const decoder = new TextDecoder();
  let size = 0, text = "";
  // Leaving the loop early cancels the rest.
  for await (const chunk of request.body ?? []) {
    size += chunk.byteLength;
    if (size > MAX_BODY_BYTES) return null;
    text += decoder.decode(chunk, { stream: true });
  }
  return text + decoder.decode();
}

async function feedback(request: Request, env: Env): Promise<Response> {
  if (!env.GITHUB_APP_KEY) return json({ error: "off" }, 503);
  const text = await bodyText(request);
  if (text === null) return json({ error: "too large" }, 413);
  let body: unknown;
  try { body = JSON.parse(text); } catch { return json({ error: "body must be JSON" }, 400); }
  const parsed = parse(body);
  if (!parsed) return json({ error: "bad feedback" }, 422);
  const taken = await env.QUOTA.getByName("quota").take(
    clientIp(request), FEEDBACK_PER_ADDRESS, Date.now(), capFrom(env.MAX_FEEDBACK_PER_DAY, DEFAULT_FEEDBACK_PER_DAY));
  if (!taken.ok) return json({ error: "today" }, 429, { "Retry-After": String(taken.retryAfter) });
  try {
    return json({ number: await openIssue({ id: env.GITHUB_APP_ID, installation: env.GITHUB_INSTALLATION_ID, key: env.GITHUB_APP_KEY }, issueOf(parsed)) }, 201);
  } catch (e) {
    return json({ error: e instanceof Refused ? "failed" : "unsure" }, 502);
  }
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const origin = request.headers.get("Origin");
    if (!originAllowed(origin, env.ALLOWED_ORIGINS)) return json({ error: "origin not allowed" }, 403);
    const reply = request.method === "OPTIONS"
      ? new Response(null, { status: 204, headers: { "Access-Control-Allow-Methods": "POST, OPTIONS", "Access-Control-Allow-Headers": "Content-Type", "Access-Control-Max-Age": "86400" } })
      : new URL(request.url).pathname !== "/v1/feedback" ? json({ error: "not found" }, 404)
      : request.method !== "POST" ? json({ error: "method not allowed" }, 405)
      : await feedback(request, env);
    reply.headers.set("Access-Control-Allow-Origin", origin!);
    reply.headers.set("Vary", "Origin");
    reply.headers.set("Cache-Control", "no-store");
    return reply;
  },
};
