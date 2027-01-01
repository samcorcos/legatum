// The stage for the README and launch clips (launch.media.ts): the built site with its 3D map, a real save, a clock that
// moves 1/60 s a frame (pageClock.js), and a film that goes straight into ffmpeg, frame by frame, at 2560x1440.
import { spawn, type ChildProcess } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer, type Server } from 'node:http';
import { basename, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gunzipSync } from 'node:zlib';
import { test as base, expect, type CDPSession, type Page } from '@playwright/test';
// @ts-expect-error plain .mjs helper without types
import { startStaticServer } from '../../e2e-hosted/serve.mjs';
import { clearOverlays } from '../../e2e-hosted/clearOverlays';
import { currentSave } from '../../src/test/currentSave.mjs';
import { LINUX_HARDWARE_GPU_ARGS } from '../chromiumGpu';
import { closeMeetingPlates, closePromotionCards, skipPeopleIntro } from '../fixtures';
import { endPlanning } from '../turnActions';

export type Hex = { q: number; r: number };
/** Where the camera looks (world px), how close, and how the 3D table stands: `lean` 90 is straight down, `turn` 0 is north up. */
export type Cam = { x: number; y: number; zoom: number; lean: number; turn: number };
interface Film3d {
  freeze(): void; thaw(): void; step(ms: number, cam?: Cam | null): Promise<void>; record(bare: boolean): void; send(url: string): Promise<[number, number]>; noBorders(): void;
  nap(ms: number): Promise<void>; freezeAtPlayback(): void; freezeAt(selector: string, without?: string): void; readonly frozen: boolean;
}
export type W = Window & { legatum: { getState(): any; setState(s: any): void }; legatumMap: { camera: Cam; toScreen(h: Hex): { x: number; y: number } }; film: Film3d };

/** MEDIA_DRAFT=6 films every sixth frame, to judge a camera or a fight in seconds. Drafts go in draft/, never among the masters. */
const DRAFT = Math.max(1, Number(process.env.MEDIA_DRAFT ?? 1));
export const OUT = join(process.env.MEDIA_OUT ?? fileURLToPath(new URL('../../test-results/media', import.meta.url)), DRAFT > 1 ? 'draft' : '');
const FFMPEG = process.env.FFMPEG ?? 'ffmpeg';
export const wanted = (name: string) => !process.env.MEDIA_ONLY || process.env.MEDIA_ONLY.split(',').includes(name);
/** The page is 1280x720 at two device pixels each: text large enough to read in a small player, on a 2560x1440 frame. */
export const VIEW = { width: 1280, height: 720 }, SCALE = 2, WIDE = VIEW.width * SCALE, HIGH = VIEW.height * SCALE;
const FRAME_MS = 1000 / 60;
const GPU_ARGS = process.platform === 'darwin' ? ['--use-angle=metal', '--enable-unsafe-webgpu', '--ignore-gpu-blocklist'] : [...LINUX_HARDWARE_GPU_ARGS];

/** An arrow like a player's own, so that a viewer sees what is pointed at and pressed. The real one is never in a recording. */
const drawPointer = () => {
  const add = () => {
    if (!document.documentElement || document.getElementById('media-pointer')) return;
    const el = document.createElement('div');
    el.id = 'media-pointer';
    el.popover = 'manual';
    el.style.cssText = 'position:fixed;inset:auto;left:0;top:0;width:26px;height:30px;margin:0;border:0;padding:0;background:none;overflow:visible;pointer-events:none;display:none;filter:drop-shadow(0 2px 3px rgba(0,0,0,.5));transform-origin:2px 2px';
    el.innerHTML = '<svg viewBox="0 0 26 30" width="26" height="30"><path d="M2 2v21l5.6-5 3.7 8.6 4.2-1.8-3.7-8.4H19z" fill="#fbf4e2" stroke="#1c150c" stroke-width="1.7" stroke-linejoin="round"/></svg>';
    document.documentElement.append(el);
    // An open dialog lies over everything, whatever its z-index, except a popover that was shown after it.
    const rise = () => { el.hidePopover(); el.showPopover(); };
    rise();
    new MutationObserver((all) => { if (all.some((m) => m.target instanceof HTMLDialogElement)) rise(); }).observe(document.documentElement, { subtree: true, attributes: true, attributeFilter: ['open'] });
    const to = (e: MouseEvent) => { el.style.left = `${e.clientX - 2}px`; el.style.top = `${e.clientY - 2}px`; el.style.display = document.documentElement.dataset.parked ? 'none' : 'block'; };
    addEventListener('mousemove', to, true);
    addEventListener('mousedown', () => { el.style.transform = 'scale(.86)'; }, true);
    addEventListener('mouseup', () => { el.style.transform = ''; }, true);
  };
  add();
  addEventListener('DOMContentLoaded', add);
};

