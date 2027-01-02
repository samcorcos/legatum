import { spawn } from 'node:child_process';
import { access, mkdtemp, readFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test as base, expect, type Browser, type BrowserContext, type BrowserContextOptions, type Page } from '@playwright/test';
// @ts-expect-error plain .mjs helper without types
import { startStaticServer } from '../e2e-hosted/serve.mjs';

const root = fileURLToPath(new URL('../../', import.meta.url));

/**
 * The relay the e2e build talks to: the real one (infra/relay) under `wrangler dev`, started by the
 * `relay` fixture for the tests that play online. Build the app for it with
 *   LEGATUM_RELAY_URL=http://127.0.0.1:8787 scripts/build-web.sh
 */
// LEGATUM_E2E_RELAY points the online tests at a deployed relay instead (a live check before a release):
//   LEGATUM_E2E_RELAY=https://relay.playlegatum.com, with app/dist built for that relay.
export const E2E_RELAY = process.env.LEGATUM_E2E_RELAY ?? 'http://127.0.0.1:8787';
const BUILD_HINT = `Build first: LEGATUM_RELAY_URL=${E2E_RELAY} scripts/build-web.sh (needs the WASM engine; add --skip-wasm to reuse it).`;

/**
 * A new game opens with the people's introduction (celebrate/PeopleIntro.tsx), which waits for Begin. Every test
 * starts without it, so a test about anything else never has to press it; e2e/tour/people-intro.spec.ts turns it back on.
 */
export const skipPeopleIntro = () => {
  try { if (localStorage.getItem('legatum.intro.v1') === null) localStorage.setItem('legatum.intro.v1', 'off'); } catch { /* storage is blocked: the intro shows */ }

};

/** Tests about anything but the 3D map play on the 2D one: a site built with 3D opens in it, and most test machines have no graphics card. */
export const flatMap = () => {
  try { if (localStorage.getItem('legatum.map-view.v1') === null) localStorage.setItem('legatum.map-view.v1', '2d'); } catch { /* storage is blocked */ }
};

/** The tree opens with its side panel hidden under a mouse. Tests about what the panel says open it; e2e/research-tree.spec.ts covers the default. */
export const techDetails = () => {
  try { if (localStorage.getItem('legatum.tech-tree-details.v2') === null) localStorage.setItem('legatum.tech-tree-details.v2', 'shown'); } catch { /* storage is blocked */ }
};

/**
 * Mid-game fixtures leave other empires unmet, so their first resolved turn meets them and opens the first-contact
 * plate (celebrate/MeetingTakeover.tsx), which waits for Continue. A test about anything else has it closed at once,
 * as a player would; e2e/tour/meeting.spec.ts keeps it with `test.use({ meetings: 'show' })`.
 */
export const closeMeetingPlates = () => {
  const close = () => {
    // First contact plays a film before mounting its plate. Only skip encounter
    // films here; wonder/unit/era films belong to the test that opened them.
    for (const film of document.querySelectorAll<HTMLElement>('[data-testid="moment-film"]')) {
      const src = film.querySelector('video')?.src ?? '';
      if (src.includes('/first-contact/')) film.querySelector<HTMLButtonElement>('.et-skip')?.click();
    }
    for (const plate of document.querySelectorAll<HTMLElement>('[data-testid="meeting-takeover"]:not([data-e2e-closed])')) {
      const go = [...plate.querySelectorAll<HTMLButtonElement>('button')].find((b) => /^Continue/.test(b.textContent ?? ''));
      if (!go) continue;
      plate.dataset.e2eClosed = '1';
      go.click();
    }
  };
  const start = () => new MutationObserver(close).observe(document.documentElement, { childList: true, subtree: true });
  if (document.documentElement) start(); else document.addEventListener('DOMContentLoaded', start);
};

