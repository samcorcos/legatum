// The map's tile pickers:
// placing a wonder or buying a tile from the city panel, an aircraft's strike, recon or rebase target, and a city's
// improvable tiles. Each hook returns what to draw and the tile card's words; `pickerClick` acts on a click.
import { cityAfterMission } from '../missions/model';
import { useEffect, useMemo } from 'react';
import type { BattleForecast, Hex, Order, PlayerView, UnitView } from '../types';
import type { GameClient } from '../client';
import { IDLE_AIR, useGame } from '../store';
import { hexEq } from '../hex';
import { costInFactionYield, itemName, theName, tileRingPercent } from '../data';
import { givesUpText } from '../cityProgress';
import { improvementName, improvementSites } from '../improvements';
import { nileYields } from '../resources';
import { aircraftAsUnit, aircraftNeedingOrders, airOverlayFor, pickerCandidates } from '../airWing';
import { productionQueue, setAirOrder, toggleBuyTile } from '../orders';
import { heldProgress, siteOption } from '../ui/productionChoices';
import { tilePurchasePreview } from '../ui/productionPurchases';
import { savingWarning } from '../missions/model';
import { useMissionsUi } from '../missions/state';
import { promptWar } from '../commands';
import { feel } from '../feel';
import { warForecast } from './targetTags';
import type { ImproveOverlay } from './render';
import type { ConfirmMark } from './confirmMark';

const capitalise = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

type Selection = ReturnType<typeof useGame.getState>['selection'];
type OrderErrors = ReturnType<typeof useGame.getState>['errors'][number];

type ImproveState = ReturnType<typeof useGame.getState>['improve'];

/** Pure overlay builder for `useImproveOverlay`: includes hovered auto-selected terrain tiles even when no resource/repair candidates or queued builds exist. */
export function improveOverlayFor(
  view: PlayerView | null,
  selection: Selection,
  orders: Order[] | undefined,
  improve: ImproveState,
): ImproveOverlay | null {
  if (selection?.kind !== 'city' || !view || view.finished) return null;
  const d = view.cities.find((c) => c.id === selection.id && c.owner === view.me)?.detail;
  if (!d) return null;
  // Resource improvements and pillaged repairs show passive rings; bare terrain tiles highlight on card hover or once queued.
  const tiles = d.options.flatMap((o) => o.item.kind === 'Improvement' && (o.improvement?.resource || o.improvement?.repair) ? [o.item.tile] : []);
  // Tiles it is improving, and the tile a placed Yam Relay Station or Great Work will stand on (queued in the orders too).
  const queued = productionQueue(orders ?? [], selection.id, d.producing, d.production_queue ?? []);
  const building = queued.flatMap((item) => item?.kind === 'Improvement' ? [item.tile] : []);
  const sites = queued.flatMap((item) => item?.kind === 'Wonder' ? [item.tile] : []);
  const farms = improve.fertilizer ? d.options.find(o => o.fertilizer_farms?.length)?.fertilizer_farms : undefined;
  if (farms?.length && improve.hover && hexEq(farms[0], improve.hover))
    return { candidates: tiles, building, sites, hover: farms[0], pick: improve.pick, otherFarms: farms.slice(1) };
  const hover = improve.hover && (
    d.options.some((o) => o.item.kind === 'Improvement' && hexEq(o.item.tile, improve.hover!))
    || building.some((t) => hexEq(t, improve.hover!))
    || sites.some((t) => hexEq(t, improve.hover!))
  ) ? improve.hover : null;
  if (!tiles.length && !building.length && !sites.length && !hover) return null;
  return { candidates: tiles, building, sites, hover, pick: improve.pick };
}

/** A city's direct-row improvable tiles (resources and pillaged repairs), hovered auto-selected terrain tile, tiles it is improving and placed wonders. */
export function useImproveOverlay(view: PlayerView | null, selection: Selection, orders: Order[] | undefined): ImproveOverlay | null {
  const improve = useGame((s) => s.improve);
  return useMemo(() => improveOverlayFor(view, selection, orders, improve), [selection, view, improve, orders]);
}

