// The flat marks of the 3D table (borders, tints, ranges, the selection): one picture of the land in view and a
// little round it, laid on the ground by the renderer. Painted again only when a mark changes or the view leaves it.
import { tileIndex } from '../hex';
import { empireZoomOn, farZoom, nearZoom } from './empire';
import { HEX_SIZE, isFar } from './grid';
import { drawTablePage, worldBounds, type RenderInput } from './render';
import { groundInView } from './view';
import { wonderArtEpoch } from './wonderArt';

export interface PageHost {
  install_page(canvas: HTMLCanvasElement, left: number, top: number, width: number, height: number): void;
  /** A page that comes in parts while another shows, and pages kept to show again. */
  begin_page?(w: number, h: number): void;
  page_part?(canvas: HTMLCanvasElement, x: number, y: number): void;
  /** `show`: it takes the place of the one that shows. */
  finish_page?(slot: number, left: number, top: number, width: number, height: number, show: boolean): void;
  /** Lay the coming page on the board without keeping it in a slot, so later same-size updates reuse its texture. */
  take_page?(left: number, top: number, width: number, height: number): void;
  keep_page?(slot: number): void;
  show_page?(slot: number): void;
}

interface Box { left: number; top: number; right: number; bottom: number }

/** Land painted past the edge of the view, as a share of what is in view, so a short pan needs no new page. */
const MARGIN = 0.25;
/** The page stretches this far in a zoom before it is painted again at the new size. */
const STRETCH = 1.25;
/** Device px on a page: past this it is painted coarser. */
const MOST_PX = 4096 * 4096, MOST_SIDE = 8192;

/** The land the page must cover for this view, and no more than the map has. */
export function landInView(input: Pick<RenderInput, 'view' | 'cam' | 'width' | 'height'>, margin = 0): Box {
  const corners = groundInView(input.cam, { w: input.width, h: input.height }), b = worldBounds(input.view);
  const xs = corners.map((p) => p.x), ys = corners.map((p) => p.y);
  const left = Math.min(...xs), right = Math.max(...xs), top = Math.min(...ys), bottom = Math.max(...ys);
  const mx = (right - left) * margin, my = (bottom - top) * margin;
  return {
    left: Math.max(b.minX - HEX_SIZE, left - mx), top: Math.max(b.minY - HEX_SIZE, top - my),
    right: Math.min(b.maxX + HEX_SIZE, right + mx), bottom: Math.min(b.maxY + HEX_SIZE, bottom + my),
  };
}

/** Everything the page shows, but for where the view is. */
function marksOf(input: RenderInput): unknown[] {
  const { view } = input, unit = input.selectedUnit === null ? undefined : view.units.find((u) => u.id === input.selectedUnit);
  // Where a Settler would found its city: the only mark on the page that follows the route.
  const end = unit?.kind !== 'Settler' ? null : input.pendingMarks.get(unit.id) === 'found' ? unit.pos : input.path?.at(-1)?.hex;
  return [
    view, input.selectedUnit, input.selectedAir, input.selectedCity, input.unitPos.size > 0, !!unit && input.unitPos.has(unit.id),
    end ? tileIndex(end, view.width, view.height) : -1, input.rangedTiles, input.reachFrom, input.territory, input.improve, input.place,
    input.goalPreview, input.lens, input.lensTiles, input.overlays, input.tileBuys, input.air, input.moments?.hold.sig ?? '', input.dpr, wonderArtEpoch(), [...input.modeledWonders ?? []].join(),
  ];
}

/** The page a view needs: which land it covers, at which zoom it is painted, and how many device px make it up. */
interface Laid { box: Box; zoom: number; w: number; h: number; dpr: number; marks: unknown[] }
/** A page that is painted part by part. `keep` stores it in `slot` for the Empire map; otherwise it replaces the shown page directly. */
interface Job { slot: number; page: Laid; input: RenderInput; next: number; keep: boolean }
/** The pages kept while the map can turn into the Empire map: one for the view, and one of the whole map for the change. */
const NEAR = 0, WHOLE = 1;
/** Device px along a side of a part. Each takes around 1 to 1.5 ms to draw and copy on integrated Linux graphics, so several fit in a small budget. */
const PART = 448;
/** Milliseconds spent painting `PART`-sized tiles in one frame or idle tick during a tiled zoom repaint. */
const PART_MS = 4;
/** Idle delay before the background timer takes over a tiled zoom repaint once camera frames stop arriving. */
const ZOOM_IDLE_MS = 60;
/** While another page is on its way, the last one may stretch this far. */
const LOOSE = 1.6;
/** Marks that stood still this long, in ms, are worth a page ahead of time. */
const CALM_MS = 400;