/**
 * A save or staged view with a veteran ready to promote opens the promotion card (ui/PromotionModal.tsx), which covers
 * the screen until a perk is chosen or Later is pressed. A test about anything else presses Later at once, as a player
 * putting it off would; a test about the card itself keeps it with `test.use({ promotions: 'show' })`.
 */
export const closePromotionCards = () => {
  const close = () => {
    for (const later of document.querySelectorAll<HTMLButtonElement>('[data-testid="promotion-modal"] [data-testid="promo-modal-dismiss"]')) later.click();
  };
  const start = () => new MutationObserver(close).observe(document.documentElement, { childList: true, subtree: true });
  if (document.documentElement) start(); else document.addEventListener('DOMContentLoaded', start);
};

/**
 * From the Industrial Age the advisor says once in each game what has opened (ui/empireIntro.ts), stands over the map until he
 * is closed, and gives no everyday advice for the rest of that turn. A test about anything else plays as someone who was shown
 * it on an earlier turn; one about him uses `test.use({ empireIntro: 'show' })`.
 */
export const empireIntroSeen = () => { (globalThis as { __legatumEmpireIntroSeen?: boolean }).__legatumEmpireIntroSeen = true; };

/**
 * Once per game on desktop, the advisor opens Trade beside the map for a high-value spare stockpile (`surplus`, #5401).
 * Browser tests turn automatic opening off by default so unrelated specs stay unaffected; its own spec opts in with
 * `test.use({ surplusTrade: 'auto' })`.
 */
export const surplusTradeOff = () => { (globalThis as { __legatumSurplusAutoOpenOff?: boolean }).__legatumSurplusAutoOpenOff = true; };

/**
 * Fixture saves are built from two-human setups (the co-op target), but a save with more than one human player now
 * continues only as an online host: Continue takes it to "Host this save" (TitleScreen.tsx, needsOnlineHost). A spec
 * that injects such a save into the autosave slot means a local game, so the save is made single-player as it is
 * written: the first human keeps its seat and every other human becomes an AI empire. A spec about hosting a
 * many-human save uses `test.use({ saves: 'as-written' })` (or testWithFailingRequests, which has no rewrite).
 */
export const soloAutosaves = () => {
  // The game JSON holds u64 bitset words that a JavaScript number would round, so it is never re-serialized: the
  // flags are flipped in place. A walk of the parsed copy (keys in document order) finds which `"is_human":true`
  // occurrences belong to a player other than the one kept.
  const solo = (text: string) => {
    const file = JSON.parse(text) as { names?: string[]; game?: string };
    if (typeof file.game !== 'string') return text;
    const game = JSON.parse(file.game) as { players?: { id?: number; is_human?: boolean }[] };
    const keep = (game.players ?? []).find((p) => p.is_human);
    if (!keep || (game.players ?? []).filter((p) => p.is_human).length < 2) return text;
    const keepId = keep.id ?? (game.players ?? []).indexOf(keep);
    const flips: boolean[] = [];
    const walk = (v: unknown, inPlayers: boolean) => {
      if (Array.isArray(v)) {
        v.forEach((x, i) => {
          if (inPlayers && x && typeof x === 'object' && (x as { is_human?: unknown }).is_human === true) {
            const id = (x as { id?: number }).id ?? i;
            for (const [k, y] of Object.entries(x)) {
              if (k === 'is_human') flips.push(id !== keepId);
              else walk(y, false);
            }
          } else walk(x, false);
        });
      } else if (v && typeof v === 'object') {
        for (const [k, y] of Object.entries(v)) {
          if (k === 'is_human' && y === true) flips.push(false);
          else walk(y, k === 'players');
        }
      }
    };
    walk(game, false);
    let n = 0;
    file.game = file.game.replace(/"is_human":true/g, (m) => (flips[n++] ? '"is_human":false' : m));
    if (Array.isArray(file.names)) file.names = file.names.slice(0, 1);
    return JSON.stringify(file);
  };
  const write = Storage.prototype.setItem;
  Storage.prototype.setItem = function (key: string, value: string) {
    if (key === 'legatum.autosave.v1') {
      try { value = solo(value); } catch { /* not JSON: the app reports it as an unreadable save */ }
    }
    return write.call(this, key, value);
  };
};

