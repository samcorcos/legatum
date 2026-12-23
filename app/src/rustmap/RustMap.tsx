// The map drawn by the Rust renderer, in place of MapCanvas, behind a dev flag (flag.ts). It shows the current view,
// pans and zooms, and takes the map's orders: a click or tap selects, a tap previews a route and a second tap orders
// it, a right-click orders at once (input.ts). If it cannot run, `onFail` puts the ordinary map back.
import { useEffect, useRef } from 'react';
import { hexEq, hexToPixel, pixelToHex } from '../hex';
import { useGame } from '../store';
import type { Hex } from '../types';
import { HEX_SIZE } from '../map/grid';
import { clampCamera, emptyGesture, gestureStep, zoomCamera, type GestureEvent, type Point } from '../map/gestures';
import { worldBounds } from '../map/render';
import { observeHudLayout } from '../map/hudObserver';
import { MAP_ARIA_LABEL } from '../map/mapLabel';
import { setMapProjector } from '../map/screenPos';
import type { TapOrder } from '../map/tapOrders';
import { applyTap, selectAt, turnOf, type MapTap, type TapAsk } from './input';
import type { FromMap, ToMap } from './rustmap.worker';

type Camera = { x: number; y: number; zoom: number };

type Rect = { x: number; y: number; w: number; h: number };

/** Before the first whole picture, this long without a word from the worker counts as stuck. */
const STUCK_MS = 20_000;
/** The same while the program downloads: 1.3 to 1.8 MB, and nothing is heard until all of it is here. */
const DOWNLOAD_MS = 120_000;