export class TablePage {
  private readonly canvas = document.createElement('canvas');
  /** The page that shows. */
  private page: Laid | null = null;
  private readonly frequentReads: boolean;
  /** Pages painted, for tests and timing. */
  painted = 0;

  // The rest is for the way to the Empire map (`empire.ts`). There a page is painted ahead and in parts, because a whole one
  // holds up the browser for a tenth of a second or more.
  private readonly kept: [Laid | null, Laid | null] = [null, null];
  private shown = -1;
  private job: Job | null = null;
  private readonly part = document.createElement('canvas');
  private timer: ReturnType<typeof setTimeout> | undefined;
  private wasAhead = false;
  private last = { zoom: 0, share: 0, marks: [] as unknown[], since: 0 };
  /** The most recent view seen in `!ahead` mode, so an idle tick after zoom stops can drop an outdated job. */
  private latest: { input: RenderInput; marks: unknown[] } | null = null;
  /** `redraw`: a page painted between frames is ready to show. `failed`: painting one threw an error, which no frame can catch. */
  constructor(map: HTMLCanvasElement, private readonly redraw: () => void = () => {}, private readonly failed: (why: unknown) => void = () => {}) {
    // Chromium on Linux copies through main memory. On Linux Intel the hint cut first-zoom gaps
    // from 342–370 to 200 ms. On macOS it replaced a direct copy and raised gaps from 23–27 to 95–113 ms (#4904).
    this.frequentReads = /X11; Linux/.test(navigator.userAgent) &&
      map.getContext('webgpu')?.getConfiguration?.()?.device.adapterInfo?.vendor === 'intel';
  }

  /** Paints and hands over the page if the last one no longer serves. Returns whether it did. */
  update(input: RenderInput, host: PageHost): boolean {
    const ahead = empireZoomOn() && !!host.begin_page;
    // The view opened, or locked again: the other way of painting keeps its own pages.
    if (ahead !== this.wasAhead) { this.forget(); this.wasAhead = ahead; }
    if (ahead) return this.ahead(input, host as Required<PageHost>);
    const marks = marksOf(input);
    // Only use tiled zoom repaints where full-canvas reads are slow (Linux + Intel); direct GPU copies stay synchronous.
    const canPart = this.frequentReads && !!host.begin_page && !!host.page_part && !!host.take_page;
    if (!canPart) {
      if (serves(this.page, input, marks, STRETCH)) return false;
      return !!this.paint(laid(input, marks, false), input, host);
    }
    const parts = host as Required<PageHost>;
    const { zoom } = input.cam;
    const zooms = this.last.zoom !== 0 && zoom !== this.last.zoom, nearer = zoom > this.last.zoom;
    this.last = { zoom, share: 0, marks, since: same(marks, this.last.marks) ? this.last.since : performance.now() };
    this.latest = { input, marks };
    if (serves(this.page, input, marks, STRETCH)) {
      if (this.job) this.cancelJob();
      return false;
    }
    // Keep the current page up to LOOSE stretch (1.6x) while building the sharper one in timed tile batches;
    // past LOOSE, or if marks or covered land changed, repaint synchronously immediately.
    if (serves(this.page, input, marks, LOOSE)) {
      const staleJob = this.job && (!same(this.job.page.marks, marks) || !serves(this.job.page, input, marks, zooms ? LOOSE : STRETCH));
      if (staleJob) this.cancelJob();
      if (!this.job) this.startZoomJob(parts, input, marks, zooms ? zoom * (nearer ? 1.15 : 0.87) : zoom);
      if (this.job) {
        this.stepBudget(parts);
        if (this.job) this.later(parts, ZOOM_IDLE_MS);
      }
      return false;
    }
    this.cancelJob();
    return !!this.paint(laid(input, marks, false), input, parts);
  }

  private startZoomJob(host: Required<PageHost>, input: RenderInput, marks: unknown[], targetZoom: number) {
    const next = laid(input, marks, false, targetZoom);
    if (!next) return;
    this.shown = NEAR;
    this.job = { slot: NEAR, page: next, input, next: 0, keep: false };
    host.begin_page(next.w, next.h);
  }

  private stepBudget(host: Required<PageHost>) {
    const started = performance.now();
    do { this.step(host); } while (this.job && performance.now() - started < PART_MS);
  }

