// The engagement queue's camera and skip keys (#2097 Part 2; legatum-ui "Engagement queue"). While your fights play
// one at a time, the camera glides to each one only when it lies outside the central frame (QUEUE_SAFE_FRAME; its top
// edge is measured over the map below the fight strip) or a panel covers its tile or the 40 px around it (looked at again when the turn report opens), and never again once the player takes the map: a drag or click (which also skips), a zoom, or an armed order (a mode
// or a unit picked). A jump the game makes on its own (the advisor stands down while the queue plays) does not end
// it. After the last fight it glides back to the selected unit when that is off the map or under a panel (#4452). Esc or a map click or drag skips what is left; Space never does, it skips a unit.
import { useGame } from '../store';
import { visibleTilePoint } from '../celebrate/visibleTile';
import { fightsLeft, observerAnimElapsedMs } from '../observer';
import { tipOpen } from '../ui/Tip';
import { beatAt, QUEUE_SAFE_FRAME } from './combatFx';
import type { Pt } from './combatFx';
import { hexToPixel } from '../hex';
import { HEX_SIZE } from './grid';
import type { Box } from './placeCard';
import { glidePlace, glideShare } from './tableMotion';
import { forgetWholeMap, leaveWholeMap, useWholeMap } from './wholeMap';
import { panned, worldToScreen, type Camera } from './view';

type Anim = NonNullable<ReturnType<typeof useGame.getState>['anim']>;
export interface QueueCameraHost {
  canvas: HTMLElement;
  cam: Camera;
  /**
   * Starts a token-scoped queue glide on the map's camera driver, replacing any prior glide.
   * Returns a cancel function scoped to this glide; `done()` releases ownership on landing or early exit.
   */
  glide(run: (isActive: () => boolean, setRaf: (raf: number) => void, done: () => void) => void): () => void;
  redraw(): void;
  /** The panels over the map, in its own px: a fight under one of them is not seen. */
  covers(): Box[];
  /** How many times the player has moved the map by hand (a key, the minimap, a zoom, a drag). */
  moves(): number;
  /** Whether a card shows its own tile after the fights (a legendary moment, the Losses card): the map is its. */
  story(): boolean;
  /** Closes the hover card: the player is watching the fight, and only a mouse move brings a card back. */
  clearHover(): void;
}

/** How long a glide to the next fight takes (ms): within the beat's quiet opening (`BEAT_LEAD_MS`), so no blow lands on the way. */
export const GLIDE_MS = 380;

/** How long after the last fight the map goes back to the selected unit (ms): a card that shows its own tile is up by then. */
const BACK_MS = 100;

/** The least a fight keeps clear on every side (px): half the width of "Destroyed" at its smallest, and a little air. */
const LABEL_ROOM = 40;

/** The fight strip's least height (`.fight-strip` in celebrate.css), for the frame before it is drawn. */
const STRIP_MIN = 36;

/**
 * How much of the map's top the fight strip covers (px), given the map's own top and height on the page: down to the
 * strip's foot, or where it will be in the moment lane before it is drawn. Nothing for a strip in the lower half.
 */
function stripCover(top: number, height: number): number {
  const strip = document.querySelector('.fight-strip'), lane = document.querySelector('.moment-lane');
  const foot = strip ? strip.getBoundingClientRect().bottom : lane ? lane.getBoundingClientRect().top + STRIP_MIN : top;
  const cover = foot - top;
  return cover > 0 && cover < height / 2 ? cover : 0;
}