export interface PlaceOverlay {
  candidates: Hex[]; hover: Hex | null; prices?: { tile: Hex; price: number; affordable: boolean }[];
  /** The phone shell's previewed tile: the confirm mark (without its ✓ on a tile the treasury cannot pay), in place of the hover wash. */
  mark?: ConfirmMark | null;
  /** The tile that holds a world wonder's progress, with the chip it wears ("60/360"). */
  kept?: { tile: Hex; text: string } | null;
}

type Place = ReturnType<typeof useGame.getState>['place'];

/** The tiles a placement offers (a wonder's site, a terrain improvement's tile, or a tile to buy, with its price), for the selected city. */
export function placeSitesFor(view: PlayerView | null, selection: Selection, place: Place, orders: Order[] | undefined, orderErrors: OrderErrors | undefined) {
  if (!place || selection?.kind !== 'city' || selection.id !== place.city || !view || view.finished) return null;
  const own = view.cities.find((c) => c.id === place.city && c.owner === view.me);
  const d = own && cityAfterMission(view, own, orders ?? []).detail;
  if (!d) return null;
  const faction = view.players.find((p) => p.id === view.me)?.faction;

  if (place.intent === 'tile') {
    // Buying a tile: every buyable tile is lit with its price; the ones the treasury cannot pay are dimmer.
    const preview = own ? tilePurchasePreview(own, view, orders ?? [], orderErrors ?? []) : null;
    return { kind: 'tile' as const, name: 'tile', city: own?.name ?? '', intent: place.intent, faction, sites: (preview?.tags ?? []).map((t) => ({ tile: t.tile, lost: null, price: t.price, ring: t.ring, reason: t.reason, base: d.tile_base_price, funds: preview!.funds, queued: t.queued })) };
  }
  if (place.improvement && own) {
    // The phone shell's terrain improvement: its free tiles, nearest first (the card's own tile among them).
    const sites = improvementSites(own, orders ?? [], place.improvement).map((o) => ({ tile: (o.item as { tile: Hex }).tile, lost: null, price: 0, ring: 0, reason: null, base: 0, funds: 0, queued: false }));
    return { kind: 'improvement' as const, name: improvementName(place.improvement, null), city: '', intent: place.intent, faction, sites };
  }
  const held = siteOption(d.options.filter((o) => o.item.kind === 'Wonder' && o.item.building === place.building), () => false, d.producing);
  const progress = held ? heldProgress(held, d.producing) : 0;
  const paid = (n: number) => costInFactionYield(faction ?? 'India', n);
  const kept = held?.item.kind === 'Wonder' && progress > 0 ? { tile: held.item.tile, text: `${paid(progress)}/${paid(held.cost)}` } : null;
  const sites = d.options.flatMap((o) => o.item.kind === 'Wonder' && o.item.building === place.building ? [{ tile: o.item.tile, lost: o.wonder ? nileYields(faction, o.wonder.lost) : null, price: 0, ring: 0, reason: null, base: 0, funds: 0, queued: false }] : []);
  return { kind: 'wonder' as const, name: itemName({ kind: 'Building', building: place.building! }, faction), city: '', intent: place.intent, faction, sites, kept };
}

type PlaceSites = ReturnType<typeof placeSitesFor>;

/** The site under the pointer: the phone shell's previewed tile stands in for the pointer a touch screen does not have. */
function placeHoverOf(sites: PlaceSites, place: Place, hover: Hex | null | undefined) {
  const at = place?.preview ?? hover;
  return sites && at ? sites.sites.find((x) => hexEq(x.tile, at)) ?? null : null;
}

/** What the map draws for a placement: the lit tiles, the hovered one, prices while buying, and the phone's previewed tile. */
export function placeOverlayFor(sites: PlaceSites, place: Place, hover: Hex | null | undefined): PlaceOverlay | null {
  if (!sites) return null;
  const placeHover = placeHoverOf(sites, place, hover);
  // The shell's previewed tile wears the confirm mark, not the hover wash.
  const mark = !!place?.preview && placeHover ? { tile: placeHover.tile, ok: !placeHover.reason } : null;
  return sites.sites.some((x) => x.price > 0)
    ? { candidates: sites.sites.filter((x) => !x.reason).map((x) => x.tile), hover: !mark && placeHover && !placeHover.reason ? placeHover.tile : null,
      prices: sites.sites.map((x) => ({ tile: x.tile, price: x.price, affordable: !x.reason })), mark }
    : { candidates: sites.sites.map((x) => x.tile), hover: mark ? null : placeHover?.tile ?? null, mark, ...(sites.kind === 'wonder' && sites.kept ? { kept: sites.kept } : {}) };
}