export const test = base.extend<{}, { site: string }>({
  site: [async ({}, use) => {
    const server = await startStaticServer(0, process.env.MEDIA_SITE ?? fileURLToPath(new URL('../../dist', import.meta.url)));
    await use(server.url);
    await server.close();
  }, { scope: 'worker' }],
  baseURL: async ({ site }, use) => { await use(site); },
  page: async ({ page, context }, use) => {
    page.setDefaultTimeout(90_000);
    page.on('pageerror', (e) => console.log('page error:', String(e.stack ?? e).slice(0, 500)));
    page.on('console', (m) => { if (/3D map|GPU|device was lost/i.test(m.text())) console.log('page:', m.text().slice(0, 300)); });
    await context.addInitScript({ path: fileURLToPath(new URL('./pageClock.js', import.meta.url)) });
    for (const script of [skipPeopleIntro, closeMeetingPlates, closePromotionCards, drawPointer]) await context.addInitScript(script);
    await context.addInitScript(() => {
      if (!location.protocol.startsWith('http')) return;
      localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
      localStorage.setItem('legatum.combat-fx', JSON.stringify({ enabled: true }));
      localStorage.setItem('legatum.map-view.v1', '3d');
    });
    await use(page);
  },
});
test.use({
  viewport: VIEW, deviceScaleFactor: SCALE, bypassCSP: true, serviceWorkers: 'block', reducedMotion: 'no-preference',
  launchOptions: { args: GPU_ARGS },
} as Parameters<typeof test.use>[0]);

// ---- saves ----

export type Game = any;
/** The game as an object and back. Its bitsets do not fit a JavaScript number, so those are carried over as they were written. */
const parse = (text: string): Game => (JSON.parse as any)(text, (_: string, v: unknown, at: { source: string }) =>
  typeof v === 'number' && !Number.isSafeInteger(v) && /^-?\d+$/.test(at.source) ? (JSON as any).rawJSON(at.source) : v);

export interface Save { raw: string; turn: number }
/** A committed save, by its path from the repository's root. `seat` hands the human another empire, in a copy in memory. */
export function save(path: string, { seat }: { seat?: number } = {}): Save {
  const w = JSON.parse(currentSave(gunzipSync(readFileSync(fileURLToPath(new URL(`../../../${path}`, import.meta.url)))).toString('utf8'))), g = parse(w.game);
  // These four attempts predate payment missions. Drop them only in the filming copy (#4905).
  const oldAttempts: Record<string, [number, number][]> = {
    'media-alesia-t142.current.legatum.gz': [[2, 4]],
    'media-front-t178.current.legatum.gz': [[3, 4], [5, 9]],
    'media-tenochtitlan-t282.current.legatum.gz': [[1, 11]],
  };
  for (const [player, slot] of oldAttempts[basename(path)] ?? []) {
    delete g.players[player].missions[slot];
    delete g.archive;
  }
  if (seat !== undefined) {
    for (const players of [g.players, g.setup.players]) players.forEach((p: any, i: number) => {
      p.is_human = i === seat;
      p.name = i === seat ? 'Player 1' : `AI ${i + 1}`;
      if (players === g.setup.players) { if (i === seat) delete p.difficulty; else p.difficulty ??= 'Hard'; }
    });
    w.names = ['Player 1'];
    delete w.unseen;
    // A save's record of its own past has to match the game, so a game changed here goes on without one, as older saves do.
    delete g.archive;
  }
  w.game = JSON.stringify(g);
  w.savedAt = new Date().toISOString();
  return { raw: JSON.stringify(w), turn: g.turn };
}

