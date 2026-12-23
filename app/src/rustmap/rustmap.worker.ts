// Draws the Rust map on the page's canvas. All of it runs here, painting included, so the page never waits for it.
import { artUrl, listedArt } from './art';

export type ToMap =
  | { type: 'start'; canvas: OffscreenCanvas; root: string; dpr: number; webgl: boolean }
  | { type: 'view'; json: string }
  | { type: 'size'; width: number; height: number }
  /** The world point in the middle of the canvas, and device px per world px. */
  | { type: 'camera'; x: number; y: number; zoom: number }
  /** What the player has in hand (`Turn` in input.ts, as JSON): the marks and the banners' fade follow it. */
  | { type: 'turn'; json: string }
  /** The lens and overlays (`Lens` in `crates/painted-map-web`, as JSON: the Settle lens's sites, Yields on or off). */
  | { type: 'lens'; json: string }
  /** The page's panels over the map (CSS px from its top left, as JSON `{x, y, w, h}[]`): the air rings' labels keep clear. */
  | { type: 'avoid'; json: string }
  /** What a tap does (`TapAsk` in input.ts, as JSON); answered with `tapped` and the same id. */
  | { type: 'tap'; id: number; json: string };
export type FromMap =
  | { type: 'downloading' | 'loading' }
  | { type: 'ready'; backend: string }
  | { type: 'drawn'; settled: boolean; ms: number }
  | { type: 'failed'; why: string }
  /** `legatum_client::map_tap::MapTap` as JSON, or null before the map is made. */
  | { type: 'tapped'; id: number; answer: string | null }
  /** The city banners as the last frame drew them (JSON `{x, y, w, h}[]`, CSS px), sent when they move. */
  | { type: 'banners'; json: string }
  /** The tiles where a click picks (JSON `{q, r}[]`: lit picker tiles and air targets), sent when they change. */
  | { type: 'picks'; json: string };

interface RustMap {
  show(view: string): void;
  resize(width: number, height: number): void;
  draw(x: number, y: number, zoom: number): boolean;
  paint(): boolean;
  backend(): string;
  turn(json: string): void;
  lens(json: string): void;
  avoid(json: string): void;
  banners(): string;
  picks(): string;
  tap(json: string): string;
}
interface Package {
  default(): Promise<unknown>;
  RustMap: { create(canvas: OffscreenCanvas, dpr: number, webgl: boolean, listed: string[], read: (path: string) => Uint8Array | undefined, lost: (why: string) => void): Promise<RustMap> };
}
// A glob, so the app builds without the package (scripts/build-rustmap.sh makes it).
const packages = import.meta.glob<Package>('../rustmap-pkg/legatum_rustmap.js');

/** Painting done between two frames, at most (one chunk can take longer). */
const PAINT_MS = 8;

let map: RustMap | null = null;

const page = self as unknown as { postMessage(m: FromMap): void; onmessage: ((e: MessageEvent<ToMap>) => void) | null };
const fail = (e: unknown) => {
  map = null;
  page.postMessage({ type: 'failed', why: String(e) });
};

/** One art file's bytes, now: the renderer decodes art as it first paints it, and a worker may wait for a file. */
function readArt(root: string, path: string): Uint8Array | undefined {
  page.postMessage({ type: 'loading' });
  const url = artUrl(path, root);
  // Vite puts small files in the code, and the hosted page may not fetch a data: address.
  const inline = /^data:[^,]*?(;base64)?,(.*)$/s.exec(url);
  if (inline) return inline[1] ? Uint8Array.from(atob(inline[2]), (c) => c.charCodeAt(0)) : new TextEncoder().encode(decodeURIComponent(inline[2]));
  const request = new XMLHttpRequest();
  request.open('GET', url, false);
  request.responseType = 'arraybuffer';
  request.send();
  return request.status === 200 ? new Uint8Array(request.response as ArrayBuffer) : undefined;
}

let camera: { x: number; y: number; zoom: number } | null = null;
let waiting = false;
let banners = '';
let picks = '[]';

function wake() {
  if (waiting || !map || !camera) return;
  waiting = true;
  requestAnimationFrame(frame);
}

function frame() {
  waiting = false;
  if (!map || !camera) return;
  try {
    const start = performance.now();
    const settled = map.draw(camera.x, camera.y, camera.zoom);
    const drawn = performance.now();
    page.postMessage({ type: 'drawn', settled, ms: drawn - start });
    const now = map.banners();
    if (now !== banners) page.postMessage({ type: 'banners', json: (banners = now) });
    if (settled) return;
    while (map.paint() && performance.now() - drawn < PAINT_MS);
    wake();
  } catch (e) {
    fail(e);
  }
}

// Messages wait for the map to be made, in order.
let made: Promise<void> = Promise.resolve();
page.onmessage = ({ data }) => {
  made = made.then(() => handle(data)).catch(fail);
};

async function handle(m: ToMap) {
  if (m.type === 'start') {
    const load = Object.values(packages)[0];
    if (!load) throw new Error('The Rust map is not in this build (scripts/build-rustmap.sh)');
    const pkg = await load();
    page.postMessage({ type: 'downloading' });
    await pkg.default();
    page.postMessage({ type: 'loading' });
    m.canvas.addEventListener('webglcontextlost', () => fail('WebGL context lost'));
    map = await pkg.RustMap.create(m.canvas, m.dpr, m.webgl, listedArt, (path) => readArt(m.root, path), fail);
    page.postMessage({ type: 'ready', backend: map.backend() });
  } else if (m.type === 'view') map?.show(m.json);
  else if (m.type === 'size') map?.resize(m.width, m.height);
  else if (m.type === 'turn') {
    map?.turn(m.json);
    const now = map?.picks() ?? '[]';
    if (now !== picks) page.postMessage({ type: 'picks', json: (picks = now) });
  }
  else if (m.type === 'lens') map?.lens(m.json);
  else if (m.type === 'avoid') map?.avoid(m.json);
  else if (m.type === 'tap') {
    page.postMessage({ type: 'tapped', id: m.id, answer: map ? map.tap(m.json) : null });
    return;
  } else camera = m;
  wake();
}