  private cancelJob() {
    clearTimeout(this.timer);
    this.timer = undefined;
    this.job = null;
  }

  private paint(page: Laid | null, input: RenderInput, host: PageHost): Laid | null {
    if (!page) return null;
    const { box, zoom, w, h, dpr } = page;
    this.canvas.width = w;
    this.canvas.height = h;
    const ctx = this.frequentReads ? this.canvas.getContext('2d', { willReadFrequently: true }) : this.canvas.getContext('2d');
    if (!ctx) throw new Error('No canvas for the marks on the land');
    const cam = { x: (box.left + box.right) / 2, y: (box.top + box.bottom) / 2, zoom };
    drawTablePage(ctx, { ...input, cam, width: (box.right - box.left) * zoom, height: (box.bottom - box.top) * zoom, dpr });
    host.install_page(this.canvas, box.left, box.top, box.right - box.left, box.bottom - box.top);
    this.painted++;
    return this.page = page;
  }

  private ahead(input: RenderInput, host: Required<PageHost>): boolean {
    const { zoom } = input.cam, share = input.cam.table?.empire ?? 0, marks = marksOf(input), now = performance.now(), last = this.last;
    const zooms = last.zoom !== 0 && zoom !== last.zoom, nearer = zoom > last.zoom;
    this.last = { zoom, share, marks, since: same(marks, last.marks) ? last.since : now };
    if (this.job && !same(this.job.page.marks, marks)) this.job = null;
    if (this.job) this.step(host);
    const show = (slot: number) => { if (this.shown !== slot) { host.show_page(slot); this.shown = slot; } return false; };
    const at = (slot: number, page: Laid | null) => {
      if (!this.paint(page, input, host)) return false;
      host.keep_page(slot);
      this.kept[slot] = page;
      this.shown = slot;
      if (this.job?.slot === slot) this.job = null;
      return true;
    };
    const near = this.kept[NEAR], whole = same(this.kept[WHOLE]?.marks, marks) && this.kept[WHOLE]!.zoom === wholeZoom(input);
    const start = (slot: number, page: Laid | null) => {
      if (!page || this.job) return;
      this.job = { slot, page, input, next: 0, keep: true };
      host.begin_page(page.w, page.h);
      this.later(host);
    };
    if (share > 0) {
      // On the way back the page for the 3D map is begun before it is needed.
      if (zooms && nearer && share < 0.4 && !serves(near, { ...input, cam: { ...input.cam, zoom: nearZoom(farOf(input)) * 1.1 } }, marks, STRETCH)) start(NEAR, laid(input, marks, false, nearZoom(farOf(input)) * 1.15));
      return whole ? show(WHOLE) : at(WHOLE, laid(input, marks, true));
    }
    if (serves(near, input, marks, STRETCH)) {
      // Nothing moves and nothing has changed for a while: the time to paint the page for the change.
      if (!whole) {
        if (!zooms && now - this.last.since >= CALM_MS) start(WHOLE, laid(input, marks, true));
        else if (!this.timer) this.later(host);
      }
      return show(NEAR);
    }
    const loose = serves(near, input, marks, LOOSE);
    // The page of the whole map stands in while the player zooms, and until the one for this view is ready.
    if (!loose && !(whole && (zooms || this.shown === WHOLE))) return at(NEAR, laid(input, marks, false));
    // Close to the change on the way out, no page for the view would last.
    if (!whole || !zooms || nearer || zoom > nearZoom(farOf(input)) * 1.45) start(NEAR, laid(input, marks, false, zooms ? zoom * (nearer ? 1.15 : 0.87) : zoom));
    return show(loose ? NEAR : WHOLE);
  }