// ---- the running game ----

export const pause = (ms: number) => new Promise((done) => setTimeout(done, ms));
/** Asks the page until it answers yes. Playwright's own waiting goes by the page's clock, which may stand still. */
export async function until(page: Page, what: string, ask: () => Promise<unknown>, ms = 120_000): Promise<void> {
  for (const end = Date.now() + ms; Date.now() < end; await pause(100)) if (await ask().catch(() => false)) return;
  mkdirSync(OUT, { recursive: true });
  await page.screenshot({ path: join(OUT, 'stuck.png') }).catch(() => undefined);
  throw new Error(`timed out waiting for ${what} (see stuck.png)`);
}
const solid = (page: Page) => until(page, 'the 3D map', () => page.evaluate(() => document.querySelector<HTMLElement>('canvas.map-canvas')?.dataset.mapMode === '3d'));

/** Opens a save and clears what a turn opened. `keep` leaves it all standing, for a clip that shows it. */
export async function load(page: Page, s: Save, keep = false): Promise<void> {
  await page.addInitScript((raw) => { if (location.protocol.startsWith('http')) localStorage.setItem('legatum.autosave.v1', raw); }, s.raw);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await until(page, `turn ${s.turn}`, () => page.evaluate((turn) => { const g = (window as unknown as W).legatum.getState(); return g.views?.[g.seat]?.turn === turn; }, s.turn));
  if (keep) return;
  await solid(page);
  await clearOverlays(page);
  await page.evaluate(() => { (window as unknown as W).legatum.getState().select(null); });
}
/** A new game from the title, on turn 1. */
export async function newGame(page: Page, setUp: () => Promise<void>): Promise<void> {
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await setUp();
  await page.getByRole('button', { name: /^Start game/ }).click();
  const film = page.getByTestId('opening-cinematic').getByRole('button', { name: /^Skip/ });
  await until(page, 'turn 1', async () => {
    if (await film.isVisible()) await film.click({ timeout: 2000 }).catch(() => undefined);
    return page.evaluate(() => { const g = (window as unknown as W).legatum.getState(); return g.views?.[g.seat]?.turn === 1 && !document.querySelector('.loading-screen'); });
  });
  await solid(page);
  await clearOverlays(page);
}
export const state = <T>(page: Page, fn: (s: any, v: any) => T) =>
  page.evaluate(`(() => { const s = window.legatum.getState(); return (${fn.toString()})(s, s.views[s.seat]); })()`) as Promise<T>;

const HEX = 36;
/** The camera over a hex, moved by `dx` and `dy` hexes. */
export const over = ({ q, r }: Hex, cam: Omit<Cam, 'x' | 'y'>, dx = 0, dy = 0): Cam =>
  ({ x: HEX * Math.sqrt(3) * (q + r / 2 + dx), y: HEX * 1.5 * (r + dy), ...cam });
const gentle = (k: number) => k * k * k * (k * (k * 6 - 15) + 10);
/**
 * A move from `a` to `b` in `n` frames. A clip has about a second at each end for the cut, so by default the camera is already
 * under way in its first frame and still moving in its last (`ends`: the share of full speed there).
 */
export const move = (a: Cam, b: Cam, n: number, ends = 0.35) => (i: number): Cam => {
  const k = Math.max(0, Math.min(1, i / Math.max(1, n - 1))), e = ends * k + (1 - ends) * gentle(k), mix = (key: 'x' | 'y' | 'lean' | 'turn') => a[key] + (b[key] - a[key]) * e;
  return { x: mix('x'), y: mix('y'), lean: mix('lean'), turn: mix('turn'), zoom: a.zoom * (b.zoom / a.zoom) ** e };
};

