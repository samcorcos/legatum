const API = "https://api.github.com/repos/samcorcos/legatum/issues";
const HEADERS = { Accept: "application/vnd.github+json", "X-GitHub-Api-Version": "2022-11-28", "User-Agent": "legatum-feedback", "Content-Type": "application/json" };

export interface App { id: string; installation: string; /** PKCS#8 PEM. */ key: string }

const base64url = (bytes: Uint8Array): string => btoa(String.fromCharCode(...bytes)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
const part = (value: unknown): string => base64url(new TextEncoder().encode(JSON.stringify(value)));

/** The app's own short-lived proof of who it is, signed with its key. */
export async function appToken({ id, key }: App, now = Date.now()): Promise<string> {
  const der = Uint8Array.from(atob(key.replace(/-----[^-]+-----/g, "").replace(/\s+/g, "")), (c) => c.charCodeAt(0));
  const signer = await crypto.subtle.importKey("pkcs8", der, { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" }, false, ["sign"]);
  const seconds = Math.floor(now / 1000);
  // A minute back, for a clock that runs ahead of GitHub's.
  const unsigned = `${part({ alg: "RS256", typ: "JWT" })}.${part({ iat: seconds - 60, exp: seconds + 300, iss: id })}`;
  return `${unsigned}.${base64url(new Uint8Array(await crypto.subtle.sign("RSASSA-PKCS1-v1_5", signer, new TextEncoder().encode(unsigned))))}`;
}

/** GitHub surely opened no issue. After any other error it may have. */
export class Refused extends Error {}

const post = async (url: string, token: string, body: unknown): Promise<Record<string, unknown>> => {
  const response = await fetch(url, { method: "POST", headers: { ...HEADERS, Authorization: `Bearer ${token}` }, body: JSON.stringify(body), signal: AbortSignal.timeout(10_000) });
  if (!response.ok) { await response.body?.cancel(); throw response.status < 500 ? new Refused(`GitHub ${response.status}`) : new Error(`GitHub ${response.status}`); }
  return await response.json() as Record<string, unknown>;
};

/** Open the issue and return its number. Throws `Refused` when none was opened. */
export async function openIssue(app: App, issue: { title: string; body: string; labels: string[] }): Promise<number> {
  let token: unknown;
  try {
    ({ token } = await post(`https://api.github.com/app/installations/${app.installation}/access_tokens`, await appToken(app),
      { repositories: ["legatum"], permissions: { issues: "write" } }));
  } catch (e) { throw new Refused(String(e)); }
  const { number } = await post(API, String(token), issue);
  if (typeof number !== "number") throw new Error("GitHub gave no issue number");
  return number;
}
