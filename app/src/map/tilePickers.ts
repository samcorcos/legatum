// The map's tile pickers, shared by the 2D and the 3D map so both light the same tiles and say the same thing:
// placing a wonder or buying a tile from the city panel, an aircraft's strike, recon or rebase target, and a city's
// improvable tiles. Each hook returns what to draw and the tile card's words; `pickerClick` acts on a click.
import { useMemo } from 'react';
import type { BattleForecast, Faction, Hex, Order, PlayerView, TileView, UnitView, Yields } from '../types';
import type { GameClient } from '../client';
import { useGame } from '../store';
import { hexEq, tileIndex } from '../hex';
import { IMPROVEMENT_INFO, itemName, terrainYieldsFor, theName, tileRingPercent } from '../data';
import { yieldChangeText, yieldsText } from '../cityProgress';
import { nileYields } from '../resources';
import { aircraftAsUnit, airOverlayFor, pickerCandidates } from '../airWing';
import { productionQueue, setAirOrder, toggleBuyTile } from '../orders';
import { tilePurchasePreview } from '../ui/productionPurchases';
import { promptWar } from '../commands';
import { feel } from '../feel';
import type { ImproveOverlay } from './render';

const capitalise = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** Hover note for placing a terrain improvement: shows the tile's yield before and after without repeating "here". */
export function improvementPlaceNote(
  name: string,
  intent: 'build' | 'buy' | 'queue' | 'tile',
  faction: Faction | undefined,
  tile: Pick<TileView, 'terrain'> | undefined,
  gain: Yields,
): string {
  const action = intent === 'buy' ? 'buy' : intent === 'queue' ? 'queue' : 'build';
  if (faction && tile?.terrain) {
    const rawBefore = terrainYieldsFor(faction, tile.terrain);
    const before = nileYields(faction, rawBefore);
    const after = nileYields(faction, {
      food: rawBefore.food + gain.food,
      production: rawBefore.production + gain.production,
      gold: rawBefore.gold + gain.gold,
      science: rawBefore.science + gain.science,
    });
    if (before.food !== after.food || before.production !== after.production || before.gold !== after.gold || before.science !== after.science) {
      return `${name}: ${yieldChangeText(before, after)}. Click to ${action} it here.`;
    }
  }
  return `${name}: ${yieldsText(nileYields(faction, gain))}. Click to ${action} it here.`;
}

type Selection = ReturnType<typeof useGame.getState>['selection'];
type OrderErrors = ReturnType<typeof useGame.getState>['errors'][number];

/** A city's direct-row improvable tiles (resources and pillaged repairs), tiles it is improving and placed wonders. */
export function useImproveOverlay(view: PlayerView | null, selection: Selection, orders: Order[] | undefined): ImproveOverlay | null {
  const improve = useGame((s) => s.improve);
  return useMemo((): ImproveOverlay | null => {
    if (selection?.kind !== 'city' || !view || view.finished) return null;
    const d = view.cities.find((c) => c.id === selection.id && c.owner === view.me)?.detail;
    if (!d) return null;
    // Only resource improvements and pillaged repairs have per-tile rows; bare terrain tiles highlight only while placing.
    const tiles = d.options.flatMap((o) => o.item.kind === 'Improvement' && (o.improvement?.resource || o.improvement?.repair) ? [o.item.tile] : []);
    // Tiles it is improving, and the tile a placed Yam Relay Station or Great Work will stand on (queued in the orders too).
    const queued = productionQueue(orders ?? [], selection.id, d.producing, d.production_queue ?? []);
    const building = queued.flatMap((item) => item?.kind === 'Improvement' ? [item.tile] : []);
    const sites = queued.flatMap((item) => item?.kind === 'Wonder' ? [item.tile] : []);
    if (!tiles.length && !building.length && !sites.length) return null;
    return { candidates: tiles, building, sites, hover: improve.hover, pick: improve.pick };
  }, [selection, view, improve, orders]);
}