/** Waits, with the clock stopped, until the page has loaded all it asked for. */
async function settle(page: Page): Promise<void> {
  let loading = 0;
  const begin = () => { loading++; }, end = () => { loading--; };
  page.on('request', begin); page.on('requestfinished', end); page.on('requestfailed', end);
  for (let still = 0; still < 8; still = loading > 0 ? 0 : still + 1) { await page.evaluate(() => (window as unknown as W).film.step(0)); await pause(60); }
  page.off('request', begin); page.off('requestfinished', end); page.off('requestfailed', end);
}

/**
 * Freezes the clock and walks the whole camera path once without filming, so that every model, ground and texture on it is
 * loaded and nothing arrives in the picture later. Leaves the camera at the start.
 */
export async function rehearse(page: Page, path: (i: number) => Cam, n: number, bare: boolean): Promise<void> {
  await page.evaluate((bare) => { const { film } = window as unknown as W; if (!film.frozen) film.freeze(); film.record(bare); }, bare);
  for (const share of [0, 0.2, 0.4, 0.6, 0.8, 1, 0]) {
    await page.evaluate((cam) => (window as unknown as W).film.step(50, cam), path(Math.round(share * (n - 1))));
    await settle(page);
  }
}

/** Rests the pointer off every panel and hides it until the next glide. */
export async function park(page: Page): Promise<void> {
  await page.evaluate(() => { document.documentElement.dataset.parked = '1'; });
  await page.mouse.move(VIEW.width - 3, VIEW.height - 3);
}

/**
 * Resolves the next turn while the clock stands still, so that a film runs on from one turn into the next without a jump.
 * A watched game plays itself; a player's turn ends with `end`, such as a click on End turn. Returns how long the turn plays
 * on the map (ms).
 */
export async function nextTurn(page: Page, end?: () => Promise<void>): Promise<number> {
  const turn = await state(page, (_s, v) => v.turn) as number;
  if (end) await end();
  else await page.evaluate(() => { const g = (window as unknown as W).legatum.getState(); if (g.observer.active) g.observerStepForward(); else void g.toggleReady(g.seat); });
  let asked = 0;
  await until(page, `turn ${turn} to end`, () => page.evaluate(async ({ turn, ms }) => {
    const { film, legatum } = window as unknown as W;
    // The app sometimes waits a few milliseconds before it starts: give it those once it has had its chance without.
    await film.step(ms);
    const g = legatum.getState();
    return g.views[g.seat].turn === turn + 1;
  }, { turn, ms: ++asked > 5 && asked < 25 ? 2 : 0 }));
  const refused = await state(page, (s) => (s.errors?.[s.seat] ?? []).filter(Boolean));
  if (refused.length) console.log('orders refused:', JSON.stringify(refused).slice(0, 600));
  await settle(page);
  return state(page, (s) => Math.round(Math.max(s.anim?.plan?.total ?? 0, s.anim?.duration ?? 0)));
}

/** Adds orders to those the player's seat has. */
export const command = (page: Page, orders: any[]) => page.evaluate((orders) => { if (orders.length) (window as unknown as W).legatum.getState().editOrders((o: any[]) => [...o, ...orders]); }, orders);

/** Keeps the cards, reports and films that a new turn opens out of the picture, for a clip about the map with the interface round it. */
export async function noPopUps(page: Page): Promise<void> {
  await page.addStyleTag({ content: '.report, .moment-card, .promo-modal, .et-cine, .moment-film, dialog[open], .alarm-screen, .meeting-takeover, .era-takeover, [data-testid="unit-intro"], [data-testid="meeting-takeover"] { display: none !important } dialog::backdrop { display: none !important }' });
}