/** A tile-chosen build being placed from the selected city's panel: its eligible tiles, and what the hovered one gives up or adds. */
export function usePlacePicker(view: PlayerView | null, selection: Selection, orders: Order[] | undefined, orderErrors: OrderErrors | undefined, hover: Hex | null | undefined) {
  const place = useGame((s) => s.place);
  const placeSites = useMemo(() => placeSitesFor(view, selection, place, orders, orderErrors), [place, selection, view, orders, orderErrors]);
  useEffect(() => {
    if (place?.building && view && !placeSites?.sites.length && useGame.getState().place === place) useGame.getState().set({ place: null });
  }, [place, placeSites, view]);
  const placeHover = placeHoverOf(placeSites, place, hover);
  const placeOverlay: PlaceOverlay | null = useMemo(() => placeOverlayFor(placeSites, place, hover), [placeSites, placeHover, place?.preview]); // eslint-disable-line react-hooks/exhaustive-deps
  // Buying a tile: an affordable lit tile says what a click does; an unaffordable one is refused in place, in red, on the tile card.
  const placeRefusal = placeSites?.kind === 'tile' && hover && placeHover && placeHover.reason
    ? `Costs ${placeHover.price} Gold. You have ${placeHover.funds} Gold, ${placeHover.price - placeHover.funds} short.` : undefined;
  // A touch screen taps, and has no Esc.
  const touch = !!globalThis.matchMedia?.('(pointer: coarse)').matches;
  const click = touch ? 'Tap' : 'Click', orEsc = touch ? '' : ', or press Esc to cancel';
  const saving = view && placeSites?.kind === 'tile' ? savingWarning(view, orders) : null;
  const placeNote = !placeSites || !hover || placeRefusal ? undefined : placeHover && placeHover.price > 0
    ? placeHover.queued ? `Queued for this turn. ${click} to cancel it.`
      : `${click} to buy for ${placeHover.price} Gold. ${placeSites.city}'s next tile costs ${placeHover.base} Gold${placeHover.ring > 1 ? `, and one ${placeHover.ring} tiles from the city costs ${tileRingPercent(placeHover.ring) - 100}% more` : ''}.${saving ? ` ${saving}` : ''}`
    : placeSites.kind === 'tile' ? `Not a tile this city can buy. ${click} a highlighted tile${orEsc}.`
    : placeSites.kind === 'improvement' ? placeHover ? `${click} to put ${theName(placeSites.name)} here.` : `${capitalise(theName(placeSites.name))} can't go here. ${click} a highlighted tile${orEsc}.`
    : placeHover
    ? `${capitalise(theName(placeSites.name))} here ${placeSites.kept && hexEq(placeSites.kept.tile, placeHover.tile) ? `resumes at ${placeSites.kept.text} and ` : ''}${givesUpText(placeHover.lost)}. ${click} to place it here.`
    : `${capitalise(theName(placeSites.name))} can't go here. ${click} a highlighted tile${orEsc}.`;
  return { placeOverlay, placeNote, placeRefusal, placeLost: placeHover?.lost ?? null };
}