export interface PlaceOverlay { candidates: Hex[]; hover: Hex | null; prices?: { tile: Hex; price: number; affordable: boolean }[] }

/** A tile-chosen build being placed from the selected city's panel: its eligible tiles, and what the hovered one gives up or adds. */
export function usePlacePicker(view: PlayerView | null, selection: Selection, orders: Order[] | undefined, orderErrors: OrderErrors | undefined, hover: Hex | null | undefined) {
  const place = useGame((s) => s.place);
  const placeSites = useMemo(() => {
    if (!place || selection?.kind !== 'city' || selection.id !== place.city || !view || view.finished) return null;
    const d = view.cities.find((c) => c.id === place.city && c.owner === view.me)?.detail;
    if (!d) return null;
    const faction = view.players.find((p) => p.id === view.me)?.faction;
    const own = view.cities.find((c) => c.id === place.city);
    if (place.intent === 'tile') {
      // Buying a tile: every buyable tile is lit with its price; the ones the treasury cannot pay are dimmer.
      const preview = own ? tilePurchasePreview(own, view, orders ?? [], orderErrors ?? []) : null;
      return { kind: 'tile' as const, name: 'tile', city: own?.name ?? '', intent: place.intent, faction, sites: (preview?.tags ?? []).map((t) => ({ tile: t.tile, lost: null, gain: null, price: t.price, ring: t.ring, reason: t.reason, base: d.tile_base_price, funds: preview!.funds, queued: t.queued })) };
    }
    if (place.improvement) {
      const claimed = new Set<string>();
      const queued = productionQueue(orders ?? [], place.city, d.producing, d.production_queue ?? []);
      for (const item of queued) {
        if (item?.kind === 'Improvement') claimed.add(`${item.tile.q},${item.tile.r}`);
      }
      for (const ord of orders ?? []) {
        if (ord.type === 'BuyItem' && ord.city === place.city && ord.item.kind === 'Improvement') {
          claimed.add(`${ord.item.tile.q},${ord.item.tile.r}`);
        }
      }
      const sites = d.options.flatMap((o) =>
        o.item.kind === 'Improvement'
        && o.item.improvement === place.improvement
        && o.improvement
        && !o.improvement.resource
        && !o.improvement.repair
        && !claimed.has(`${o.item.tile.q},${o.item.tile.r}`)
          ? [{ tile: o.item.tile, lost: null, gain: o.improvement.gain, price: 0, ring: 0, reason: null, base: 0, funds: 0, queued: false }]
          : [],
      );
      return { kind: 'improvement' as const, name: IMPROVEMENT_INFO[place.improvement].name, city: own?.name ?? '', intent: place.intent, faction, sites };
    }
    const sites = d.options.flatMap((o) => o.item.kind === 'Wonder' && o.item.building === place.building ? [{ tile: o.item.tile, lost: o.wonder?.lost ?? null, gain: null, price: 0, ring: 0, reason: null, base: 0, funds: 0, queued: false }] : []);
    return { kind: 'wonder' as const, name: itemName({ kind: 'Building', building: place.building! }, faction), city: '', intent: place.intent, faction, sites };
  }, [place, selection, view, orders, orderErrors]);
  const placeHover = placeSites && hover ? placeSites.sites.find((x) => hexEq(x.tile, hover)) ?? null : null;
  const hoverTile = view && hover ? view.tiles[tileIndex(hover, view.width, view.height)] : undefined;
  const placeOverlay: PlaceOverlay | null = useMemo(() => placeSites ? placeSites.sites.some((x) => x.price > 0)
    ? { candidates: placeSites.sites.filter((x) => !x.reason).map((x) => x.tile), hover: placeHover && !placeHover.reason ? placeHover.tile : null,
      prices: placeSites.sites.map((x) => ({ tile: x.tile, price: x.price, affordable: !x.reason })) }
    : { candidates: placeSites.sites.map((x) => x.tile), hover: placeHover?.tile ?? null } : null, [placeSites, placeHover]);
  // Buying a tile: an affordable lit tile says what a click does; an unaffordable one is refused in place, in red, on the tile card.
  const placeRefusal = placeSites?.kind === 'tile' && hover && placeHover && placeHover.reason
    ? `Costs ${placeHover.price} Gold. You have ${placeHover.funds} Gold, ${placeHover.price - placeHover.funds} short.` : undefined;
  const placeNote = !placeSites || !hover || placeRefusal ? undefined : placeHover && placeHover.price > 0
    ? placeHover.queued ? 'Queued for this turn. Click to cancel it.'
      : `Click to buy for ${placeHover.price} Gold. ${placeSites.city}'s next tile costs ${placeHover.base} Gold${placeHover.ring > 1 ? `, and one ${placeHover.ring} tiles from the city costs ${tileRingPercent(placeHover.ring) - 100}% more` : ''}.`
    : placeSites.kind === 'tile' ? 'Not a tile this city can buy. Click a highlighted tile, or press Esc to cancel.'
    : placeSites.kind === 'improvement'
    ? placeHover
      ? improvementPlaceNote(placeSites.name, placeSites.intent, placeSites.faction, hoverTile, placeHover.gain!)
      : `Can't place ${placeSites.name} here. Click a highlighted tile, or press Esc to cancel.`
    : placeHover
    ? `${capitalise(theName(placeSites.name))} here gives up ${placeHover.lost ? yieldsText(placeHover.lost) : 'this tile\'s yield'}. Click to place it here.`
    : `${capitalise(theName(placeSites.name))} can't go here. Click a highlighted tile, or press Esc to cancel.`;
  return { placeOverlay, placeNote, placeRefusal };
}