/** Ends the turn and returns with the clock stopped where the turn's fights begin to play. The clock must be running. */
export async function resolveTurn(page: Page, turn: number, orders: any[] = [], fights = true): Promise<number> {
  await page.evaluate(({ orders, fights }) => {
    const { film, legatum } = window as unknown as W;
    if (film.frozen) film.thaw();
    if (orders.length) legatum.getState().editOrders(() => orders);
    legatum.getState().select(null);
    if (fights) film.freezeAtPlayback();
  }, { orders, fights });
  const errors = await state(page, (s) => (s.errors?.[s.seat] ?? []).filter(Boolean));
  if (errors.length) console.log('orders refused:', JSON.stringify(errors).slice(0, 600));
  await clearOverlays(page);
  await endPlanning(page);
  const sure = page.getByRole('button', { name: 'End turn anyway', exact: true });
  await until(page, `turn ${turn} to end`, async () => {
    if (await sure.isVisible()) await sure.click({ timeout: 1000 }).catch(() => undefined);
    return page.evaluate(({ turn, fights }) => { const w = window as unknown as W, g = w.legatum.getState(); return g.views[g.seat].turn === turn + 1 && (!fights || w.film.frozen); }, { turn, fights });
  });
  await park(page);
  return state(page, (s) => Math.round(s.anim?.plan?.total ?? 0));
}

// ---- filming ----

export class Film {
  private n = 0;
  private at = { x: VIEW.width * 0.62, y: VIEW.height * 0.6 };
  private scale = 1;
  private failed = '';
  /** Runs before every frame of a clip with the interface is taken, such as a wait for its pictures. */
  ready?: () => Promise<void>;
  private constructor(private page: Page, private name: string, private bare: boolean, private cdp: CDPSession, private out: ChildProcess, private server: Server, private url: string) {}