/** A separate local-game context gets the same save and intro setup as the page fixture. */
export async function soloContext(browser: Browser, options: BrowserContextOptions = {}): Promise<BrowserContext> {
  const context = await browser.newContext(options);
  await context.addInitScript(skipPeopleIntro);
  await context.addInitScript(flatMap);
  await context.addInitScript(techDetails);
  await context.addInitScript(soloAutosaves);
  await context.addInitScript(closeMeetingPlates);
  await context.addInitScript(closePromotionCards);
  await context.addInitScript(empireIntroSeen);
  await context.addInitScript(surplusTradeOff);
  return context;
}

type Fixtures = {
  meetings: 'close' | 'show';
  promotions: 'close' | 'show';
  /** The tech tree's side panel: 'shown' for tests about what it says, 'default' as a new player finds it. */
  techPanel: 'shown' | 'default';
  empireIntro: 'seen' | 'show';
  surplusTrade: 'off' | 'auto';
  saves: 'solo' | 'as-written';
  watchErrors: (context: BrowserContext) => void;
  guestPage: Page;
};

/** The app and the relay, without the console-error watch: for tests that make the relay fail on purpose. */
export const testWithFailingRequests = base.extend<{}, { serverURL: string; relay: string }>({
  // app/dist on a plain static server with the build's own response headers (its CSP included), the way
  // Cloudflare Pages serves it. There is no game server: online games run in the host's tab.
  serverURL: [async ({}, use) => {
    const dist = join(root, 'app/dist');
    try {
      await access(join(dist, 'index.html'));
    } catch {
      throw new Error(BUILD_HINT);
    }
    const headers = await readFile(join(dist, '_headers'), 'utf8').catch(() => '');
    if (!headers.includes(E2E_RELAY)) throw new Error(`app/dist was not built for the e2e relay. ${BUILD_HINT}`);
    const server = await startStaticServer(0, dist);
    try {
      await use(server.url);
    } finally {
      await server.close();
    }
  }, { scope: 'worker' }],

  // The real relay (infra/relay) under wrangler dev, on the port the e2e build expects.
  relay: [async ({}, use) => {
    if (process.env.LEGATUM_E2E_RELAY) return use(E2E_RELAY);
    const dir = join(root, 'infra/relay');
    try {
      await access(join(dir, 'node_modules/.bin/wrangler'));
    } catch {
      throw new Error('The relay needs its packages: (cd infra/relay && npm ci).');
    }
    const port = new URL(E2E_RELAY).port;
    // A fresh relay state per run: rooms a crashed earlier run left behind would show twice in the game list.
    const state = await mkdtemp(join(tmpdir(), 'legatum-relay-'));
    // Every test hosts from 127.0.0.1 and the relay lives for the whole run, so rooms earlier tests left open
    // would hit the per-address cap (2 live rooms) and refuse the next host. The cap's own wording is tested with
    // mocked replies (tour/online.spec.ts).
    const proc = spawn(join(dir, 'node_modules/.bin/wrangler'), ['dev', '--port', port, '--ip', '127.0.0.1', '--persist-to', state, '--var', 'MAX_ROOMS_PER_IP:50'], {
      cwd: dir,
      env: { ...process.env, WRANGLER_SEND_METRICS: 'false', CI: '1' },
      stdio: ['ignore', 'pipe', 'pipe'],
      detached: true,
    });
    let log = '';
    proc.stdout.on('data', (c) => { log += c; });
    proc.stderr.on('data', (c) => { log += c; });
    const closed = new Promise<void>((done) => proc.once('close', () => done()));
    try {
      await expect.poll(async () => {
        if (proc.exitCode !== null) throw new Error(`wrangler dev exited:
${log}`);
        try { return (await fetch(`${E2E_RELAY}/lobby`)).status; } catch { return 0; }
      }, { timeout: 60_000, message: 'the relay starts' }).toBe(200);
      await use(E2E_RELAY);
    } finally {
      // wrangler runs workerd as a child: end the whole process group.
      try { process.kill(-proc.pid!, 'SIGTERM'); } catch { /* gone */ }
      const force = setTimeout(() => { try { process.kill(-proc.pid!, 'SIGKILL'); } catch { /* gone */ } }, 5_000);
      await closed;
      clearTimeout(force);
    }
  }, { scope: 'worker' }],

  baseURL: async ({ serverURL }, use) => { await use(serverURL); },
});

