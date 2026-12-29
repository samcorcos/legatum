import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { declaredWarTeams, hideUnmetLandmarks, unmetTeam, withDeclaredWars } from '../empires';
import { shallow } from 'zustand/shallow';
import { knownBounds } from './knownBounds';
import { isReadOnlyObserver, useGame } from '../store';
import type { PlayerView } from '../types';
import { playerColor } from '../theme';
import { centerOnWorld, mapViewport, onMapCamera } from './camera';
import { TableControls } from './TableControls';
import { MAP_STYLES, mapPlayerColor } from './style';
import { pingsFor } from '../teamPing';
import { onTurnPrepare } from '../turnPrep';
import './minimap.css';
import { useCityAlarms } from '../ui/useCityAlarms';
import { cityNear, drawMinimapBase, drawMinimapOverlay, minimapLayout, miniToWorld, type MinimapInk, type MinimapLayout } from './minimapView';

// Civ-style minimap: the whole map at small scale, from the viewer's knowledge only. Desktop and
// tablet get a corner panel under the turn dock (or beside it where the bottom row is free); the
// phone shell draws the same map in its world map sheet. See map/minimap.ts for what is drawn.

const COLLAPSED_KEY = 'legatum.minimap.collapsed';

function readCollapsed(): boolean {
  try { return globalThis.localStorage?.getItem(COLLAPSED_KEY) === '1'; } catch { return false; }
}
function writeCollapsed(v: boolean) {
  try { globalThis.localStorage?.setItem(COLLAPSED_KEY, v ? '1' : '0'); } catch { /* storage blocked */ }
}

const INK: MinimapInk = { dark: '#2b2419', light: '#fffaf0' };

/** The map hands focus back to itself, so keyboard shortcuts keep working after a minimap click. */
function returnFocusToMap() {
  document.querySelector<HTMLElement>('[data-game-map]')?.focus({ preventScroll: true });
}

interface CanvasProps {
  view: PlayerView;
  maxW: number;
  maxH: number;
  /** Called with a world point: every step of a drag, then once more with `done` on release (`smooth` on click, false during drag). */
  onPick(x: number, y: number, done: boolean, smooth: boolean): void;
  label: string;
}

function isMinimapBaseLost(c: HTMLCanvasElement): boolean {
  if (c.width === 0 || c.height === 0) return true;
  const ctx = c.getContext('2d') as (CanvasRenderingContext2D & { isContextLost?: () => boolean }) | null;
  return !ctx || (typeof ctx.isContextLost === 'function' && ctx.isContextLost());
}

function isMinimapBaseBlank(c: HTMLCanvasElement): boolean {
  if (isMinimapBaseLost(c)) return true;
  try {
    const ctx = c.getContext('2d');
    if (!ctx) return true;
    return ctx.getImageData(c.width >> 1, c.height >> 1, 1, 1).data[3] < 255;
  } catch {
    return true;
  }
}

function liveLayout(view: PlayerView, maxW: number, maxH: number, observer: boolean) {
  return minimapLayout(view, maxW, maxH, observer || view.finished ? undefined : knownBounds(view, false));
}

const MAX_BASE_RETRIES = 2;

function minimapBase(view: PlayerView, layout: MinimapLayout, dpr: number): { canvas: HTMLCanvasElement; drawn: boolean } {
  const c = document.createElement('canvas');
  c.width = Math.round(layout.w * dpr);
  c.height = Math.round(layout.h * dpr);
  const ctx = c.getContext('2d') as (CanvasRenderingContext2D & { isContextLost?: () => boolean }) | null;
  const drawn = !!ctx && c.width > 0 && c.height > 0 && !(typeof ctx.isContextLost === 'function' && ctx.isContextLost());
  if (drawn) drawMinimapBase(ctx, view, layout, MAP_STYLES.atlas, dpr, playerColor);
  return { canvas: c, drawn };
}

/** The minimap's drawing and its tap and drag: the desktop panel and the phone shell's world
 * map sheet (mobile/shell/MapTools.tsx) all draw with this one. */
