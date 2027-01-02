import { localGet, localSet } from './storage';
import { askedIn } from './askedQuestions';
import type { PerfSummary } from '../perfTelemetry';
import { priorLoadsFor } from '../loadTelemetry';

/**
 * Game uploads (infra/games): the hosted web build sends each game's record to a private Cloudflare R2 bucket,
 * after each of the first five turns, then every five turns, and when the game ends, so the AI can be measured and bugs found. Every seat goes under its
 * default name ("Player 1", "AI 2", from the engine's `public_archive`), and the server refuses any other name.
 * scripts/build-web.sh bakes the address in as VITE_LEGATUM_GAMES_URL; other builds leave it empty and upload nothing.
 */
export const GAMES_URL: string = String(import.meta.env.VITE_LEGATUM_GAMES_URL ?? '').replace(/\/+$/, '');

/** README section that says what is saved and why; the title screen links to it. */
export const PRIVACY_URL = 'https://github.com/samcorcos/legatum#privacy';

const TEST_UPLOAD_KEY = '__legatumAllowTestUpload';

/**
 * Whether this page is running in an automated browser (WebDriver such as Playwright, Puppeteer or Selenium,
 * or headless Chromium driven over CDP). Automated sessions never upload to the live game store (#5266).
 */
export function isAutomatedBrowser(): boolean {
  if (typeof navigator === 'undefined') return false;
  if (navigator.webdriver === true) return true;
  return /\bHeadlessChrome\b/i.test(navigator.userAgent ?? '');
}

/**
 * Only the hosted smoke test (app/e2e-hosted/hosted.spec.ts), running on loopback with the upload origin
 * intercepted, may opt back in to verify the upload path.
 */
function testUploadAllowed(): boolean {
  if (GAMES_URL === '' || typeof window === 'undefined') return false;
  const host = window.location?.hostname;
  if (host !== '127.0.0.1' && host !== 'localhost') return false;
  const allowed = (globalThis as Record<string, unknown>)[TEST_UPLOAD_KEY];
  return typeof allowed === 'string' && allowed.replace(/\/+$/, '') === GAMES_URL;
}

const automatedSuppressed = (): boolean =>
  import.meta.env.MODE !== 'test' && isAutomatedBrowser() && !testUploadAllowed();

export const uploadsGames = (): boolean => GAMES_URL !== '' && !automatedSuppressed();

export const ASTRA_PLAYTEST = 'astra';

/** This page is marked for local agent playtesting. Existing games keep their saved setting. */
export const isAstraPlaytestPage = (): boolean =>
  typeof window !== 'undefined' && new URLSearchParams(window.location.search).get('playtest') === ASTRA_PLAYTEST;

/**
 * Whether the record is captured after this many ended turns: at setup (0), after each of the first five turns,
 * then every fifth. Most games that stop do so in the first five turns, and one checkpoint at setup and one at
 * turn 5 cannot say which of those turns a player left on.
 */
export const isHistoryCheckpoint = (turnsEnded: number): boolean => turnsEnded <= 5 || turnsEnded % 5 === 0;

/**
 * The record to keep and upload: names removed when uploads are on, opt-in live game feedback narration
 * added as `live_feedback` (#1888), the times the player went back to an earlier turn as `rewinds`
 * (store.ts Rewind: the tape holds only the line kept, so analysis learns nothing from the turns discarded),
 * and the compact zero-PII performance summary as `perf` (perfTelemetry.ts). Only this upload copy carries
 * them: the engine's `Recording` refuses unknown keys, so exports and anything fed back to the engine strip
 * them (archive.ts).
 */