/** `shell`: drawn under the phone-native shell, which marks a tile pick before taking it (as MapCanvas's `shell`). */
export default function RustMap({ webgl, onFail, shell = false }: { webgl: boolean; onFail: () => void; shell?: boolean }) {
  const wrap = useRef<HTMLDivElement>(null);
  const camera = useRef<Camera>({ x: 0, y: 0, zoom: 0.9 });
  const look = useRef<() => void>(() => {});
  const send = useRef<(m: ToMap) => void>(() => {});
  const ask = useRef<(json: string) => Promise<MapTap | null>>(async () => null);
  // A tap waiting for its second tap, the tile under the mouse, and whether the last pointer was a finger.
  const tap = useRef<TapOrder | null>(null);
  const hover = useRef<Hex | null>(null);
  const touch = useRef(false);
  const tell = useRef<() => void>(() => {});
  // The city banners as the worker last drew them (CSS px), which the hover cards keep clear of.
  const bannerRects = useRef<Rect[]>([]);
  const phone = useRef(shell);
  phone.current = shell;
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  const seen = useRef(view);
  seen.current = view;
  const focus = useGame((s) => s.focus);
  const client = useGame((s) => s.client);
  const seat = useGame((s) => s.seat);
  // Who is looking. Another player, or another game, gets a new worker: nothing painted for one may show to the next.
  const eyes = useGame((s) => (s.observer.active ? `observe ${s.observer.perspective}` : s.spectator.watching ? `watch ${s.spectator.perspective}` : 'play'));

  useEffect(() => {
    const box = wrap.current!;
    const dpr = window.devicePixelRatio || 1;
    const canvas = document.createElement('canvas');
    canvas.className = 'map-canvas';
    canvas.style.cssText = 'width: 100%; height: 100%';
    const pixels = () => ({ width: Math.max(1, Math.round(box.clientWidth * dpr)), height: Math.max(1, Math.round(box.clientHeight * dpr)) });
    Object.assign(canvas, pixels());
    box.append(canvas);
    let stuck: ReturnType<typeof setTimeout> | undefined;
    const fail = (why: unknown) => {
      clearTimeout(stuck);
      console.warn('The Rust map stopped:', why);
      onFail();
    };
    // A browser may refuse the worker or the canvas at once. Nothing else is set up yet, so these two are all there is to undo.
    let started: Worker | undefined;
    try {
      started = new Worker(new URL('./rustmap.worker.ts', import.meta.url), { type: 'module' });
      const offscreen = canvas.transferControlToOffscreen();
      started.postMessage({ type: 'start', canvas: offscreen, root: document.baseURI, dpr, webgl } satisfies ToMap, [offscreen]);
    } catch (why) {
      started?.terminate();
      canvas.remove();
      fail(why);
      return;
    }
    const worker = started;
    const post = (m: ToMap) => worker.postMessage(m);
    const stats = { backend: '', frames: 0, settled: false, drawMs: 0 };
    let [pictured, patience] = [false, STUCK_MS];
    const heard = () => {
      clearTimeout(stuck);
      // A hidden page draws nothing, so its silence means nothing.
      if (!pictured) stuck = setTimeout(() => (document.hidden ? heard() : fail('no picture')), patience);
    };
    heard();
    document.addEventListener('visibilitychange', heard);
    worker.onerror = (e) => {
      e.preventDefault(); // Handled here: not a crash of the page.
      fail(e.message);
    };
    const asked = new Map<number, (answer: MapTap | null) => void>();
    let asks = 0;
    worker.onmessage = ({ data }: MessageEvent<FromMap>) => {
      if (data.type === 'tapped') {
        asked.get(data.id)?.(data.answer ? (JSON.parse(data.answer) as MapTap) : null);
        asked.delete(data.id);
        return;
      }
      if (data.type === 'banners') {
        bannerRects.current = JSON.parse(data.json) as Rect[];
        return;
      }
      patience = data.type === 'downloading' ? DOWNLOAD_MS : STUCK_MS;
      if (data.type === 'drawn' && data.settled) pictured = true;
      heard();
      if (data.type === 'failed') fail(data.why);
      else if (data.type === 'ready') canvas.dataset.backend = stats.backend = data.backend;
      else if (data.type === 'drawn') {
        stats.frames++;
        stats.settled = data.settled;
        stats.drawMs += data.ms;
      }
    };
    send.current = post;
    ask.current = (json) => new Promise((answer) => {
      asked.set(++asks, answer);
      post({ type: 'tap', id: asks, json });
    });
    look.current = () => {
      if (seen.current) clampCamera(camera.current, worldBounds(seen.current), { w: box.clientWidth, h: box.clientHeight });
      const { x, y, zoom } = camera.current;
      stats.settled = false;
      post({ type: 'camera', x, y, zoom: zoom * dpr });
    };
    look.current();
    const resized = new ResizeObserver(() => post({ type: 'size', ...pixels() }));
    resized.observe(box);
    // For tests and measurements, as MapCanvas has one.
    const toScreen = (h: Hex) => {
      const p = hexToPixel(h, HEX_SIZE), c = camera.current;
      return { x: (p.x - c.x) * c.zoom + box.clientWidth / 2, y: (p.y - c.y) * c.zoom + box.clientHeight / 2 };
    };
    // Where a tile is in the viewport, for DOM overlays that point at the map (the advisor's ring).
    setMapProjector((h) => {
      const r = box.getBoundingClientRect(), p = toScreen(h);
      return { x: r.left + p.x, y: r.top + p.y, radius: HEX_SIZE * camera.current.zoom };
    });
    const hook = { camera: camera.current, redraw: () => look.current(), stats, toScreen };
    (window as unknown as { legatumRustMap?: unknown }).legatumRustMap = hook;
    return () => {
      clearTimeout(stuck);
      document.removeEventListener('visibilitychange', heard);
      worker.terminate();
      resized.disconnect();
      canvas.remove();
      setMapProjector(null);
      for (const answer of asked.values()) answer(null);
      send.current = look.current = () => {};
      ask.current = async () => null;
    };
  }, [client, seat, eyes, view?.me, webgl, onFail]);

  // Only the filtered view the ordinary map draws from is handed over, never the game.
  useEffect(() => {
    if (view) send.current({ type: 'view', json: JSON.stringify(view) });
  }, [view, client, seat, eyes, webgl, onFail]);

  // What the player has in hand: the worker draws its marks. A new selection, seat or turn drops a waiting tap.
  const orders = useGame((s) => s.orders[s.seat]);
  const selection = useGame((s) => s.selection);
  const mode = useGame((s) => s.mode);
  // The tile pickers and the aircraft picker: the worker draws what they offer.
  const improve = useGame((s) => s.improve);
  const place = useGame((s) => s.place);
  const air = useGame((s) => s.air);
  const errors = useGame((s) => s.errors[s.seat]);
  const airHeld = useGame((s) => s.airHeld);
  const turn = view?.turn;
  useEffect(() => {
    tap.current = null;
  }, [selection, seat, turn, mode]);
  useEffect(() => {
    tell.current = () => send.current({ type: 'turn', json: JSON.stringify(turnOf(useGame.getState(), tap.current, hover.current, touch.current)) });
    tell.current();
  }, [view, orders, selection, mode, improve, place, air, errors, airHeld, client, seat, eyes, webgl, onFail]);

  // The page's panels over the map, for the air rings' labels to keep clear of (MapCanvas's `panels`).
  useEffect(() => {
    const box = wrap.current!;
    const selector = '.game .panel, .game .vp, .game .report, .map-lenses, .advisor-card, .topbar, .d-chrome, .m-top, .m-shell .m-fl';
    return observeHudLayout(box, selector, () => {
      const o = box.getBoundingClientRect();
      const rects = [...document.querySelectorAll(selector)].map((e) => {
        const r = e.getBoundingClientRect();
        return { x: r.left - o.left, y: r.top - o.top, w: r.width, h: r.height };
      }).filter((r) => r.w > 0 && r.h > 0);
      send.current({ type: 'avoid', json: JSON.stringify(rects) });
    });
  }, [client, seat, eyes, view?.me, webgl, onFail]);

  useEffect(() => {
    if (!focus) return;
    Object.assign(camera.current, hexToPixel(focus.hex, HEX_SIZE));
    look.current();
  }, [focus]);

  useEffect(() => {
    const box = wrap.current!;
    let gesture = emptyGesture();
    const size = () => ({ w: box.clientWidth, h: box.clientHeight });
    const at = (e: MouseEvent) => {
      const r = box.getBoundingClientRect();
      return { x: e.clientX - r.left, y: e.clientY - r.top };
    };
    const hexAt = ({ x, y }: Point): Hex => {
      const c = camera.current;
      return pixelToHex(c.x + (x - box.clientWidth / 2) / c.zoom, c.y + (y - box.clientHeight / 2) / c.zoom, HEX_SIZE);
    };
    /** Ask the worker what a tap on `hex` does, and do it. `now` orders at once (a right-click, or a click in move or ranged mode). */
    const order = async (hex: Hex, now: boolean) => {
      const s = useGame.getState();
      const v = s.views?.[s.seat];
      if (!v || s.busy || hex.r < 0 || hex.r >= v.height) return;
      const question: TapAsk = { ...turnOf(s, tap.current, hover.current, touch.current), seat: s.seat, hex, now };
      const answer = await ask.current(JSON.stringify(question));
      // The game moved on while the worker thought: the answer is for another moment.
      const after = useGame.getState();
      if (!answer || after.views?.[after.seat] !== v || after.selection !== s.selection || after.orders !== s.orders) return;
      tap.current = applyTap(answer, hex, phone.current);
      tell.current();
    };
    const tapped = (point: Point, kind: string) => {
      const hex = hexAt(point);
      const { mode, pingMode } = useGame.getState();
      // A mouse selects with its left button, and orders with it only in move or ranged mode. Ping marks the tile.
      if (pingMode || (kind === 'mouse' && mode === 'normal')) selectAt(hex, phone.current);
      else void order(hex, kind === 'mouse');
    };
    const step = (event: GestureEvent) => {
      const next = gestureStep(gesture, event, camera.current, size());
      gesture = next.state;
      if (next.intent?.type === 'tap') tapped(next.intent.point, next.intent.kind);
      if (next.camera === camera.current) return;
      Object.assign(camera.current, next.camera);
      look.current();
    };
    const down = (e: PointerEvent) => {
      box.setPointerCapture(e.pointerId);
      touch.current = e.pointerType !== 'mouse';
      step({ type: 'down', id: e.pointerId, point: at(e), kind: e.pointerType, button: e.button, pathDrag: false });
    };
    const move = (e: PointerEvent) => {
      step({ type: 'move', id: e.pointerId, point: at(e) });
      if (e.pointerType !== 'mouse') return;
      // The route preview follows the mouse a tile at a time.
      const h = hexAt(at(e));
      if (hover.current && hexEq(hover.current, h)) return;
      hover.current = h;
      tell.current();
    };
    const leave = () => {
      if (!hover.current) return;
      hover.current = null;
      tell.current();
    };
    // A right-click orders at once, as on the ordinary map; a held finger's menu is the browser's to drop.
    const context = (e: MouseEvent) => {
      e.preventDefault();
      if (touch.current) return;
      void order(hexAt(at(e)), true);
    };
    const up = (e: PointerEvent) => step({ type: 'up', id: e.pointerId, point: at(e) });
    const cancel = (e: PointerEvent) => step({ type: 'cancel', id: e.pointerId });
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      // As MapCanvas: a trackpad pinch arrives as ctrl+wheel with small steps.
      Object.assign(camera.current, zoomCamera(camera.current, size(), at(e), at(e), Math.exp(-e.deltaY * (e.ctrlKey ? 0.012 : 0.0018))));
      look.current();
    };
    box.addEventListener('pointerdown', down);
    box.addEventListener('pointermove', move);
    box.addEventListener('pointerup', up);
    box.addEventListener('pointercancel', cancel);
    box.addEventListener('wheel', wheel, { passive: false });
    box.addEventListener('pointerleave', leave);
    box.addEventListener('contextmenu', context);
    return () => {
      box.removeEventListener('pointerdown', down);
      box.removeEventListener('pointermove', move);
      box.removeEventListener('pointerup', up);
      box.removeEventListener('pointercancel', cancel);
      box.removeEventListener('wheel', wheel);
      box.removeEventListener('pointerleave', leave);
      box.removeEventListener('contextmenu', context);
    };
  }, []);

  return <div ref={wrap} className="map-wrap" data-rust-map data-game-map tabIndex={-1} aria-label={MAP_ARIA_LABEL} />;
}
