// The map drawn by the Rust renderer, in place of MapCanvas, behind a dev flag (flag.ts). It shows the current view and
// pans and zooms; it takes no orders. If it cannot run, `onFail` puts the ordinary map back.
import { useEffect, useRef } from 'react';
import { hexToPixel } from '../hex';
import { useGame } from '../store';
import { HEX_SIZE } from '../map/grid';
import { clampCamera, emptyGesture, gestureStep, zoomCamera, type GestureEvent } from '../map/gestures';
import { worldBounds } from '../map/render';
import type { FromMap, ToMap } from './rustmap.worker';

type Camera = { x: number; y: number; zoom: number };

/** Before the first whole picture, this long without a word from the worker counts as stuck. */
const STUCK_MS = 20_000;
/** The same while the program downloads: 1.3 to 1.8 MB, and nothing is heard until all of it is here. */
const DOWNLOAD_MS = 120_000;

export default function RustMap({ webgl, onFail }: { webgl: boolean; onFail: () => void }) {
  const wrap = useRef<HTMLDivElement>(null);
  const camera = useRef<Camera>({ x: 0, y: 0, zoom: 0.9 });
  const look = useRef<() => void>(() => {});
  const send = useRef<(m: ToMap) => void>(() => {});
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
    canvas.setAttribute('aria-label', 'World map. Drag to pan, scroll or pinch to zoom.');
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
    worker.onmessage = ({ data }: MessageEvent<FromMap>) => {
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
    const hook = { camera: camera.current, redraw: () => look.current(), stats };
    (window as unknown as { legatumRustMap?: unknown }).legatumRustMap = hook;
    return () => {
      clearTimeout(stuck);
      document.removeEventListener('visibilitychange', heard);
      worker.terminate();
      resized.disconnect();
      canvas.remove();
      send.current = look.current = () => {};
    };
  }, [client, seat, eyes, view?.me, webgl, onFail]);

  // Only the filtered view the ordinary map draws from is handed over, never the game.
  useEffect(() => {
    if (view) send.current({ type: 'view', json: JSON.stringify(view) });
  }, [view, client, seat, eyes, webgl, onFail]);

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
    const step = (event: GestureEvent) => {
      const next = gestureStep(gesture, event, camera.current, size());
      gesture = next.state;
      if (next.camera === camera.current) return;
      Object.assign(camera.current, next.camera);
      look.current();
    };
    const down = (e: PointerEvent) => {
      box.setPointerCapture(e.pointerId);
      step({ type: 'down', id: e.pointerId, point: at(e), kind: e.pointerType, button: e.button, pathDrag: false });
    };
    const move = (e: PointerEvent) => step({ type: 'move', id: e.pointerId, point: at(e) });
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
    return () => {
      box.removeEventListener('pointerdown', down);
      box.removeEventListener('pointermove', move);
      box.removeEventListener('pointerup', up);
      box.removeEventListener('pointercancel', cancel);
      box.removeEventListener('wheel', wheel);
    };
  }, []);

  return <div ref={wrap} className="map-wrap" data-rust-map />;
}