  /** `bare` films the map alone, straight from its canvas. Otherwise the whole page is filmed, with the interface. */
  static async start(page: Page, name: string, bare: boolean): Promise<Film> {
    mkdirSync(OUT, { recursive: true });
    await page.evaluate((bare) => {
      const { film } = window as unknown as W;
      if (!film.frozen) film.freeze();
      if (document.querySelector('canvas.map-canvas')) film.record(bare);
    }, bare);
    // `pipe:0`, not `-`: on a Mac ffmpeg takes the bytes waiting in `-` for the size of the file, and cuts a frame there.
    const input = bare ? ['-f', 'rawvideo', '-pix_fmt', 'rgba', '-s', `${WIDE}x${HIGH}`, '-framerate', String(60 / DRAFT), '-i', 'pipe:0'] : ['-f', 'image2pipe', '-c:v', 'png', '-framerate', String(60 / DRAFT), '-i', 'pipe:0'];
    const out = spawn(FFMPEG, ['-hide_banner', '-loglevel', 'error', '-y', ...input,
      '-vf', `scale=${WIDE}:${HIGH}:flags=lanczos:out_color_matrix=bt709:out_range=tv,format=yuv420p`, '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709',
      '-c:v', 'libx264', '-crf', '9', '-preset', 'veryfast', '-movflags', '+faststart', join(OUT, `${name}.mp4`)], { stdio: ['pipe', 'ignore', 'pipe'] });
    let film: Film;
    out.stderr!.on('data', (c) => { film.failed += c; });
    out.on('error', (e) => { film.failed += String(e); });
    out.stdin!.on('error', () => undefined);
    const server = createServer((req, res) => {
      const parts: Buffer[] = [];
      req.on('data', (c: Buffer) => parts.push(c));
      req.on('end', () => { void film.write(Buffer.concat(parts)).then(() => { res.writeHead(200, { 'Access-Control-Allow-Origin': '*' }); res.end(); }); });
    });
    await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
    film = new Film(page, name, bare, await page.context().newCDPSession(page), out, server, `http://127.0.0.1:${(server.address() as { port: number }).port}`);
    return film;
  }
  private async write(frame: Buffer): Promise<void> {
    if (this.failed) return;
    if (!this.out.stdin!.write(frame)) await new Promise<void>((done) => { const go = () => { this.out.stdin!.off('drain', go); this.out.off('close', go); done(); }; this.out.stdin!.once('drain', go); this.out.once('close', go); });
  }
  private async shot(): Promise<Buffer> {
    const take = async () => Buffer.from((await this.cdp.send('Page.captureScreenshot', { format: 'png', optimizeForSpeed: true, clip: { x: 0, y: 0, ...VIEW, scale: this.scale } })).data, 'base64');
    let png = await take();
    // Some versions count the device's own pixels in, and some do not.
    if (png.readUInt32BE(16) !== WIDE) { this.scale *= WIDE / png.readUInt32BE(16); png = await take(); }
    return png;
  }
  /** Films `n` frames, each 1/60 s after the last. `cam` places the camera (without it the game has it); `each` runs before a frame. */
  async frames(n: number, cam?: ((i: number) => Cam) | null, each?: (i: number) => Promise<void>): Promise<void> {
    const began = Date.now();
    let drawing = 0, reading = 0, sending = 0;
    for (let i = 0; i < n; i += DRAFT) {
      if (each) await each(i);
      const from = Date.now();
      await this.page.evaluate(({ ms, cam }) => (window as unknown as W).film.step(ms, cam), { ms: FRAME_MS * DRAFT, cam: cam ? cam(i) : cam });
      drawing += Date.now() - from;
      if (this.bare) { const [read, sent] = await this.page.evaluate((url) => (window as unknown as W).film.send(url), this.url); reading += read; sending += sent; }
      else { await this.ready?.(); await this.write(await this.shot()); }
      if (this.failed) throw new Error(`ffmpeg failed for ${this.name}: ${this.failed}`);
      this.n++;
    }
    if (n >= 30) console.log(`${this.name}: ${n} frames, ${Math.round((Date.now() - began) * DRAFT / n)} ms each (${[drawing, reading, sending].map((ms) => Math.round(ms * DRAFT / n)).join(' + ')}: draw, read, send)`);
  }
  /** Films `n` frames of a watched game in which `turns` turns are fought one after the other, the first after `calm` frames. */
  async turns(turns: number, n: number, cam: (i: number) => Cam, calm = 50, gap = 6): Promise<void> {
    let next = calm;
    await this.frames(n, cam, async (i) => {
      if (!turns || i < next) return;
      turns--;
      const ms = await nextTurn(this.page);
      next = i + Math.ceil(ms / FRAME_MS) + gap;
      console.log(`${this.name}: a turn from frame ${i} to ${next - gap}`);
    });
  }
  /** Moves the pointer over `n` frames, as a hand would: it sets off, runs, and settles. */
  async glide(to: { x: number; y: number }, n = 36, cam?: ((i: number) => Cam) | null): Promise<void> {
    const from = this.at;
    await this.page.evaluate(() => { delete document.documentElement.dataset.parked; });
    await this.frames(n, cam, async (i) => { const e = gentle((i + 1) / n), arc = Math.sin(Math.PI * e) * Math.hypot(to.x - from.x, to.y - from.y) * 0.05; await this.page.mouse.move(from.x + (to.x - from.x) * e, from.y + (to.y - from.y) * e - arc); });
    this.at = to;
  }
  async press(cam?: ((i: number) => Cam) | null, button: 'left' | 'right' = 'left'): Promise<void> { await this.hold(cam, button); await this.release(button); }
  async hold(cam?: ((i: number) => Cam) | null, button: 'left' | 'right' = 'left'): Promise<void> { await this.page.mouse.down({ button }); await this.frames(5, cam); }
  async release(button: 'left' | 'right' = 'left'): Promise<void> { await this.page.mouse.up({ button }); }
  /** Scrolls the panel an element is in, over `n` frames, until the element's middle is `share` of the way down it. */
  async scroll(to: ReturnType<Page['locator']>, share: number, n = 36): Promise<void> {
    const way = await to.evaluate((el, share) => {
      let box = el.parentElement;
      while (box && !(box.scrollHeight > box.clientHeight + 1 && /auto|scroll/.test(getComputedStyle(box).overflowY))) box = box.parentElement;
      if (!box) return null;
      box.style.scrollBehavior = 'auto';
      (window as unknown as { scrolled: Element }).scrolled = box;
      const a = box.getBoundingClientRect(), b = el.getBoundingClientRect(), y = box.scrollTop;
      return { y, by: Math.max(0, Math.min(box.scrollHeight - box.clientHeight, y + b.top + b.height / 2 - a.top - share * a.height)) - y };
    }, share);
    if (way) await this.frames(n, null, async (i) => { await this.page.evaluate((y) => { (window as unknown as { scrolled: Element }).scrolled.scrollTop = y; }, way.y + way.by * gentle((i + 1) / n)); });
  }
  async still(name = this.name): Promise<void> {
    mkdirSync(join(OUT, 'stills'), { recursive: true });
    writeFileSync(join(OUT, 'stills', `${name}.png`), await this.shot());
  }
  async stop(): Promise<void> {
    const closed = new Promise<number | null>((done) => this.out.once('close', done));
    this.out.stdin!.end();
    const code = await closed;
    this.server.close();
    await this.cdp.detach().catch(() => undefined);
    if (code !== 0) throw new Error(`ffmpeg failed for ${this.name}: ${this.failed}`);
    console.log('clip', this.name, this.n, 'frames', (this.n / 60).toFixed(1), 's');
  }
}
export type Look = Omit<Cam, 'x' | 'y'> & { dx?: number; dy?: number };
export interface Watched {
  save: string; at: Hex; from: Look; to: Look; frames: number;
  /** The share of full speed the camera has at both ends. */
  ends?: number;
  /** How many turns of fighting to play one after the other, and after how many quiet frames. */
  turns?: number; calm?: number;
  /** Seconds that the map lives on before the film starts, to begin at a moment when no caravan sets out or arrives (#4440). */
  wait?: number;
  /** Hides the border lines. Never hide a unit, a town or an effect: these clips show the running game. */
  plain?: boolean;
}
/**
 * Films a game between AI empires, which the page opens as a spectator: the whole map is in sight, and the engine and the
 * AI play every turn themselves.
 */
