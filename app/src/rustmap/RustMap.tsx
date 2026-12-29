// The map drawn by the Rust renderer, in place of MapCanvas, behind a dev flag (flag.ts). It shows the current view,
// pans and zooms, and takes the map's inputs as MapCanvas does: a click or tap selects, a tap previews a route with its
// touch card and a second tap orders it, a right-click orders at once (Shift adds a stop), a route dragged from the
// unit orders on release, a long press opens the tile's card, a double tap zooms, the keys pan, and hovering shows the
// tile card or, with a unit in hand, the forecast card over an enemy (input.ts, map/MapCards.tsx). A tap or click takes
// an open tile picker's pick first (map/tilePickers.ts `pickerClick`). Around it stand the ordinary map's minimap and
// lens bar (map/MapLensBar.tsx), the compass rose and the Settle lens's site card; the worker draws the lens's sites
// and the Yields icons. If it cannot run, `onFail` puts the ordinary map back.
import { useEffect, useMemo, useRef, useState } from 'react';
import { fromOffset, hexEq, hexToPixel, pixelToHex, tileIndex } from '../hex';
import { withDeclaredWars } from '../empires';
import { knownBounds } from '../map/knownBounds';
import { isReadOnlyObserver, useGame } from '../store';
import type { Hex } from '../types';
import { HEX_SIZE } from '../map/grid';
import { clampCamera, emptyGesture, gestureStep, isDoubleTap, LONG_PRESS_MS, zoomCamera, type GestureEvent, type Point, type Tap } from '../map/gestures';
import { pingsFor } from '../teamPing';
import { notifyMapCamera, registerMapCamera } from '../map/camera';
import { CompassRose } from '../map/CompassRose';
import { COMPASS_CLIMB, placeCompass as compassPlace, type CompassObstacle } from '../map/compass';
import { useMapLens } from '../map/useMapLens';
import { MapLensBar, useSettleCard } from '../map/MapLensBar';
import { useSettleInspector } from '../map/settleInspector';
import { deskShellOn } from '../desktop/flag';
import { observeHudLayout } from '../map/hudObserver';
import { MAP_ARIA_LABEL } from '../map/mapLabel';
import { setMapProjector } from '../map/screenPos';
import { retapsPreview, sameOrderContext, tapOrder, type PreviewTap, type TapOrder } from '../map/tapOrders';
import { pointerIntent } from '../map/intent';
import { MapCards, useHoverReady, useMapPreview, useTouchDismiss } from '../map/MapCards';
import { clearTouch, setTapPreview, setTouchInfo, useMapTouch } from '../map/mapTouch';
import { useAirPicker, usePlacePicker } from '../map/tilePickers';
import type { CardAnchor } from '../ui/usePlacedCard';
import { gameplayFocusAllowed, gameplayKeyAllowed } from '../gameplayKeys';
import { addWaypointSelected, selectedOwnUnit } from '../commands';
import { feel } from '../feel';
import { visibleTilePoint } from '../celebrate/visibleTile';
import { useReducedMotion } from '../ui/useReducedMotion';
import { coarsePointer } from '../ui/useCoarsePointer';
import { applyTap, cardAnchorOf, selectAt, turnOf, type MapTap, type TapAsk } from './input';
import type { FromMap, ToMap } from './rustmap.worker';

type Camera = { x: number; y: number; zoom: number };
type Box = { left: number; top: number; right: number; bottom: number };

type Rect = { x: number; y: number; w: number; h: number };

/** Before the first whole picture, this long without a word from the worker counts as stuck. */
const STUCK_MS = 20_000;
/** The same while the program downloads: 1.3 to 1.8 MB, and nothing is heard until all of it is here. */
const DOWNLOAD_MS = 120_000;
/** How long after a map tap, and how near it, a click counts as that tap's own click landing on a newly opened panel. */
const GHOST_CLICK_MS = 600;
const GHOST_CLICK_PX = 24;
/** The panels a hover card and the rings' labels keep clear of: the seat bar is taken by its drawn children
 * (its own box is a tall column down the right, open map and all). */
const PANELS = '.game .panel:not(.seatbar), .game .seatbar > *, .game .vp, .game .report, .map-lenses, .advisor-card, .topbar, .d-chrome, .m-top, .m-shell .m-fl';

/** The panels that can cover a tile, relative to the map (MapCanvas `hudObstacles`). */
function hudObstacles(box: HTMLElement, game: Element, phone: boolean): Box[] {
  const r = box.getBoundingClientRect();
  return [...game.querySelectorAll('.moment-lane, .report, .vp, .topbar, .d-chrome, .left-dock > *, .seatbar > *, .minimap, .minimap .lens-legend, .map-lenses, .m-fl, .m-menu-slot'), ...document.querySelectorAll(phone ? '.tip-bubble.tip-pinned, .advisor-card, .game .toast' : '.tip-bubble.tip-pinned')]
    .map((el) => el.getBoundingClientRect()).filter((b) => b.width && b.height)
    .map((b) => ({ left: b.left - r.left - 10, right: b.right - r.left + 10, top: b.top - r.top - 10, bottom: b.bottom - r.top + 10 }));
}