/** The selected own city's aircraft: their range rings and the picker's candidates; a hovered strike target's forecast. */
export function useAirPicker(client: Pick<GameClient, 'forecast'> | null | undefined, view: PlayerView | null, selection: Selection, orders: Order[] | undefined,
  orderErrors: OrderErrors | undefined, hover: Hex | null | undefined, forecastTick: number, pingMode: boolean) {
  const air = useGame((s) => s.air);
  const airOverlay = useMemo(() => {
    if (!view || !selection) return null;
    const cityId = selection.kind === 'city' ? selection.id : selection.kind === 'air' ? view.aircraft?.find((a) => a.id === selection.id)?.city : null;
    return cityId == null ? null : airOverlayFor(view, cityId, air, orders, orderErrors);
  }, [selection, view, air, orders, orderErrors]);
  // Hovering a strike candidate on the map shows the same forecast card a ground unit's shot does.
  const airShot: { plane: { id: number }; unit: UnitView } | null = useMemo(() => {
    if (!view || !airOverlay || airOverlay.pickKind !== 'strike' || !hover || !airOverlay.candidates.some((c) => hexEq(c, hover))) return null;
    const plane = (view.aircraft ?? []).find((a) => a.id === air.plane && a.owner === view.me);
    const city = plane && view.cities.find((c) => c.id === plane.city);
    return plane && city ? { plane, unit: aircraftAsUnit(plane, city) } : null;
  }, [view, airOverlay, hover, air.plane]);
  const airForecast: BattleForecast | null = useMemo(() => {
    if (!client || !view || !airShot || !hover || pingMode) return null;
    try { return client.forecast(view.me, airShot.plane.id, hover, 'Ranged'); } catch { return null; }
  }, [client, view, airShot, hover, forecastTick, pingMode]); // eslint-disable-line react-hooks/exhaustive-deps
  return { airOverlay, airShot, airForecast };
}