  /** Goes on with the page between frames, while the map stands still. */
  private later(host: Required<PageHost>, delay?: number) {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.timer = undefined;
      if (!this.job) return this.redraw();
      // Zoom has stopped: if an unkept zoom job can no longer serve the final view sharply, drop it and paint the right one.
      if (!this.job.keep && this.latest && !serves(this.job.page, this.latest.input, this.latest.marks, STRETCH)) {
        this.job = null;
        this.startZoomJob(host, this.latest.input, this.latest.marks, this.latest.input.cam.zoom);
        if (!this.job) return;
      }
      const { slot, keep } = this.job;
      try {
        if (keep) this.step(host);
        else this.stepBudget(host);
      } catch (why) {
        this.job = null;
        return this.failed(why);
      }
      if (this.job) this.later(host);
      // The page for the change waits until it is needed: the view has its own.
      else if (slot === NEAR || this.shown === slot) this.redraw();
    }, delay ?? (this.job ? (!this.job.keep ? 16 : 50) : CALM_MS));
  }

  /** Paints the next part, and lays the page down once it was the last. */
  private step(host: Required<PageHost>) {
    const job = this.job!, { page: { box, zoom, w, h, dpr }, input } = job, across = Math.ceil(w / PART);
    const x = job.next % across * PART, y = Math.floor(job.next / across) * PART, wide = Math.min(PART, w - x), high = Math.min(PART, h - y);
    this.part.width = wide;
    this.part.height = high;
    // Kept off the graphics chip: from there the browser would have to wait for the frames under way to get it back.
    const ctx = this.part.getContext('2d', { willReadFrequently: true });
    if (!ctx) throw new Error('No canvas for the marks on the land');
    const px = 1 / (dpr * zoom), cam = { x: box.left + (x + wide / 2) * px, y: box.top + (y + high / 2) * px, zoom };
    drawTablePage(ctx, { ...input, cam, width: wide / dpr, height: high / dpr, dpr });
    host.page_part(this.part, x, y);
    if (++job.next < across * Math.ceil(h / PART)) return;
    clearTimeout(this.timer);
    this.timer = undefined;
    this.job = null;
    if (job.keep) {
      host.finish_page(job.slot, box.left, box.top, box.right - box.left, box.bottom - box.top, this.shown === job.slot);
      this.kept[job.slot] = job.page;
    } else {
      host.take_page(box.left, box.top, box.right - box.left, box.bottom - box.top);
      this.page = job.page;
    }
    this.painted++;
  }

  /** Every page is painted anew: the board holds another seat or map and has let go of them, or the way of painting changes. */
  forget() {
    clearTimeout(this.timer);
    this.timer = undefined;
    this.job = this.page = this.latest = null;
    this.kept[NEAR] = this.kept[WHOLE] = null;
    this.shown = -1;
  }

  /** The canvas can hold 64 MB, so it goes back at once, and does not wait for the browser to tidy up. */
  dispose() {
    clearTimeout(this.timer);
    this.job = this.latest = null;
    this.canvas.width = this.canvas.height = this.part.width = this.part.height = 0;
  }
}

const same = (a: unknown[] | undefined, b: unknown[]) => !!a && a.length === b.length && a.every((v, i) => v === b[i]);
/** The Empire map as it is with north up: a page for the whole change does not follow the heading. */
const farOf = (input: RenderInput) => farZoom(input.view, { w: input.width, h: input.height });
const wholeZoom = (input: RenderInput) => { const far = farOf(input); return Math.sqrt(far * nearZoom(far)); };

/** Whether a page still shows this view well: its marks, its land, and a zoom no more than `stretch` from its own. */
function serves(page: Laid | null, input: RenderInput, marks: unknown[], stretch: number): boolean {
  if (!page || !same(page.marks, marks)) return false;
  const { zoom } = input.cam, need = landInView(input), { box } = page;
  return zoom <= page.zoom * stretch && zoom >= page.zoom / stretch && isFar(HEX_SIZE * zoom) === isFar(HEX_SIZE * page.zoom) &&
    need.left >= box.left && need.top >= box.top && need.right <= box.right && need.bottom <= box.bottom;
}

/** The page for this view, painted for `zoom`, or the one of the whole map: it serves the change to the Empire map from end to end, so that no line changes its width. */
function laid(input: RenderInput, marks: unknown[], whole: boolean, zoom = whole ? wholeZoom(input) : input.cam.zoom): Laid | null {
  const b = worldBounds(input.view), box = whole ? { left: b.minX - HEX_SIZE, top: b.minY - HEX_SIZE, right: b.maxX + HEX_SIZE, bottom: b.maxY + HEX_SIZE } : landInView(input, MARGIN);
  const w = (box.right - box.left) * zoom, h = (box.bottom - box.top) * zoom;
  if (!(w > 0 && h > 0)) return null;
  const dpr = Math.min(input.dpr * (whole ? 1.27 : 1), Math.sqrt(MOST_PX / (w * h)), MOST_SIDE / w, MOST_SIDE / h);
  return { box, zoom, w: Math.max(1, Math.round(w * dpr)), h: Math.max(1, Math.round(h * dpr)), dpr, marks };
}