/** The selected own city's aircraft: their range rings and the picker's candidates; a hovered strike target's forecast. */
export function useAirPicker(client: Pick<GameClient, 'forecast'> | null | undefined, view: PlayerView | null, selection: Selection, orders: Order[] | undefined,
  orderErrors: OrderErrors | undefined, hover: Hex | null | undefined, forecastTick: number, pingMode: boolean) {
  const air = useGame((s) => s.air);
  const airHeld = useGame((s) => view ? s.airHeld[view.me] : undefined);
  const airOverlay = useMemo(() => {
    if (!view || !selection) return null;
    const cityId = selection.kind === 'city' ? selection.id : selection.kind === 'air' ? view.aircraft?.find((a) => a.id === selection.id)?.city : null;
    return cityId == null ? null : airOverlayFor(view, cityId, air, orders, orderErrors, airHeld);
  }, [selection, view, air, orders, orderErrors, airHeld]);
  // Hovering a strike candidate on the map shows the same forecast card a ground unit's shot does.
  const airShot: { plane: { id: number }; unit: UnitView } | null = useMemo(() => {
    if (!view || !airOverlay || airOverlay.pickKind !== 'strike' || !hover || !airOverlay.candidates.some((c) => hexEq(c, hover))) return null;
    const plane = (view.aircraft ?? []).find((a) => a.id === air.plane && a.owner === view.me);
    const city = plane && view.cities.find((c) => c.id === plane.city);
    return plane && city ? { plane, unit: aircraftAsUnit(plane, city) } : null;
  }, [view, airOverlay, hover, air.plane]);
  const airForecast: BattleForecast | null = useMemo(() => {
    if (!client || !view || !airShot || !hover || pingMode) return null;
    // A queued air promotion fights in this turn's strike, so the forecast includes it.
    const promote = orders?.find((o) => o.type === 'PromoteUnit' && o.unit === airShot.plane.id);
    const pending = promote?.type === 'PromoteUnit' ? [{ unit: promote.unit, perk: promote.perk }] : undefined;
    try { return warForecast(client, view, orders ?? [], orderErrors).forecast(airShot.plane.id, hover, 'Ranged', pending); } catch { return null; }
  }, [client, view, airShot, hover, forecastTick, pingMode, orders, orderErrors]); // eslint-disable-line react-hooks/exhaustive-deps
  return { airOverlay, airShot, airForecast };
}

/** Tile purchases queued this turn, with their prices (a mark and a price chip on each). */
export function queuedBuysFor(view: PlayerView | null, orders: Order[] | undefined): { tile: Hex; price: number }[] {
  if (!view || view.finished) return [];
  return (orders ?? []).flatMap((o) => {
    if (o.type !== 'BuyTile') return [];
    const city = view.cities.find((c) => c.id === o.city && c.owner === view.me);
    const price = city?.detail?.buyable_tiles.find((b) => hexEq(b.tile, o.tile))?.price;
    return price === undefined ? [] : [{ tile: o.tile, price }];
  });
}

export function useQueuedBuys(view: PlayerView | null, orders: Order[] | undefined): { tile: Hex; price: number }[] {
  return useMemo(() => queuedBuysFor(view, orders), [view, orders]);
}

/** Is a tile picker (placement, a tile purchase, an aircraft's target) open? A click then means a tile, not a banner. */
export function pickerOpen(): boolean {
  const s = useGame.getState();
  return !!s.place || (s.air.plane !== null && !!s.air.what);
}

/**
 * A click on the map while a picker is open, or on a selected city's direct-row improvable tile. Returns true when the click
 * was the pick; false lets the map act as usual (a click off the lit tiles has already closed a placement).
 */