export function MinimapCanvas({ view, maxW, maxH, onPick, label }: CanvasProps) {
  const ref = useRef<HTMLCanvasElement>(null);
  const [dpr, setDpr] = useState(() => Math.min(2, globalThis.devicePixelRatio || 1));
  const [baseEpoch, setBaseEpoch] = useState(0);
  const baseRetries = useRef(0);
  const [tip, setTip] = useState<{ name: string; x: number; y: number } | null>(null);
  const drag = useRef<
    | { phase: 'idle' }
    | { phase: 'pressed'; pointerId: number; start: { x: number; y: number } }
    | { phase: 'dragging'; pointerId: number }
  >({ phase: 'idle' });
  const orders = useGame((st) => st.orders[st.seat]);
  const orderErrors = useGame((st) => st.errors[st.seat]);
  const marks = useMemo(() => hideUnmetLandmarks(withDeclaredWars(view, orders, orderErrors)), [view, orders, orderErrors]);
  const observer = useGame(isReadOnlyObserver);
  const { w, h, scale, minX, minY } = useMemo(() => liveLayout(marks, maxW, maxH, observer), [marks, maxW, maxH, observer]);
  const layout = useMemo(() => ({ w, h, scale, minX, minY }), [w, h, scale, minX, minY]);

  useEffect(() => {
    const media = matchMedia(`(resolution: ${dpr}dppx)`);
    const update = () => setDpr(Math.min(2, globalThis.devicePixelRatio || 1));
    media.addEventListener?.('change', update);
    return () => media.removeEventListener?.('change', update);
  }, [dpr]);

  useEffect(() => {
    baseRetries.current = 0;
  }, [view.tiles, view.me, layout, dpr]);

  // Terrain, fog and territory change only with the view (a new turn): cache them. The next turn's are drawn in a frame
  // before it lands, unless its players changed: their colours change with it.
  const nextBase = useRef<{ tiles: PlayerView['tiles']; me: number; layout: MinimapLayout; dpr: number; base: ReturnType<typeof minimapBase> } | null>(null);
  useEffect(() => onTurnPrepare((next, shown) => {
    const { view, dpr } = latest.current;
    if (shown !== view || next.me !== view.me || next.width !== view.width || next.height !== view.height
      || next.players.length !== view.players.length || next.players.some((p, i) => p.faction !== view.players[i].faction)) return;
    // The next turn has resolved this turn’s declarations and has no queued orders yet.
    const layout = liveLayout(next, maxW, maxH, observer);
    nextBase.current = { tiles: next.tiles, me: next.me, layout, dpr, base: minimapBase(next, layout, dpr) };
  }), [maxW, maxH, observer]);
  // A War queued on an unmet empire recolours its territory at once (#2805).
  const declaredUnmetKey = declaredWarTeams(orders, orderErrors).filter((t) => unmetTeam(view, t)).join(',');
  const base = useMemo(() => {
    const early = nextBase.current;
    nextBase.current = null;
    const { canvas, drawn } = !declaredUnmetKey && early && early.tiles === view.tiles && early.me === view.me && shallow(early.layout, layout) && early.dpr === dpr
      ? early.base : minimapBase(view, layout, dpr);
    if (drawn) baseRetries.current = 0;
    return canvas;
  }, [view.tiles, view.me, layout, dpr, baseEpoch, declaredUnmetKey]); // eslint-disable-line react-hooks/exhaustive-deps

  // Free previous offscreen minimap canvas immediately (Safari holds canvas memory until GC otherwise).
  useEffect(() => () => { base.width = 0; base.height = 0; }, [base]);

  // Dots and the viewport frame: redrawn when the view changes or the main camera moves.
  const cityAlarms = useCityAlarms();
  const alarms = useMemo(() => new Map(cityAlarms.map((a) => [a.cityId, a.kind] as const)), [cityAlarms]);
  const allPings = useGame((st) => st.pings);
  const pingMarks = useMemo(() => pingsFor(view, allPings).map((p) => ({ hex: p.hex, color: mapPlayerColor(p.from) })), [view, allPings]);
  const latest = useRef({ view, marks, base, layout, dpr, alarms, pingMarks });
  latest.current = { view, marks, base, layout, dpr, alarms, pingMarks };
  useEffect(() => {
    let frame = 0;
    const canvas = ref.current;
    const paint = () => {
      frame = 0;
      const c = ref.current, ctx = c?.getContext('2d');
      if (!c || !ctx) return;
      const f = latest.current;
      const baseLost = f.layout.w > 0 && f.layout.h > 0 && isMinimapBaseLost(f.base);
      if (baseLost && baseRetries.current < MAX_BASE_RETRIES) {
        baseRetries.current += 1;
        setBaseEpoch((n) => n + 1);
        return;
      }
      drawMinimapOverlay(
        ctx,
        baseLost ? null : f.base,
        f.marks,
        f.layout,
        f.dpr,
        playerColor,
        INK,
        mapViewport(),
        f.alarms,
        f.pingMarks,
        baseLost ? MAP_STYLES.atlas : undefined,
      );
    };
    const schedule = () => { if (!frame) frame = requestAnimationFrame(paint); };
    // Do not call preventDefault() on Canvas 2D `contextlost`: canceling it disables automatic restoration.
    const onContextRestored = () => {
      baseRetries.current = 0;
      setBaseEpoch((n) => n + 1);
    };
    const onVisibilityChange = () => {
      if (document.hidden) return;
      if (isMinimapBaseBlank(latest.current.base)) {
        baseRetries.current = 0;
        setBaseEpoch((n) => n + 1);
      } else schedule();
    };
    paint();
    const off = onMapCamera(schedule);
    canvas?.addEventListener('contextrestored', onContextRestored);
    base.addEventListener('contextrestored', onContextRestored);
    document.addEventListener('visibilitychange', onVisibilityChange);
    return () => {
      off();
      cancelAnimationFrame(frame);
      canvas?.removeEventListener('contextrestored', onContextRestored);
      base.removeEventListener('contextrestored', onContextRestored);
      document.removeEventListener('visibilitychange', onVisibilityChange);
    };
  }, [marks, base, layout, dpr, alarms, pingMarks]);

  const cancelDrag = (canvas?: HTMLCanvasElement | null) => {
    const active = drag.current;
    drag.current = { phase: 'idle' };
    const el = canvas ?? ref.current;
    if (!el) return;
    delete el.dataset.dragging;
    if (active.phase !== 'idle' && el.hasPointerCapture?.(active.pointerId)) {
      try { el.releasePointerCapture(active.pointerId); } catch { /* Already released. */ }
    }
  };

  useEffect(() => {
    const onBlur = () => cancelDrag();
    window.addEventListener('blur', onBlur);
    return () => {
      window.removeEventListener('blur', onBlur);
      cancelDrag();
    };
  }, []);

  const local = (e: { clientX: number; clientY: number }) => {
    const r = ref.current!.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  const pick = (e: React.PointerEvent, done: boolean, smooth: boolean) => {
    const p = local(e);
    const w = miniToWorld(layout, Math.max(0, Math.min(layout.w, p.x)), Math.max(0, Math.min(layout.h, p.y)));
    onPick(w.x, w.y, done, smooth);
  };

  return (
    <div className="minimap-canvas-wrap" style={{ width: layout.w, height: layout.h }}>
      <canvas
        ref={ref}
        className="minimap-canvas"
        data-testid="minimap-canvas"
        role="img"
        aria-label={label}
        width={Math.round(layout.w * dpr)}
        height={Math.round(layout.h * dpr)}
        style={{ width: layout.w, height: layout.h }}
        onPointerDown={(e) => {
          if (e.button !== 0) return;
          e.preventDefault();
          drag.current = { phase: 'pressed', pointerId: e.pointerId, start: local(e) };
          e.currentTarget.setPointerCapture?.(e.pointerId);
          e.currentTarget.dataset.dragging = 'true';
          setTip(null);
        }}
        onPointerMove={(e) => {
          const cur = drag.current;
          if (cur.phase !== 'idle' && cur.pointerId === e.pointerId) {
            if (cur.phase === 'pressed') {
              const p = local(e);
              if (Math.hypot(p.x - cur.start.x, p.y - cur.start.y) <= 3) return;
              drag.current = { phase: 'dragging', pointerId: e.pointerId };
            }
            pick(e, false, false);
            return;
          }
          if (e.pointerType !== 'mouse') return;
          const p = local(e);
          const city = cityNear(marks, layout, p.x, p.y);
          setTip(city ? { name: city.name, x: p.x, y: p.y } : null);
        }}
        onPointerUp={(e) => {
          const cur = drag.current;
          if (cur.phase === 'idle' || cur.pointerId !== e.pointerId) return;
          const smooth = cur.phase === 'pressed';
          cancelDrag(e.currentTarget);
          pick(e, true, smooth);
        }}
        onPointerCancel={(e) => {
          if (drag.current.phase !== 'idle' && drag.current.pointerId === e.pointerId) cancelDrag(e.currentTarget);
        }}
        onLostPointerCapture={(e) => {
          if (drag.current.phase !== 'idle' && drag.current.pointerId === e.pointerId) cancelDrag(e.currentTarget);
        }}
        onPointerLeave={() => setTip(null)}
        onContextMenu={(e) => e.preventDefault()}
      />
      {tip && <span className="minimap-tip" aria-hidden="true" style={{ left: tip.x, top: tip.y }}>{tip.name}</span>}
    </div>
  );
}

/** The key to the minimap's marks, the alarm rings only while one is drawn. `label` names it for a screen reader (the phone's world map sheet: World map key). */
export function MinimapLegend({ label }: { label: string }) {
  const alarms = useCityAlarms();
  return (
    <ul className="minimap-legend" aria-label={label}>
      <li><i className="mk city" aria-hidden="true" />City</li>
      <li><i className="mk capital" aria-hidden="true" />Capital</li>
      <li><i className="mk scout" aria-hidden="true" />Your scout</li>
      <li><i className="mk unit" aria-hidden="true" />Unit</li>
      <li><i className="mk view" aria-hidden="true" />Your view</li>
      {alarms.some((a) => a.kind === 'attack') && <li><i className="mk attack" aria-hidden="true" />Under attack</li>}
      {alarms.some((a) => a.kind === 'approach') && <li>
        {/* Seven whole dashes round the ring, as an SVG: a dashed CSS border leaves uneven ones at this size. */}
        <svg className="mk approach" viewBox="0 0 14 14" aria-hidden="true"><circle className="line" cx="7" cy="7" r="6.5" /><circle cx="7" cy="7" r="4.8" pathLength={35} strokeDasharray="3 2" /></svg>Army closing</li>}
    </ul>
  );
}

/** Read the panel's size budget from CSS (it differs between the stacked and bottom-row slots). */
function useBudget(el: React.RefObject<HTMLElement | null>, fallback: { w: number; h: number }) {
  const [budget, setBudget] = useState(fallback);
  useLayoutEffect(() => {
    const read = () => {
      const node = el.current;
      if (!node) return;
      const cs = getComputedStyle(node);
      const w = parseFloat(cs.getPropertyValue('--minimap-max-w')) || fallback.w;
      const h = parseFloat(cs.getPropertyValue('--minimap-max-h')) || fallback.h;
      setBudget((b) => (b.w === w && b.h === h ? b : { w, h }));
    };
    read();
    addEventListener('resize', read);
    return () => removeEventListener('resize', read);
  }, [el, fallback.w, fallback.h]);
  return budget;
}

export function Minimap({ lenses }: { lenses?: React.ReactNode } = {}) {
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  const [collapsed, setCollapsed] = useState(readCollapsed);
  const panel = useRef<HTMLElement>(null);
  const budget = useBudget(panel, { w: 260, h: 136 });

  // Publish the bottom-left minimap+lens dock height so top-left advisor cards stop cleanly above it.
  useLayoutEffect(() => {
    const el = panel.current, game = el?.closest<HTMLElement>('.game');
    if (!el || !game) return;
    const measure = () => {
      const h = `${Math.round(el.getBoundingClientRect().height)}px`;
      game.style.setProperty('--minimap-height', h);
      if (lenses) game.style.setProperty('--lens-height', h);
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => {
      observer.disconnect();
      game.style.removeProperty('--minimap-height');
      if (lenses) game.style.removeProperty('--lens-height');
    };
  }, [!!view, !!lenses, collapsed]); // eslint-disable-line react-hooks/exhaustive-deps


  if (!view) return null;
  const label = 'Minimap of the known world. Click to move the map there; drag to pan.';

  const toggle = () => { const next = !collapsed; setCollapsed(next); writeCollapsed(next); };
  return (
    <section ref={panel} className="panel minimap" data-overlay-slot="minimap" data-collapsed={collapsed} aria-label="Minimap">
      <div className="minimap-head">
        {lenses}
        <button type="button" className="minimap-toggle" aria-expanded={!collapsed} aria-label={collapsed ? 'Show minimap' : 'Hide minimap'} title={collapsed ? 'Show minimap' : 'Hide minimap'} onClick={toggle}>
          {collapsed
            ? <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 10l4-4 4 4" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" /></svg>
            : <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 6l4 4 4-4" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" /></svg>}
        </button>
      </div>
      {!collapsed && <div className="minimap-body">
        <MinimapCanvas view={view} maxW={budget.w} maxH={budget.h} label={label} onPick={(x, y, done, smooth) => {
          centerOnWorld(x, y, smooth);
          if (done) returnFocusToMap();
        }} />
      </div>}
      <TableControls />
    </section>
  );
}
