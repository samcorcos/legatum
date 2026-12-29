// Taps and clicks on the map drawn by Rust (RustMap.tsx). What a tap does with the selected unit is decided in the
// worker by the shared client logic the iPhone uses (`legatum_client::map_tap`); this file hands it what the player
// has in hand and carries out its answer through the store and the same commands as the TypeScript map.
import { shelterNotice } from '../path';
import { withAirHealing } from '../airWing';
import { feel } from '../feel';
import { hexEq, tileIndex } from '../hex';
import { tileCycle } from '../map/tileCycle';
import { improveOverlayFor, pickerClick, placeOverlayFor, placeSitesFor, queuedBuysFor, type PlaceOverlay } from '../map/tilePickers';
import { MARK_ICON, type ImproveOverlay } from '../map/render';
import { wingMarksFor } from '../map/orderMarks';
import type { TapOrder } from '../map/tapOrders';
import { isReadOnlyObserver, useGame } from '../store';
import type { AirPick, Hex, Order } from '../types';
import { issueMapMove, moveSelected, rangedSelected } from '../commands';
import { occupationSelectionNotice } from '../ui/forecastWarnings';
import type { CardAnchor } from '../ui/usePlacedCard';
import type { Box } from '../map/placeCard';
import { unitTags, warForecast } from '../map/targetTags';

type State = ReturnType<typeof useGame.getState>;

/** What the player has in hand, as the worker reads it (`Turn` in `crates/painted-map-web`). */
export type Turn = {
  orders: Order[];
  selected: { kind: 'unit' | 'city' | 'air'; id: number } | null;
  tap: TapOrder | null;
  hover: Hex | null;
  mode: State['mode'];
  touch: boolean;
  /** The indices of the orders that will fail: no line, and their units' badges say so. */
  errors: number[];
  /** The phone shell's target tags (map/targetTags.ts), worked out here from the forecasts the worker cannot make. */
  tags: { hex: Hex; text: string; tone: 'kill' | 'hit' | 'loss' | 'stopped' }[];
  /** Where a route dragged from the unit ends. */
  drag: Hex | null;
  /** Shift is held: the route goes on from the end of the queued route of stops. */
  stops: boolean;
  /** Ping is armed: no route, no select ring. */
  ping: boolean;
  /** The aircraft picker open on the selected base (the store's `air`): the worker draws its rings and targets. */
  air: { plane: number | null; what: AirPick | null; hover: Hex | null };
  /** The tile pickers, worked out here as the ordinary map does (`tilePickers.ts`); the worker only draws them. */
  improve: ImproveOverlay | null;
  place: PlaceOverlay | null;
  buys: { tile: Hex; price: number }[];
  /** Each own city's air-wing answer this turn, as its badge's icon (`wingMarksFor`, which knows the held planes). */
  wings: [number, string][];
};

/** What the pointer adds to the store's state: the waiting tap, the hovered and dragged-to tiles, a finger, Shift. */
export type Pointing = { tap: TapOrder | null; hover: Hex | null; touch: boolean; drag?: Hex | null; stops?: boolean };

/** A tap's question to the worker: what is in hand, whose seat, which tile, and whether to order at once. */
export type TapAsk = Turn & { seat: number; hex: Hex; now: boolean };

/** `legatum_client::map_tap::MapTap`. */
export type MapTap =
  | { action: 'select' | 'unreachable' | 'peaceful' | 'noshot' | 'clear' }
  | { action: 'preview'; order: TapOrder }
  | { action: 'order'; order: Order };

/** The phone shell's tags on what the selected unit can hit (MapCanvas `targetTags`), as the worker reads them. */
function tagsOf(s: State, orders: Order[]): Turn['tags'] {
  const view = s.views?.[s.seat];
  const sel = s.selection;
  const unit = sel?.kind === 'unit' ? view?.units.find((u) => u.id === sel.id && u.owner === view.me) : undefined;
  if (!view || !unit || !s.client || s.pingMode || view.finished || s.mode === 'move') return [];
  try {
    const w = warForecast(s.client, view, orders, s.errors[s.seat] ?? []);
    return unitTags(w.view, unit, orders, w.forecast, w.assault, s.mode === 'ranged').map((t) => ({ hex: t.hex, text: t.text, tone: t.tone }));
  } catch {
    return [];
  }
}

/** The worker draws and answers for the seat's own turn only: a read-only observer or a finished game has no hand.
 * `shell`: the phone shell, whose map tags the targets. */
export function turnOf(s: State, { tap, hover, touch, drag = null, stops = false }: Pointing, shell = false): Turn {
  const view = s.views?.[s.seat] ?? null;
  const playing = !isReadOnlyObserver(s) && !view?.finished;
  const sel = s.selection;
  const orders = playing ? (s.orders[s.seat] ?? []) : [];
  const errors = playing ? s.errors[s.seat] : undefined;
  const pointer = touch ? null : hover;
  return {
    // Append local rests after editable orders so error indices still line up.
    orders: playing && view ? withAirHealing(view, orders, s.airHeld[view.me], 'map') : orders,
    selected: sel ? { kind: sel.kind, id: sel.id } : null,
    tap: playing ? tap : null,
    hover: pointer,
    mode: s.mode,
    touch,
    drag: playing ? drag : null,
    stops,
    ping: s.pingMode,
    air: playing ? s.air : { plane: null, what: null, hover: null },
    improve: playing ? improveOverlayFor(view, sel, orders, s.improve) : null,
    place: playing ? placeOverlayFor(placeSitesFor(view, sel, s.place, orders, errors), s.place, pointer) : null,
    buys: playing ? queuedBuysFor(view, orders) : [],
    errors: (errors ?? []).map((e) => e.index),
    tags: playing && shell ? tagsOf(s, orders) : [],
    wings: playing ? wingsOf(view, orders, errors, view ? s.airHeld[view.me] : undefined) : [],
  };
}