/** `shell`: the click came from the phone-native shell, which aims a strike before ordering it. */
export function pickerClick(h: Hex, shell = false): boolean {
  const s = useGame.getState();
  const v = s.views?.[s.seat];
  if (!v) return false;
  // Choosing a mission's city: a tap on a city is the choice, whatever stands in it, and any other tile does nothing.
  if (useMissionsUi.getState().live) {
    const city = v.cities.find((c) => hexEq(c.pos, h));
    if (city) useMissionsUi.setState({ tapped: city.id });
    return true;
  }
  // Placing a tile-chosen build: a lit tile is the pick (the city panel turns it into the order);
  // any other click cancels the placement and acts as usual. Buying a tile queues its order here.
  // The phone shell opens placement with a `preview` (null): there the first tap on a lit tile only marks it, and its
  // aim tray prices it; a second tap on the same tile, or the tray's Confirm, gives the order.
  if (s.place) {
    const own = s.selection?.kind === 'city' && s.selection.id === s.place.city ? v.cities.find((c) => c.id === s.place!.city && c.owner === v.me) : undefined;
    const previewFirst = s.place.preview !== undefined && !(s.place.preview && hexEq(s.place.preview, h));
    const mark = () => { s.set({ place: { ...s.place!, preview: h } }); feel.preview(); return true; };
    if (s.place.intent === 'tile') {
      const tag = own ? tilePurchasePreview(own, v, s.orders[s.seat], s.errors[s.seat]).tags.find((t) => hexEq(t.tile, h)) : undefined;
      if (!v.finished && own && tag?.affordable) {
        if (previewFirst) return mark();
        s.set({ place: null });
        s.editOrders((ord) => toggleBuyTile(ord, own.id, h), 'purchase');
        feel.select();
        return true;
      }
      // A lit tile the treasury cannot pay is refused in place: the mode stays open and the tile card (still under the
      // cursor) says why; on the phone the aim tray does, with its Confirm off.
      if (own && tag) return previewFirst ? mark() : true;
    } else if (!v.finished && own && s.place.improvement ? improvementSites(own, s.orders[s.seat] ?? [], s.place.improvement).some((o) => o.item.kind === 'Improvement' && hexEq(o.item.tile, h))
      : !v.finished && own && cityAfterMission(v, own, s.orders[s.seat] ?? []).detail?.options.some((o) => o.item.kind === 'Wonder' && o.item.building === s.place!.building && hexEq(o.item.tile, h))) {
      if (previewFirst) return mark();
      s.set({ place: { ...s.place, pick: h } });
      feel.select();
      return true;
    }
    s.set({ place: null });
  }
  // The aircraft picker is open on the selected city: a click on one of its ringed candidates orders it;
  // any other click closes the picker and lets the map act as usual.
  if (s.air.plane !== null && s.air.what) {
    if (s.selection?.kind === 'city' || s.selection?.kind === 'air') {
      const city = v.cities.find((c) => c.id === (s.selection!.kind === 'city' ? s.selection!.id : v.aircraft?.find((a) => a.id === s.air.plane)?.city) && c.owner === v.me);
      const plane = (v.aircraft ?? []).find((a) => a.id === s.air.plane && a.owner === v.me);
      const pick = city && plane ? pickerCandidates(v, city, plane, s.air.what, s.orders[s.seat] ?? []).find((c) => hexEq(c.at, h)) : undefined;
      if (plane && pick?.peaceTeam !== undefined && !v.finished) {
        // A team at Peace: ask about War first, as for a ground unit's shot; the strike goes in with the declaration.
        s.set({ air: IDLE_AIR });
        promptWar(pick.peaceTeam, plane.id, h, true, true);
        return true;
      }
      // The phone shell aims a strike before ordering it: the first tap shows its forecast strip (mobile/trays/AirTray.tsx),
      // a second tap on the same target (or the strip's Strike) orders it.
      if (plane && pick && !v.finished && s.air.what === 'strike' && shell && !(s.air.hover && hexEq(s.air.hover, h))) {
        s.set({ air: { ...s.air, hover: h } });
        feel.select();
        return true;
      }
      if (plane && pick && !v.finished) {
        s.editOrders((ord) => setAirOrder(ord, s.air.what === 'strike' ? { type: 'AirStrike', plane: plane.id, target: h } : s.air.what === 'recon' ? { type: 'AirRecon', plane: plane.id, target: h } : { type: 'Rebase', plane: plane.id, to: pick.city!.id }), 'commit');
        s.set({ air: IDLE_AIR });
        // The phone shell stays in the hangar: another aircraft there with its order still free is next.
        if (shell) {
          const g = useGame.getState(), next = aircraftNeedingOrders(v, g.orders[g.seat] ?? [], g.airHeld[v.me])
            .find((a) => a.plane.id !== plane.id && a.plane.city === plane.city);
          if (next) { g.select({ kind: 'air', id: next.plane.id }, true); return true; }
        }
        useGame.getState().airAnswered(plane.id);
        return true;
      }
    }
    s.set({ air: IDLE_AIR });
  }
  // A selected city's direct-row improvable tile (resource or pillaged repair, with none of your units on it):
  // the click picks it, and its row in the Improvements group lights up.
  if (s.selection?.kind === 'city') {
    const own = v.cities.find((c) => c.id === s.selection!.id && c.owner === v.me);
    const standing = v.units.some((u) => hexEq(u.pos, h) && u.owner === v.me);
    if (!standing && own?.detail?.options.some((o) => o.item.kind === 'Improvement' && (o.improvement?.resource || o.improvement?.repair) && hexEq(o.item.tile, h))) {
      s.set({ improve: { ...s.improve, pick: h } });
      feel.select();
      return true;
    }
  }
  return false;
}