export async function watched(page: Page, name: string, w: Watched): Promise<void> {
  await load(page, save(w.save));
  if (w.plain) await page.evaluate(() => (window as unknown as W).film.noBorders());
  const cam = ({ dx = 0, dy = 0, ...look }: Look) => over(w.at, look, dx, dy), path = move(cam(w.from), cam(w.to), w.frames, w.ends);
  await rehearse(page, path, w.frames, true);
  if (w.wait) await page.evaluate(async ({ steps, cam }) => { for (let i = 0; i < steps; i++) await (window as unknown as W).film.step(50, cam); }, { steps: Math.round(w.wait * 20), cam: path(0) });
  const film = await Film.start(page, name, true);
  await film.turns(w.turns ?? 0, w.frames, path, w.calm);
  await film.stop();
}

/** Waits until every picture in sight is ready to draw, so that none is blank for a frame. One out of sight may never load. */
export const pictures = (page: Page) => page.evaluate(() => Promise.all([...document.images].map((img) => {
  const b = img.getBoundingClientRect();
  if (!b.width || b.bottom < 0 || b.top > innerHeight || !img.checkVisibility()) return undefined;
  img.decoding = 'sync';
  return img.decode().catch(() => undefined);
})).then(() => undefined));
/** The middle of an element, for the pointer. */
export async function centre(loc: ReturnType<Page['locator']>): Promise<{ x: number; y: number }> {
  await expect(loc).toBeVisible();
  const b = (await loc.boundingBox())!;
  return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
}
/** Where a hex is on the page now. */
export const pagePoint = (page: Page, h: Hex) => page.evaluate((h) => {
  const p = (window as unknown as W).legatumMap.toScreen(h), b = document.querySelector('canvas.map-canvas')!.getBoundingClientRect();
  return { x: p.x + b.left, y: p.y + b.top };
}, h);