/** The wing badges' answers (`render.ts`: a guard wears the fortify icon). */
function wingsOf(...args: Parameters<typeof wingMarksFor>): [number, string][] {
  return [...wingMarksFor(...args)].map(([city, mark]) => [city, mark === 'guard' ? 'fortify' : MARK_ICON[mark]]);
}

/** A click that selects (MapCanvas `clickHex`): a tile picker's pick first (a wonder's site, a tile to buy, an
 * improvement, an aircraft's target), else your units on the tile, then its hangar, its city, the others' units, in
 * turn. `shell`: the phone-native shell, which marks a pick before taking it. */
export function selectAt(h: Hex, shell = false) {
  const s = useGame.getState();
  const v = s.views?.[s.seat];
  if (!v || tileIndex(h, v.width, v.height) < 0) return;
  if (s.pingMode) {
    s.sendPing(h);
    return;
  }
  if (pickerClick(h, shell)) return;
  if (!v.tiles[tileIndex(h, v.width, v.height)]?.explored) return;
  const here = v.units.filter((u) => hexEq(u.pos, h));
  const lockedOwn = here.find((u) => u.owner === v.me && u.occupation_lock != null);
  const cands = tileCycle(v, h);
  if (!cands.length) {
    s.select(lockedOwn ? { kind: 'unit', id: lockedOwn.id } : null);
    return;
  }
  const cur = s.selection;
  const idx = cur ? cands.findIndex((c) => c.kind === cur.kind && c.id === cur.id) : -1;
  s.select(cands[(idx + 1) % cands.length]);
  if (lockedOwn && !cands.some((c) => c.kind === 'unit' && here.some((u) => u.id === c.id && u.owner === v.me))) {
    s.set({ error: occupationSelectionNotice(v, lockedOwn) });
  }
  feel.select();
}

/** Carry out the worker's answer for a tap on `hex`. Returns the tap now waiting for its second tap, if any. */
export function applyTap(answer: MapTap, hex: Hex, shell = false): TapOrder | null {
  const s = useGame.getState();
  switch (answer.action) {
    case 'select':
      selectAt(hex, shell);
      return null;
    case 'preview':
      feel.preview();
      return answer.order;
    case 'unreachable': {
      const view = s.views?.[s.seat];
      s.set({ error: (view && shelterNotice(view, hex)) ?? "It can't get there." });
      feel.invalid();
      return null;
    }
    // A team at Peace asks about War; the unit's own tile drops its order. Both as a right-click on the ordinary map.
    case 'peaceful':
    case 'clear':
      moveSelected(hex);
      return null;
    case 'noshot':
      rangedSelected(hex);
      return null;
    case 'order': {
      const o = answer.order;
      // A shot goes through the ranged command, with its refusals (out of range, no clear line, nothing there).
      if (o.type === 'RangedAttack') rangedSelected(o.target);
      else if (o.type === 'MoveUnit' || o.type === 'MoveUnitPath') issueMapMove(o);
      return null;
    }
  }
}

/** What a hover card keeps clear of, besides the docked panels (CSS px from the map's top left). */
export type CardClear = {
  /** The docked panels. */
  panels: Box[];
  /** The city banners as the worker last drew them. */
  banners: { x: number; y: number; w: number; h: number }[];
  /** The tiles where a click picks, as the worker last marked them: lit picker tiles and air targets. */
  picks: Hex[];
  /** The selected own unit's tile. */
  unit: Hex | null;
  /** The route previewed to the hovered tile, its last step that tile. */
  steps: Hex[] | null;
};

/** Where a hover card sits: beside the hovered tile, clear of the selected unit, the docked panels and the city
 * banners the worker last drew, and over as little as it can of the route it forecasts (as MapCanvas's `cardAnchor`,
 * plus the lit picker tiles, so a card does not hide the tiles being chosen between). `r`: the hex's radius on screen. */
export function cardAnchorOf(hover: Hex, toScreen: (h: Hex) => { x: number; y: number }, r: number, clear: CardClear): CardAnchor {
  const tile = (h: Hex) => { const q = toScreen(h); return { left: q.x - r, top: q.y - r, right: q.x + r, bottom: q.y + r }; };
  const p = toScreen(hover);
  const route = clear.unit && clear.steps?.length ? { from: toScreen(clear.unit), tiles: clear.steps.slice(0, -1).map(tile) } : undefined;
  return {
    x: p.x,
    y: p.y,
    r,
    avoid: clear.panels,
    banners: clear.banners.map((b) => ({ left: b.x, top: b.y, right: b.x + b.w, bottom: b.y + b.h })),
    picks: clear.picks.filter((h) => !hexEq(h, hover)).map(tile),
    unit: clear.unit ? tile(clear.unit) : undefined,
    route,
  };
}