/** Follows the queue of `anim` on `host` until it ends; returns the cleanup. Nothing for a skipped queue. */
export function followQueue(anim: Anim, host: QueueCameraHost): () => void {
  const q = anim.plan?.queue;
  if (!q || q.skipped) return () => {};
  const { canvas, cam } = host;
  const { focus } = useGame.getState(), moves = host.moves();
  let taken = !!q.replay, shown = -1, frameId = 0;
  let cancelGlide = () => {};
  const releaseGlide = () => {
    const cancel = cancelGlide;
    cancelGlide = () => {};
    cancel();
  };
  /** When the last glide ends: a fight is judged where it stands, not on the way there. */
  let landed = 0;
  const take = () => {
    taken = true;
    releaseGlide();
  };
  const skip = () => {
    take();
    useGame.getState().skipFights();
  };
  // An Option press only leans or turns the 3D table: the fights go on.
  const press = (e: PointerEvent) => { if (!(cam.table && e.altKey)) skip(); };
  // Esc does one thing (#2428). One that closed something over the map (`handleOverlayKey`), or is about to close a
  // tooltip, a dialog or the open Lens sheet (wherever focus is), or is typed in a text field, leaves the fights playing. Otherwise, while fights are left to
  // play (the strip need not be up yet), it is the strip's Skip: the game does not also clear the selection, and
  // focus goes back to the map from a control, as the game's own Esc would send it, so the next Esc is the game's.
  const key = (e: KeyboardEvent) => {
    if (e.key !== 'Escape' || e.repeat || e.isComposing || e.defaultPrevented) return;
    if (tipOpen() || document.querySelector('dialog[open], [data-game-overlay], .map-lenses[data-open="true"]')) return;
    const target = e.target instanceof HTMLElement ? e.target : null;
    if (target?.closest('input, textarea, select, [contenteditable=""], [contenteditable="true"]')) return;
    if (useGame.getState().anim !== anim || !fightsLeft(anim)) return;
    e.preventDefault();
    e.stopPropagation();
    const map = document.querySelector<HTMLElement>('[data-game-map]');
    if (map && target && target !== map && target !== document.body) map.focus({ preventScroll: true });
    skip();
  };
  const unsubscribe = useGame.subscribe((s, p) => {
    if (s.mode !== p.mode || (s.selection && s.selection !== p.selection)) take();
    // An opened report can cover the fight on stage: look at it again.
    if (s.reportOpen && !p.reportOpen) shown = -1;
  });
  /** From the whole map, a fight is seen at the zoom the player was playing at (`wholeMap.ts`). */
  const near = () => ({ ...cam, zoom: useWholeMap.getState().zoom ?? cam.zoom });
  const glideTo = (p: Pt) => {
    releaseGlide();
    const to = { ...p, zoom: near().zoom };
    leaveWholeMap();
    const t0 = performance.now();
    landed = t0 + GLIDE_MS;
    cancelGlide = host.glide((isActive, setRaf, done) => {
      // Only now: whatever moved the view until here has been stopped.
      const start = { x: cam.x, y: cam.y, zoom: cam.zoom };
      const step = (now: number) => {
        if (!isActive()) return;
        if (taken) {
          cancelGlide = () => {};
          done();
          return;
        }
        const k = Math.min(1, Math.max(0, now - t0) / GLIDE_MS);
        const e = glideShare(k, !!cam.table);
        Object.assign(cam, glidePlace(start, to, e));
        host.redraw();
        if (k < 1) setRaf(requestAnimationFrame(step));
        else {
          cancelGlide = () => {};
          forgetWholeMap();
          done();
        }
      };
      setRaf(requestAnimationFrame(step));
    });
  };
  /** The fights are over: back to the selected unit, unless it can be seen or the player asked for another place meanwhile. */
  const goBack = () => {
    const s = useGame.getState(), sel = s.selection;
    const at = sel?.kind === 'unit' ? s.views?.[s.seat]?.units.find((u) => u.id === sel.id)?.pos : undefined;
    const r = canvas.getBoundingClientRect();
    if (taken || s.focus !== focus || host.story() || !at || !r.width) return;
    const p = hexToPixel(at, HEX_SIZE), { x, y } = worldToScreen(cam, r.width, r.height, p.x, p.y);
    const view = near(), covers = host.covers(), room = HEX_SIZE * view.zoom, area = { left: 0, top: 0, right: r.width, bottom: r.height };
    // Seen: its whole tile is on the screen, and no panel is over its middle.
    if (view.zoom === cam.zoom && x >= room && x <= r.width - room && y >= room && y <= r.height - room && !covers.some((b) => x > b.left && x < b.right && y > b.top && y < b.bottom)) return;
    const mid = { x: r.width / 2, y: r.height / 2 };
    const to = visibleTilePoint(mid, room * 2.5, area, covers) ?? visibleTilePoint(mid, room, area, covers) ?? mid;
    glideTo(panned({ ...view, ...p }, { w: r.width, h: r.height }, mid, to));
  };
  const tick = () => {
    if (useGame.getState().anim !== anim) return;
    if (host.moves() !== moves) take();
    const t = observerAnimElapsedMs(anim, performance.now());
    const k = beatAt(q, t);
    if (!taken && k >= 0 && k !== shown && performance.now() >= landed) {
      shown = k;
      host.clearHover();
      const r = canvas.getBoundingClientRect(), p = q.beats[k].center;
      const mid = { x: r.width / 2, y: r.height / 2 };
      const { x: sx, y: sy } = worldToScreen(cam, r.width, r.height, p.x, p.y), view = near();
      // A fight just under the strip would show its damage figures behind it (#2428): the frame's top edge is
      // measured over the map below the strip. Its other edges stay where they were.
      const cover = stripCover(r.top, r.height), m = (1 - QUEUE_SAFE_FRAME) / 2;
      const mx = r.width * m, top = cover + (r.height - cover) * m, foot = r.height * (1 - m);
      // Inside the frame, a panel (the turn dock, the minimap, an open unit card) can still cover the fight's tile.
      // Zoomed out, its words ("Destroyed") are wider than the tile.
      const room = Math.max(LABEL_ROOM, HEX_SIZE * view.zoom), area = { left: 0, top: 0, right: r.width, bottom: r.height }, covers = host.covers();
      const covered = covers.some((b) => sx + room > b.left && sx - room < b.right && sy + room > b.top && sy - room < b.bottom);
      const outside = view.zoom !== cam.zoom || sx < mx || sx > r.width - mx || sy < top || sy > foot;
      if (r.width && (covered || outside)) {
        // To the middle of the map, or the clear spot nearest it when a panel covers that too (of two about as near,
        // the one on the fight's side): with room for the tiles around the fight, or as much as the panels leave.
        // With no clear spot at all, only a fight outside the frame moves.
        const clear = (tiles: number) => visibleTilePoint(mid, room * tiles, area, covers, { x: sx, y: sy });
        const to = clear(2.5) ?? clear(2) ?? clear(1) ?? (outside ? mid : null);
        if (to) glideTo(panned({ ...view, ...p }, { w: r.width, h: r.height }, mid, to));
      }
    }
    if (t < q.end + BACK_MS) frameId = requestAnimationFrame(tick);
    else goBack();
  };
  frameId = requestAnimationFrame(tick);
  canvas.addEventListener('pointerdown', press);
  canvas.addEventListener('wheel', take);
  window.addEventListener('keydown', key, true);
  return () => {
    cancelAnimationFrame(frameId);
    releaseGlide();
    unsubscribe();
    canvas.removeEventListener('pointerdown', press);
    canvas.removeEventListener('wheel', take);
    window.removeEventListener('keydown', key, true);
  };
}