/** `shell`: drawn under the phone-native shell, as MapCanvas's. */
export default function RustMap({ webgl, onFail, shell = false }: { webgl: boolean; onFail: () => void; shell?: boolean }) {
  const phone = shell;
  const wrap = useRef<HTMLDivElement>(null);
  const canvasEl = useRef<HTMLCanvasElement | null>(null);
  const inspectorRef = useRef<HTMLElement>(null);
  const camera = useRef<Camera>({ x: 0, y: 0, zoom: 0.9 });
  const look = useRef<() => void>(() => {});
  const send = useRef<(m: ToMap) => void>(() => {});
  const ask = useRef<(json: string) => Promise<MapTap | null>>(async () => null);
  // The tile under the mouse (for the worker, and for the cards), where a dragged route ends, and the last pointer.
  const [hover, setHoverState] = useState<{ hex: Hex } | null>(null);
  const hovered = useRef<Hex | null>(null);
  const setHover = (h: Hex | null) => {
    const v = seen.current;
    if (h && v && !v.tiles[tileIndex(h, v.width, v.height)]?.explored) h = null;
    hovered.current = h;
    setHoverState((was) => (h ? (was && hexEq(was.hex, h) ? was : { hex: h }) : null));
  };
  const [dragTarget, setDragTarget] = useState<Hex | null>(null);
  // A finger, not a mouse: known before the first touch, as the ordinary map's banners know it, so the first frame on a
  // phone fades a banner only over the selected unit. The first pointer then says which it is.
  const touch = useRef(coarsePointer());
  const pointerKind = useRef('mouse');
  // The worker's own words for the waiting tap: a unit that fights only at range previews a shot (mode `ranged`)
  // while the store's tap keeps the player's mode, as MapCanvas's `tapOrder` does.
  const rustTap = useRef<TapOrder | null>(null);
  const tell = useRef<() => void>(() => {});
  // The city banners as the worker last drew them (CSS px), which the hover cards keep clear of.
  const bannerRects = useRef<Rect[]>([]);
  // The tiles where a click picks, as the worker last marked them: the hover cards keep clear of them too.
  const pickTiles = useRef<Hex[]>([]);
  const gestureContacts = useRef(0);
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  const seen = useRef(view);
  seen.current = view;
  const focus = useGame((s) => s.focus);
  const client = useGame((s) => s.client);
  const seat = useGame((s) => s.seat);
  const orders = useGame((s) => s.orders[s.seat]);
  const orderErrors = useGame((s) => s.errors[s.seat]);
  const selection = useGame((s) => s.selection);
  const mode = useGame((s) => s.mode);
  const pingMode = useGame((s) => s.pingMode);
  const canPing = useGame((s) => s.canPing());
  const forecastTick = useGame((s) => s.forecastTick);
  const readOnly = useGame(isReadOnlyObserver);
  const allPings = useGame((s) => s.pings);
  const bounds = useMemo(() => view && knownBounds(withDeclaredWars(view, orders, orderErrors), readOnly, pingsFor(view, allPings)),
    [view, orders, orderErrors, readOnly, allPings]);
  const navigation = useRef(bounds);
  navigation.current = bounds;
  const still = useReducedMotion();
  const stillRef = useRef(still);
  stillRef.current = still;
  // Who is looking. Another player, or another game, gets a new worker: nothing painted for one may show to the next.
  const eyes = useGame((s) => (s.observer.active ? `observe ${s.observer.perspective}` : s.spectator.watching ? `watch ${s.spectator.perspective}` : 'play'));
  const selUnit = view && selection?.kind === 'unit' ? view.units.find((u) => u.id === selection.id) ?? null : null;
  const ownSel = selUnit && view && !view.finished && !readOnly && selUnit.owner === view.me ? selUnit : null;
  const preview = useMapPreview({ view, ownSel, seat, mode, orders, orderErrors, client, forecastTick, pingMode, hover, dragTarget, shell });
  const { tapPreview, touchInfo, aim, intent, shiftHeld, previewTarget, pathInfo } = preview;
  const tileHoverReady = useHoverReady(hover?.hex);
  // The desktop-native frame (GameScreen chooses it the same way): the lens is one label on the minimap.
  const desk = !useGame((st) => isReadOnlyObserver(st) || st.spectator.unlocked) && !phone && deskShellOn();
  // The lens and overlays, as MapCanvas has them: the page scores the Settle sites (for the lens bar and the site card)
  // and the worker draws them.
  const mapLens = useMapLens(view, ownSel, seat, orders);
  const { lens, siteAt, scoreUnit, lensTiles, overlays } = mapLens;
  const { inspectedSite, blockedSiteNote } = useSettleCard(view, mapLens, touchInfo?.hex ?? (tileHoverReady ? hover?.hex : null), hover?.hex);
  const compassRef = useRef<HTMLDivElement>(null);
  const placeCompass = useRef<() => void>(() => {});
  // A tile picker's or an aircraft's words on the hovered tile (the worker draws their tiles).
  const { placeNote, placeRefusal, placeLost } = usePlacePicker(view, selection, orders, orderErrors, hover?.hex);
  const { airShot, airForecast } = useAirPicker(client, view, selection, orders, orderErrors, hover?.hex, forecastTick, pingMode);
  useTouchDismiss(wrap);
  /** The waiting tap as the worker reads it. */
  const workerTap = (t: TapOrder | null) => (t && rustTap.current && rustTap.current.unit === t.unit && hexEq(rustTap.current.target, t.target) ? rustTap.current : t);

  useEffect(() => {
    const box = wrap.current!;
    const dpr = window.devicePixelRatio || 1;
    const canvas = document.createElement('canvas');
    canvas.className = 'map-canvas';
    canvas.style.cssText = 'width: 100%; height: 100%';
    const pixels = () => ({ width: Math.max(1, Math.round(box.clientWidth * dpr)), height: Math.max(1, Math.round(box.clientHeight * dpr)) });
    Object.assign(canvas, pixels());
    box.append(canvas);
    canvasEl.current = canvas;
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
      canvasEl.current = null;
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
      if (data.type === 'picks') {
        pickTiles.current = JSON.parse(data.json) as Hex[];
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
      if (navigation.current) clampCamera(camera.current, navigation.current, { w: box.clientWidth, h: box.clientHeight });
      const { x, y, zoom } = camera.current;
      stats.settled = false;
      post({ type: 'camera', x, y, zoom: zoom * dpr });
      // The minimap's frame, the compass and the Settle site card follow the camera.
      notifyMapCamera();
      placeCompass.current();
      placeInspector.current?.();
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
    // The minimap moves this map (MapCanvas registers the same): a click glides there, a drag follows the pointer.
    let glide = 0;
    const unregister = registerMapCamera({
      viewport: () => ({ ...camera.current, w: box.clientWidth, h: box.clientHeight }),
      center: (x, y, smooth) => {
        cancelAnimationFrame(glide);
        const c = camera.current, from = { x: c.x, y: c.y };
        if (!smooth || stillRef.current || Math.hypot(x - from.x, y - from.y) < 1) {
          Object.assign(c, { x, y });
          look.current();
          return;
        }
        const t0 = performance.now();
        const step = (now: number) => {
          const k = Math.min(1, (now - t0) / 200), e = 1 - (1 - k) ** 3;
          Object.assign(c, { x: from.x + (x - from.x) * e, y: from.y + (y - from.y) * e });
          look.current();
          if (k < 1) glide = requestAnimationFrame(step);
        };
        glide = requestAnimationFrame(step);
      },
    });
    const hook = { camera: camera.current, redraw: () => look.current(), stats, toScreen };
    (window as unknown as { legatumRustMap?: unknown }).legatumRustMap = hook;
    return () => {
      clearTimeout(stuck);
      document.removeEventListener('visibilitychange', heard);
      worker.terminate();
      resized.disconnect();
      canvas.remove();
      canvasEl.current = null;
      setMapProjector(null);
      cancelAnimationFrame(glide);
      unregister();
      for (const answer of asked.values()) answer(null);
      send.current = look.current = () => {};
      ask.current = async () => null;
    };
  }, [client, seat, eyes, view?.me, webgl, onFail]);

  // The cursor says what a click does, as on MapCanvas (styles.css `.map-canvas.is-*`).
  useEffect(() => {
    const c = canvasEl.current;
    if (!c) return;
    c.classList.toggle('is-pinging', pingMode);
    c.classList.toggle('is-ranged', aim === 'ranged');
    c.classList.toggle('is-select', intent === 'select');
    c.classList.toggle('is-peaceful', intent === 'peaceful');
  });

  // Only the filtered view the ordinary map draws from is handed over, never the game.
  useEffect(() => {
    if (view) send.current({ type: 'view', json: JSON.stringify(view) });
  }, [view, client, seat, eyes, webgl, onFail]);

  // The lens and overlays: the worker draws the Settle lens's sites (as the lens bar scored them) and the Yields icons.
  useEffect(() => {
    const width = view?.width ?? 0;
    const settle = lensTiles.flatMap((t) => t.band ? [{ hex: fromOffset(t.index % width, Math.floor(t.index / width)), band: t.band,
      ...(t.rank ? { rank: t.rank } : {}), ...(t.colonia ? { colonia: true } : {}), ...(t.faded ? { faded: true } : {}) }] : []);
    const coverage = lensTiles.flatMap((t) => t.fighters ? [[fromOffset(t.index % width, Math.floor(t.index / width)), t.fighters]] : []);
    send.current({ type: 'lens', json: JSON.stringify({ settle, ...(coverage.length ? { coverage } : {}), yields: overlays.yields }) });
  }, [lensTiles, overlays.yields, view?.width, client, seat, eyes, webgl, onFail]); // eslint-disable-line react-hooks/exhaustive-deps

  // What the player has in hand: the worker draws its marks.
  // The tile pickers and the aircraft picker: the worker draws what they offer.
  const improve = useGame((s) => s.improve);
  const place = useGame((s) => s.place);
  const air = useGame((s) => s.air);
  const airHeld = useGame((s) => s.airHeld);
  useEffect(() => {
    // The phone shell tags what the selected unit can hit.
    tell.current = () => send.current({ type: 'turn', json: JSON.stringify(turnOf(useGame.getState(), {
      tap: workerTap(useMapTouch.getState().tapPreview), hover: hovered.current, touch: touch.current, drag: dragTarget, stops: shiftHeld,
    }, shell)) });
    tell.current();
    sendPanels();
  }, [view, orders, selection, mode, pingMode, tapPreview, hover, dragTarget, shiftHeld, improve, place, air, orderErrors, airHeld, client, seat, eyes, webgl, onFail, shell]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    if (!focus) return;
    Object.assign(camera.current, hexToPixel(focus.hex, HEX_SIZE));
    look.current();
  }, [focus]);

  // The panels a hover card keeps clear of.
  // The compass keeps clear of the same panels (MapCanvas `placeCompass`); the map's own names are the worker's, so it
  // does not yet step around them.
  const panels = useRef<Box[]>([]);
  const compassPanels = useRef<CompassObstacle[]>([]);
  placeCompass.current = () => {
    const el = compassRef.current, box = wrap.current, frame = navigation.current;
    if (!el || !box || !frame) return;
    // The phone shell's Turn medallion and notices hold the corner: the rose may step up past them a short way (#2131).
    const climb = el.closest('.game')?.querySelector('.m-shell') ? COMPASS_CLIMB : 0;
    const { x, y, covered } = compassPlace(frame, camera.current, box.clientWidth, box.clientHeight, compassPanels.current, undefined, climb);
    const transform = `translate(${Math.round(x)}px, ${Math.round(y)}px)`;
    if (el.style.transform !== transform) el.style.transform = transform;
    if (el.classList.contains('covered') !== covered) el.classList.toggle('covered', covered);
  };
  // The worker keeps the air rings' labels clear of them too.
  const sendPanels = () => send.current({ type: 'avoid', json: JSON.stringify(panels.current
    .filter((b) => b.right > b.left && b.bottom > b.top)
    .map((b) => ({ x: b.left, y: b.top, w: b.right - b.left, h: b.bottom - b.top }))) });
  useEffect(() => {
    const box = wrap.current;
    if (!box) return;
    return observeHudLayout(box, PANELS, () => {
      const o = box.getBoundingClientRect();
      const found = [...document.querySelectorAll(PANELS)].map((e) => ({ e, r: e.getBoundingClientRect() }));
      panels.current = found.map(({ r }) => ({ left: r.left - o.left, top: r.top - o.top, right: r.right - o.left, bottom: r.bottom - o.top }));
      compassPanels.current = found.map(({ e, r }) => ({ x: r.left - o.left, y: r.top - o.top, w: r.width, h: r.height, climb: e.matches('.m-turn, .m-notes > *') }));
      sendPanels();
      placeCompass.current();
    });
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => placeCompass.current(), [view]);

  // On a phone the tapped tile's card stands at the foot; the map glides once so the tapped tile stays in view above it.
  const touchKey = phone && touchInfo ? `${touchInfo.hex.q},${touchInfo.hex.r}` : null;
  useEffect(() => {
    const box = wrap.current, game = box?.closest('.game');
    if (!touchKey || !touchInfo || !box || !game) return;
    const world = hexToPixel(touchInfo.hex, HEX_SIZE);
    let glide = 0;
    const frame = requestAnimationFrame(() => {
      const r = box.getBoundingClientRect(), b = inspectorRef.current?.getBoundingClientRect();
      if (!r.width || !r.height) return;
      const start = { ...camera.current };
      const origin = { x: (world.x - start.x) * start.zoom + r.width / 2, y: (world.y - start.y) * start.zoom + r.height / 2 };
      const obstacles = [...hudObstacles(box, game, phone), ...(b ? [{ left: b.left - r.left - 10, right: b.right - r.left + 10, top: b.top - r.top - 10, bottom: b.bottom - r.top + 10 }] : [])];
      const visible = visibleTilePoint(origin, HEX_SIZE * start.zoom + 8, { left: 8, top: 8, right: r.width - 8, bottom: r.height - 8 }, obstacles);
      if (!visible) return;
      const target = { x: start.x + (origin.x - visible.x) / start.zoom, y: start.y + (origin.y - visible.y) / start.zoom };
      if (Math.abs(target.x - start.x) + Math.abs(target.y - start.y) < .5) return;
      const t0 = performance.now();
      const step = (t: number) => {
        const k = still ? 1 : Math.min(1, (t - t0) / 300);
        const ease = 1 - (1 - k) ** 3;
        camera.current.x = start.x + (target.x - start.x) * ease;
        camera.current.y = start.y + (target.y - start.y) * ease;
        look.current();
        if (k < 1) glide = requestAnimationFrame(step);
      };
      step(t0);
    });
    return () => { cancelAnimationFrame(frame); cancelAnimationFrame(glide); };
  }, [touchKey]); // eslint-disable-line react-hooks/exhaustive-deps

  // Keyboard panning (arrows and WASD), as MapCanvas.
  useEffect(() => {
    const keys = new Set<string>();
    let raf = 0;
    const stop = () => {
      keys.clear();
      cancelAnimationFrame(raf);
    };
    const tick = () => {
      // Focus or an overlay may change while a pan key is still held down.
      if (!gameplayFocusAllowed(document.activeElement, 'arrowup')) { stop(); return; }
      const sp = 14 / camera.current.zoom;
      if (keys.has('w') || keys.has('arrowup')) camera.current.y -= sp;
      if (keys.has('s') || keys.has('arrowdown')) camera.current.y += sp;
      if (keys.has('a') || keys.has('arrowleft')) camera.current.x -= sp;
      if (keys.has('d') || keys.has('arrowright')) camera.current.x += sp;
      look.current();
      if (keys.size) raf = requestAnimationFrame(tick);
    };
    const panKeys = ['w', 'a', 's', 'd', 'arrowup', 'arrowdown', 'arrowleft', 'arrowright'];
    const down = (e: KeyboardEvent) => {
      if (!gameplayKeyAllowed(e)) return;
      const k = e.key.toLowerCase();
      if (!panKeys.includes(k)) return;
      e.preventDefault();
      if (!keys.size) raf = requestAnimationFrame(tick);
      keys.add(k);
    };
    const up = (e: KeyboardEvent) => {
      keys.delete(e.key.toLowerCase());
      if (!keys.size) stop();
    };
    const focusChanged = () => { if (!gameplayFocusAllowed(document.activeElement, 'arrowup')) stop(); };
    window.addEventListener('keydown', down);
    window.addEventListener('keyup', up);
    window.addEventListener('blur', stop);
    window.addEventListener('focusin', focusChanged);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener('keydown', down);
      window.removeEventListener('keyup', up);
      window.removeEventListener('blur', stop);
      window.removeEventListener('focusin', focusChanged);
    };
  }, []);

  const hexAt = ({ x, y }: Point): Hex => {
    const box = wrap.current!, c = camera.current;
    return pixelToHex(c.x + (x - box.clientWidth / 2) / c.zoom, c.y + (y - box.clientHeight / 2) / c.zoom, HEX_SIZE);
  };
  const toScreen = (h: Hex) => {
    const box = wrap.current, p = hexToPixel(h, HEX_SIZE), c = camera.current;
    return { x: (p.x - c.x) * c.zoom + (box?.clientWidth ?? 0) / 2, y: (p.y - c.y) * c.zoom + (box?.clientHeight ?? 0) / 2 };
  };
  const placement = (point: Point): 'top' | 'bottom' => (phone || point.y <= (wrap.current?.clientHeight ?? 0) / 2 ? 'bottom' : 'top');
  // Desktop: the Settle site card stands beside the inspected hex; the camera re-places it as it moves.
  const placeInspector = useSettleInspector({ phone, hex: touchInfo?.hex ?? null, open: !!inspectedSite, inspectorRef, wrapRef: wrap, toScreen, zoom: () => camera.current.zoom });
  /** Under the Settle lens a click on a site opens its card (occupied sites too) instead of selecting, as on MapCanvas. */
  const inspectsSite = (hex: Hex) => useGame.getState().mode === 'normal' && lens === 'settle' && !!siteAt(hex);

  /** Ask the worker what a tap on `hex` does. `now` orders at once (a right-click, a drag's release, or a click in
   * move or ranged mode). `tap` is the tap waiting for its second tap. Null: no answer, or one for a moment gone by. */
  const answerFor = async (hex: Hex, now: boolean, tap: TapOrder | null): Promise<MapTap | null> => {
    const s = useGame.getState();
    const v = s.views?.[s.seat];
    if (!v || s.busy || hex.r < 0 || hex.r >= v.height) return null;
    const question: TapAsk = { ...turnOf(s, { tap: workerTap(tap), hover: hovered.current, touch: touch.current }), seat: s.seat, hex, now };
    const answer = await ask.current(JSON.stringify(question));
    // The game moved on while the worker thought: the answer is for another moment.
    const after = useGame.getState();
    if (!answer || after.views?.[after.seat] !== v || after.selection !== s.selection || after.orders !== s.orders) return null;
    return answer;
  };
  /** Order at once (a right-click, a drag's release, a click in move or ranged mode). */
  const orderNow = async (hex: Hex) => {
    const answer = await answerFor(hex, true, null);
    if (answer) applyTap(answer, hex, shell);
  };
  /** Give the previewed order, as a second tap on its tile does (the touch card's Confirm). */
  const confirmOrder = async (order: TapOrder) => {
    const s = useGame.getState();
    const u = selectedOwnUnit();
    const v = s.views?.[s.seat];
    if (!u || !v || s.busy || !sameOrderContext(order, { unit: u.id, seat: s.seat, turn: v.turn, mode: s.mode })) return;
    const answer = await answerFor(order.target, false, order);
    clearTouch();
    rustTap.current = null;
    // A first-tap answer here means the worker no longer sees the preview: the order is the same as a right-click's.
    if (answer?.action === 'preview') await orderNow(order.target);
    else if (answer) applyTap(answer, order.target, shell);
  };
  /** A click that selects (MapCanvas `clickHex`). */
  const clickHex = (hex: Hex) => selectAt(hex, shell);

  const gesture = useRef(emptyGesture());
  const holdTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const lastTap = useRef<Tap | null>(null);
  const previewTap = useRef<PreviewTap | null>(null);
  const lastTouchUp = useRef<{ x: number; y: number; at: number } | null>(null);
  // The handlers below are bound once; they reach this render's helpers through a ref.
  const live = useRef({ answerFor, orderNow, setHover, hexAt, placement, inspectsSite });
  live.current = { answerFor, orderNow, setHover, hexAt, placement, inspectsSite };

  // A new seat, turn or a busy page drops any gesture in progress.
  useEffect(() => {
    gesture.current = emptyGesture();
    gestureContacts.current = 0;
    lastTap.current = null;
    if (holdTimer.current) clearTimeout(holdTimer.current);
  }, [seat, view?.turn]);

  useEffect(() => {
    const box = wrap.current!;
    const size = () => ({ w: box.clientWidth, h: box.clientHeight });
    const at = (e: { clientX: number; clientY: number }) => {
      const r = box.getBoundingClientRect();
      return { x: e.clientX - r.left, y: e.clientY - r.top };
    };
    const hexAt = (p: Point) => live.current.hexAt(p);
    // The cards stand inside the wrapper: a press on one is the card's, never the map's.
    const onMap = (e: Event) => e.target === canvasEl.current || e.target === box;
    const preview = (order: TapOrder, hex: Hex, point: Point, context: boolean) => {
      if (!context) feel.preview();
      previewTap.current = { point, cam: { ...camera.current } };
      setTapPreview(order);
      setTouchInfo({ hex, context, placement: live.current.placement(point) });
    };
    /** A finger's tap or long press (MapCanvas `touchHex`): select, preview with the touch card, or confirm. */
    const touchHex = async (point: Point, context: boolean) => {
      const waiting = useMapTouch.getState().tapPreview;
      // The phone shell: tapping the same spot again confirms the preview even after the map glided under the finger.
      const again = !context && shell && waiting && retapsPreview(previewTap.current, point, camera.current);
      const hex = again ? waiting.target : hexAt(point);
      const s = useGame.getState();
      const v = s.views?.[s.seat];
      if (!v || s.busy || tileIndex(hex, v.width, v.height) < 0) { clearTouch(); return; }
      const unit = selectedOwnUnit();
      // Touch selects another own unit, but an empty own city remains a move destination.
      const selectsUnit = pointerIntent(v, unit, hex, s.mode) === 'select'
        && v.units.some((u) => u.owner === v.me && u.id !== unit?.id && hexEq(u.pos, hex));
      live.current.setHover(null);
      const context0 = unit && !selectsUnit ? { unit: unit.id, seat: s.seat, turn: v.turn, mode: s.mode } : null;
      const local = tapOrder(waiting, context0, unit?.pos ?? null, hex);
      let selects = local.action === 'select';
      if (!selects && context) {
        // A long press previews without ordering: the card holds the tile's actions.
        lastTap.current = null;
        rustTap.current = null;
        preview((local as { order: TapOrder }).order, hex, point, true);
        return;
      }
      if (!selects) {
        const answer = await live.current.answerFor(hex, false, waiting);
        if (!answer) return;
        lastTap.current = null;
        const first = local.action === 'preview';
        if (answer.action === 'preview') {
          rustTap.current = answer.order;
          preview({ ...answer.order, mode: s.mode }, hex, point, false);
          return;
        }
        if (answer.action === 'select') selects = true;
        // No way there, or a team at Peace: the first tap previews with its card (no path; Declare War…), as on
        // MapCanvas, except that the phone shell asks about War at once.
        else if (first && (answer.action === 'unreachable' || (answer.action === 'peaceful' && !shell))) {
          rustTap.current = null;
          preview((local as { order: TapOrder }).order, hex, point, false);
          return;
        } else {
          clearTouch();
          rustTap.current = null;
          applyTap(answer, hex, shell);
          return;
        }
      }
      const tap = { point, time: performance.now() };
      // While a tile is being placed or bought, a second tap on the tile confirms it (tilePickers.ts): it never zooms.
      if (!context && !s.place && isDoubleTap(lastTap.current, tap)) {
        Object.assign(camera.current, zoomCamera(camera.current, size(), point, point, 1.5));
        look.current();
        clearTouch();
        lastTap.current = null;
        return;
      }
      lastTap.current = context ? null : tap;
      setTapPreview(null);
      if (live.current.inspectsSite(hex)) {
        // Inspect occupied sites too, without cycling away from the selected Settler.
        setTouchInfo({ hex, context, placement: live.current.placement(point) });
        return;
      }
      // Long-press inspects without cycling away from the selected unit.
      if (!context) selectAt(hex, shell);
      setTouchInfo(context || !phone ? { hex, context, placement: live.current.placement(point) } : null);
    };
    const step = (event: GestureEvent) => {
      const next = gestureStep(gesture.current, event, camera.current, size());
      gesture.current = next.state;
      gestureContacts.current = next.state.contacts.length;
      const c = camera.current;
      const moved = next.camera.x !== c.x || next.camera.y !== c.y || next.camera.zoom !== c.zoom;
      Object.assign(c, next.camera);
      if (moved) look.current();
      if (next.state.phase !== 'pending' || next.state.contacts.length !== 1) {
        if (holdTimer.current) clearTimeout(holdTimer.current);
      }
      if (next.state.phase === 'pan' || next.state.phase === 'pinch') {
        lastTap.current = null;
        clearTouch();
        live.current.setHover(null);
      }
      if (next.state.phase === 'path') {
        const point = next.state.contacts[0]?.point;
        if (point) setDragTarget((was) => { const h = hexAt(point); return was && hexEq(was, h) ? was : h; });
      }
      const intent = next.intent;
      if (!intent) return;
      if (intent.type === 'context') {
        feel.longPress();
        void touchHex(intent.point, true);
      } else if (intent.type === 'path') {
        setDragTarget(null);
        void live.current.orderNow(hexAt(intent.point));
      } else if (intent.kind === 'mouse') {
        clearTouch();
        const hex = hexAt(intent.point);
        const { mode, pingMode } = useGame.getState();
        // A mouse selects with its left button, and orders with it only in move or ranged mode. Ping marks the tile.
        // Under the Settle lens a site opens its card.
        if (!pingMode && live.current.inspectsSite(hex)) setTouchInfo({ hex, context: false, placement: live.current.placement(intent.point) });
        else if (pingMode || mode === 'normal') selectAt(hex, shell);
        else void live.current.orderNow(hex);
      } else void touchHex(intent.point, false);
    };
    const down = (e: PointerEvent) => {
      if (!onMap(e)) return;
      box.focus({ preventScroll: true });
      box.setPointerCapture?.(e.pointerId);
      pointerKind.current = e.pointerType || 'mouse';
      touch.current = pointerKind.current !== 'mouse';
      const point = at(e);
      const u = selectedOwnUnit();
      step({ type: 'down', id: e.pointerId, point, kind: pointerKind.current, button: e.button,
        pathDrag: e.button === 0 && !!u && hexEq(u.pos, hexAt(point)) && useGame.getState().mode === 'normal' });
      if (holdTimer.current) clearTimeout(holdTimer.current);
      if (touch.current && gesture.current.contacts.length === 1) {
        holdTimer.current = setTimeout(() => step({ type: 'hold' }), LONG_PRESS_MS);
      }
    };
    const move = (e: PointerEvent) => {
      // Over a card: off the map, as MapCanvas's canvas sees it.
      if (!gesture.current.contacts.length && !onMap(e)) { live.current.setHover(null); return; }
      step({ type: 'move', id: e.pointerId, point: at(e) });
      if (gesture.current.phase === 'pan' || gesture.current.phase === 'pinch') return;
      // Only a real mouse hovers: a touch screen's tap would stand a hover card over its own card.
      if ((e.pointerType || 'mouse') !== 'mouse' || pointerKind.current !== 'mouse') return;
      const h = hexAt(at(e));
      if (hovered.current && hexEq(hovered.current, h)) return;
      live.current.setHover(h);
    };
    const leave = () => live.current.setHover(null);
    // A right-click orders at once, as on the ordinary map, and Shift+right-click adds a stop to the route; a held
    // finger's menu is the browser's to drop.
    const context = (e: MouseEvent) => {
      if (!onMap(e)) return;
      e.preventDefault();
      if (pointerKind.current !== 'mouse' || (e as PointerEvent).pointerType === 'touch') return;
      clearTouch();
      const hex = hexAt(at(e));
      if (e.shiftKey) addWaypointSelected(hex);
      else void live.current.orderNow(hex);
    };
    const up = (e: PointerEvent) => {
      // A finger lifted off a card's button is the card's: marking it as a map tap would swallow the button's click.
      if (!onMap(e)) return;
      if (holdTimer.current) clearTimeout(holdTimer.current);
      if ((e.pointerType || 'mouse') !== 'mouse') lastTouchUp.current = { x: e.clientX, y: e.clientY, at: performance.now() };
      step({ type: 'up', id: e.pointerId, point: at(e) });
    };
    const cancel = (e: PointerEvent) => {
      // Scrolling inside a card cancels its pointer: that is no reason to close the card.
      if (!onMap(e)) return;
      if (holdTimer.current) clearTimeout(holdTimer.current);
      step({ type: 'cancel', id: e.pointerId });
      lastTap.current = null;
      setDragTarget(null);
      clearTouch();
    };
    const wheel = (e: WheelEvent) => {
      if (!onMap(e)) return;
      e.preventDefault();
      // As MapCanvas: a trackpad pinch arrives as ctrl+wheel with small steps.
      Object.assign(camera.current, zoomCamera(camera.current, size(), at(e), at(e), Math.exp(-e.deltaY * (e.ctrlKey ? 0.012 : 0.0018))));
      look.current();
    };
    // A tap selects on pointerup, which can open the phone's unit sheet under the finger; the browser then sends that
    // tap's own click to whatever now stands there. Swallow that one click (#1623), as MapCanvas does.
    const swallow = (e: MouseEvent) => {
      const up = lastTouchUp.current;
      if (!up) return;
      lastTouchUp.current = null;
      if (e.target === canvasEl.current || performance.now() - up.at > GHOST_CLICK_MS || Math.hypot(e.clientX - up.x, e.clientY - up.y) > GHOST_CLICK_PX) return;
      e.preventDefault();
      e.stopPropagation();
    };
    const pressed = () => { lastTouchUp.current = null; };
    const blur = () => {
      if (holdTimer.current) clearTimeout(holdTimer.current);
      gesture.current = emptyGesture();
      gestureContacts.current = 0;
      lastTap.current = null;
      setDragTarget(null);
    };
    box.addEventListener('pointerdown', down);
    box.addEventListener('pointermove', move);
    box.addEventListener('pointerup', up);
    box.addEventListener('pointercancel', cancel);
    box.addEventListener('wheel', wheel, { passive: false });
    box.addEventListener('pointerleave', leave);
    box.addEventListener('contextmenu', context);
    document.addEventListener('click', swallow, true);
    document.addEventListener('pointerdown', pressed, true);
    window.addEventListener('blur', blur);
    return () => {
      if (holdTimer.current) clearTimeout(holdTimer.current);
      box.removeEventListener('pointerdown', down);
      box.removeEventListener('pointermove', move);
      box.removeEventListener('pointerup', up);
      box.removeEventListener('pointercancel', cancel);
      box.removeEventListener('wheel', wheel);
      box.removeEventListener('pointerleave', leave);
      box.removeEventListener('contextmenu', context);
      document.removeEventListener('click', swallow, true);
      document.removeEventListener('pointerdown', pressed, true);
      window.removeEventListener('blur', blur);
    };
  }, [shell]); // eslint-disable-line react-hooks/exhaustive-deps

  // Cards sit beside the hovered hex, clear of the selected unit, the docked panels and the city banners the worker last drew (as MapCanvas's `cardAnchor`, plus the lit picker tiles).
  const cardAnchor: CardAnchor | null = hover ? cardAnchorOf(hover.hex, toScreen, HEX_SIZE * camera.current.zoom, {
    panels: panels.current,
    banners: bannerRects.current,
    picks: pickTiles.current,
    unit: ownSel?.pos ?? null,
    steps: ownSel && previewTarget && hexEq(previewTarget, hover.hex) ? pathInfo?.steps?.map((s) => s.hex) ?? null : null,
  }) : null;

  return (
    <div ref={wrap} className="map-wrap" data-rust-map data-game-map tabIndex={0} role="application" aria-label={MAP_ARIA_LABEL}
      onPointerDownCapture={(e) => { pointerKind.current = e.pointerType || 'mouse'; }}>
      <CompassRose ref={compassRef} />
      <MapLensBar view={view} ownSel={ownSel} lens={mapLens} phone={phone} desk={desk} onInspect={() => setHover(null)} />
      <MapCards preview={preview} view={view} orders={orders} ownSel={ownSel} seat={seat} mode={mode} hover={hover} anchor={cardAnchor}
        mouse={pointerKind.current === 'mouse'} gesturing={gestureContacts.current > 0} tileHoverReady={tileHoverReady}
        inspectorRef={inspectorRef} lens={lens} scoreUnit={scoreUnit} siteAt={siteAt} inspectedSite={inspectedSite} canPing={canPing}
        placeNote={placeNote} placeRefusal={placeRefusal} placeLost={placeLost} airForecast={airForecast} airShot={airShot} blockedSiteNote={blockedSiteNote}
        clickHex={clickHex} confirmOrder={(o) => void confirmOrder(o)} />
    </div>
  );
}