/** Tile purchases queued this turn, with their prices (a mark and a price chip on each). */
export function useQueuedBuys(view: PlayerView | null, orders: Order[] | undefined): { tile: Hex; price: number }[] {
  return useMemo(() => {
    if (!view || view.finished) return [];
    return (orders ?? []).flatMap((o) => {
      if (o.type !== 'BuyTile') return [];
      const city = view.cities.find((c) => c.id === o.city && c.owner === view.me);
      const price = city?.detail?.buyable_tiles.find((b) => hexEq(b.tile, o.tile))?.price;
      return price === undefined ? [] : [{ tile: o.tile, price }];
    });
  }, [view, orders]);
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
export function pickerClick(h: Hex): boolean {
  const s = useGame.getState();
  const v = s.views?.[s.seat];
  if (!v) return false;
  // Placing a tile-chosen build: a lit tile is the pick (the city panel turns it into the order);
  // any other click cancels the placement and acts as usual. Buying a tile queues its order here.
  if (s.place) {
    const own = s.selection?.kind === 'city' && s.selection.id === s.place.city ? v.cities.find((c) => c.id === s.place!.city && c.owner === v.me) : undefined;
    if (s.place.intent === 'tile') {
      const tag = own ? tilePurchasePreview(own, v, s.orders[s.seat], s.errors[s.seat]).tags.find((t) => hexEq(t.tile, h)) : undefined;
      if (!v.finished && own && tag?.affordable) {
        s.set({ place: null });
        s.editOrders((ord) => toggleBuyTile(ord, own.id, h), 'purchase');
        feel.select();
        return true;
      }
      // A lit tile the treasury cannot pay is refused in place: the mode stays open and the tile card (still under the cursor) says why.
      if (own && tag) return true;
    } else if (s.place.improvement) {
      const queued = own?.detail ? productionQueue(s.orders[s.seat] ?? [], own.id, own.detail.producing, own.detail.production_queue ?? []) : [];
      const claimed = (tile: Hex) => queued.some((item) => item?.kind === 'Improvement' && hexEq(item.tile, tile))
        || (s.orders[s.seat] ?? []).some((ord) => ord.type === 'BuyItem' && ord.city === own?.id && ord.item.kind === 'Improvement' && hexEq(ord.item.tile, tile));
      if (!v.finished && own?.detail?.options.some((o) =>
        o.item.kind === 'Improvement'
        && o.item.improvement === s.place!.improvement
        && o.improvement && !o.improvement.resource && !o.improvement.repair
        && hexEq(o.item.tile, h)
        && !claimed(h))) {
        s.set({ place: { ...s.place, pick: h } });
        feel.select();
        return true;
      }
    } else if (!v.finished && own?.detail?.options.some((o) => o.item.kind === 'Wonder' && o.item.building === s.place!.building && hexEq(o.item.tile, h))) {
      s.set({ place: { ...s.place, pick: h } });
      feel.select();
      return true;
    }
    s.set({ place: null });
  }
  // The aircraft picker is open on the selected city: a click on one of its ringed candidates orders it.
  if ((s.selection?.kind === 'city' || s.selection?.kind === 'air') && s.air.plane !== null && s.air.what) {
    const city = v.cities.find((c) => c.id === (s.selection!.kind === 'city' ? s.selection!.id : v.aircraft?.find((a) => a.id === s.air.plane)?.city) && c.owner === v.me);
    const plane = (v.aircraft ?? []).find((a) => a.id === s.air.plane && a.owner === v.me);
    const pick = city && plane ? pickerCandidates(v, city, plane, s.air.what, s.orders[s.seat] ?? []).find((c) => hexEq(c.at, h)) : undefined;
    if (plane && pick?.peaceTeam !== undefined && !v.finished) {
      // A team at Peace: ask about War first, as for a ground unit's shot; the strike goes in with the declaration.
      s.set({ air: { plane: null, what: null, hover: null } });
      promptWar(pick.peaceTeam, plane.id, h, true, true);
      return true;
    }
    if (plane && pick && !v.finished) {
      s.editOrders((ord) => setAirOrder(ord, s.air.what === 'strike' ? { type: 'AirStrike', plane: plane.id, target: h } : s.air.what === 'recon' ? { type: 'AirRecon', plane: plane.id, target: h } : { type: 'Rebase', plane: plane.id, to: pick.city!.id }), 'commit');
      s.set({ air: { plane: null, what: null, hover: null } });
      return true;
    }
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