export const test = testWithFailingRequests.extend<Fixtures>({
  meetings: ['close', { option: true }],
  promotions: ['close', { option: true }],
  techPanel: ['shown', { option: true }],
  empireIntro: ['seen', { option: true }],
  surplusTrade: ['off', { option: true }],
  saves: ['solo', { option: true }],

  // Installed before navigation, including on a second (guest) context. No error
  // allowlist: resource errors, console.error and uncaught exceptions all fail.
  watchErrors: [async ({ context, meetings, promotions, techPanel, empireIntro, surplusTrade, saves }, use) => {
    const errors: string[] = [];
    const watch = (ctx: BrowserContext) => {
      ctx.on('console', (message) => {
        if (message.type() === 'error' && !(process.env.MEDIA_FILMS_DIR && (message.text() + message.location().url).includes('cinematics.playlegatum.com'))) errors.push(`console: ${message.text()} (${message.location().url})`);
      });
      ctx.on('weberror', (error) => {
        const e = error.error();
        // WebKit (unlike Chromium) surfaces the browser's own ResizeObserver backpressure
        // notice as an uncaught window error; it's benign browser noise, not an app fault.
        if (e.message === 'ResizeObserver loop completed with undelivered notifications.') return;
        errors.push(`uncaught: ${e.stack || e.message}`);
      });
    };
    watch(context);
    if (process.env.MEDIA_FILMS_DIR) {
      const { existsSync, readFileSync } = await import('node:fs');
      await context.route('https://cinematics.playlegatum.com/**', (route) => {
        const sha = route.request().url().match(/([0-9a-f]{64})\.mp4/)?.[1];
        const file = sha && `${process.env.MEDIA_FILMS_DIR}/${sha}.mp4`;
        if (file && existsSync(file)) return route.fulfill({ status: 200, contentType: 'video/mp4', headers: { 'Access-Control-Allow-Origin': '*' }, body: readFileSync(file) });
        return route.abort('blockedbyclient');
      });
    }
    await context.addInitScript(skipPeopleIntro);
    await context.addInitScript(flatMap);
    if (techPanel === 'shown') await context.addInitScript(techDetails);
    if (saves === 'solo') await context.addInitScript(soloAutosaves);
    if (meetings === 'close') await context.addInitScript(closeMeetingPlates);
    if (promotions === 'close') await context.addInitScript(closePromotionCards);
    if (empireIntro === 'seen') await context.addInitScript(empireIntroSeen);
    if (surplusTrade === 'off') await context.addInitScript(surplusTradeOff);
    await use(watch);
    expect(errors, 'No browser console errors or uncaught exceptions').toEqual([]);
  }, { auto: true }],

  guestPage: async ({ browser, baseURL, viewport, empireIntro, surplusTrade, watchErrors }, use) => {
    const context = await browser.newContext({ baseURL, viewport });
    watchErrors(context);
    await context.addInitScript(skipPeopleIntro);
    await context.addInitScript(flatMap);
    await context.addInitScript(techDetails);
    if (empireIntro === 'seen') await context.addInitScript(empireIntroSeen);
    if (surplusTrade === 'off') await context.addInitScript(surplusTradeOff);
    try {
      await use(await context.newPage());
    } finally {
      await context.close();
    }
  },
});

export { expect } from '@playwright/test';