export function historyToRecord(
  client: { archive(): string; publicArchive?(): string },
  liveFeedback: readonly unknown[] = [],
  rewinds: readonly unknown[] = [],
  perf?: PerfSummary | null,
  playtest?: typeof ASTRA_PLAYTEST,
): string {
  if (playtest === ASTRA_PLAYTEST) return JSON.stringify({ ...JSON.parse(client.archive()), playtest });
  if (GAMES_URL !== '' && automatedSuppressed()) return JSON.stringify({ ...JSON.parse(client.archive()), automated: true });
  if (!uploadsGames()) return client.archive();
  const json = client.publicArchive ? client.publicArchive() : client.archive();
  if (!liveFeedback.length && !rewinds.length && !perf) return json;
  const record = JSON.parse(json) as { metadata?: { game_id?: unknown } };
  // Earlier visits on this device that never finished loading belong to one game, in all of its checkpoints.
  const gameId = record.metadata?.game_id;
  const prior = perf && typeof gameId === 'string' ? priorLoadsFor(gameId) : null;
  return JSON.stringify({
    ...record,
    ...(liveFeedback.length ? { live_feedback: liveFeedback } : {}),
    ...(rewinds.length ? { rewinds } : {}),
    ...(perf ? { perf: prior ? { ...perf, prior } : perf } : {}),
  });
}

const KEYS = 'legatum.uploadKeys.v1';
const MAX_KEYS = 200;

/**
 * The upload key of one game: a random secret made in this browser the first time the game is uploaded and
 * sent with each of its checkpoints. The server remembers its hash and refuses a checkpoint for that game id
 * under any other key, so someone who learns a game's id (it is inside every exported save) cannot replace the
 * record. It names a game, never a player: each game gets its own. Null where the browser keeps no storage;
 * the upload then goes without a key, as older builds do. The list keeps the MAX_KEYS games uploaded most
 * recently, so a game still being played keeps its key however many games start after it.
 */
export function uploadKey(id: string): string | null {
  try {
    const kept = JSON.parse(localGet(KEYS) ?? '[]') as [string, string][];
    const found = kept.find(([game]) => game === id)?.[1];
    const key = found ?? Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, '0')).join('');
    const written = localSet(KEYS, JSON.stringify([...kept.filter(([game]) => game !== id), [id, key]].slice(-MAX_KEYS)));
    if (!written.ok && !found) return null;
    return key;
  } catch {
    return null;
  }
}

/**
 * Upload one record. True once the server has it, or when it never will (refused as invalid), so the local
 * queue moves on; false to keep it queued and retry later (offline, server down).
 */
export async function uploadGameHistory(json: string): Promise<boolean> {
  const record = JSON.parse(json) as { metadata: { game_id: string }; playtest?: string; automated?: boolean };
  // The persisted record decides, even when retried from a different page.
  if (record.playtest === ASTRA_PLAYTEST || record.automated === true) return true;
  if (!uploadsGames()) return false;
  const id = record.metadata.game_id;
  if (!id.startsWith('web-')) return true;
  const key = uploadKey(id);
  if (typeof CompressionStream === 'undefined') return false;
  let body: Blob, asked: string;
  do {
    // Added here, never to the record kept on this device: a question the player has taken back must not wait in it.
    const questions = askedIn(id);
    asked = JSON.stringify(questions);
    const plain = new Blob([questions.length ? JSON.stringify({ ...record, questions }) : json], { type: 'application/json' });
    body = await new Response(plain.stream().pipeThrough(new CompressionStream('gzip'))).blob();
    // Nor may one go that was taken back while this was being compressed.
  } while (JSON.stringify(askedIn(id)) !== asked);
  try {
    const response = await fetch(`${GAMES_URL}/v1/games/${encodeURIComponent(id)}`, {
      method: 'PUT', body, signal: AbortSignal.timeout(30000),
      headers: { 'Content-Type': 'application/octet-stream', ...(key ? { 'X-Upload-Key': key } : {}) },
    });
    // The answer is not needed. Release its body now; left unread, the timeout above would abort it 30 s later.
    await response.body?.cancel().catch(() => {});
    if (response.ok) return true;
    // 400/404/409/413/422: this record will never be accepted; retrying cannot help (409: the game is stored
    // under another upload key, for example after this browser's storage was cleared). A 403 means this site is
    // missing from the Worker's ALLOWED_ORIGINS, a setup mistake that a fix can cure, so the game stays queued.
    return [400, 404, 409, 413, 422].includes(response.status);
  } catch {
    return false;
  }
}
