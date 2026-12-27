// What both maps (MapCanvas and rustmap/RustMap.tsx) show around the map for the lens: the lens bar on the minimap
// (on a phone, the shell's Lens sheet), and the Settle lens's words on a tile: its site card and, on land that is not
// a site, why not.
import { useMemo } from 'react';
import { isFighter } from '../airText';
import { itemName } from '../data';
import { coloniaRingKey, isColoniaFounder } from '../goalCities';
import { tileIndex } from '../hex';
import { settlementSite } from '../settlement';
import { useGame } from '../store';
import type { Hex, PlayerView, UnitView } from '../types';
import { LensSwitcher } from './LensSwitcher';
import { Minimap } from './Minimap';
import { clearTouch, setTapPreview, setTouchInfo } from './mapTouch';
import { settleTileNote } from './settleAdvice';
import type { useMapLens } from './useMapLens';

type MapLensState = ReturnType<typeof useMapLens>;

/** The lens bar: on the minimap on a computer (the desktop frame shows only its label), the Lens sheet on a phone.
 * `onInspect` runs when a recommended site is picked, after the map jumps there and opens the site's card. */
export function MapLensBar({ view, ownSel, lens, phone, desk, onInspect }: { view: PlayerView | null; ownSel: UnitView | null; lens: MapLensState; phone: boolean; desk: boolean; onInspect(): void }) {
  const selection = useGame((s) => s.selection);
  const { settleUnit } = lens;
  const bar = <LensSwitcher hasFighters={view?.aircraft?.some((a) => a.owner === view.me && isFighter(a.kind))}
    hasCoverage={lens.lens === 'air' && !!lens.lensTiles.length} players={view?.players ?? []} me={view?.me} lens={lens.lens} collapsed={!!selection || desk} docked={!phone && !desk} shell={phone}
    onChange={(next) => { clearTouch(); lens.setLens(next); }} sites={lens.sites} settlerId={settleUnit?.id ?? null}
    founderInHand={!!settleUnit && ownSel?.id === settleUnit.id} coloniaFounder={!!view && !!settleUnit && isColoniaFounder(view, settleUnit.id)} ringKey={coloniaRingKey(view)}
    founderName={settleUnit ? itemName({ kind: 'Unit', unit: settleUnit.kind }, view?.players.find((p) => p.id === settleUnit.owner)?.faction) : undefined}
    onInspect={(hex) => {
      useGame.getState().jumpTo(hex);
      onInspect();
      setTapPreview(null);
      setTouchInfo({ hex, context: false, placement: 'bottom' });
    }} />;
  return phone ? bar : <Minimap lenses={bar} />;
}

/** The Settle lens's words for the inspected tile (the touch card's, else the hovered one once its card may show):
 * the site card's facts, and for the hovered explored land that is not a site, why it is not (the core's rule). */
export function useSettleCard(view: PlayerView | null, lens: MapLensState, inspectedHex: Hex | null | undefined, hover: Hex | null | undefined) {
  const { scoreView, scoreUnit, reserved, siteAt, sitesByHex } = lens;
  const inspectedScore = inspectedHex ? siteAt(inspectedHex) : undefined;
  const inspectedSite = useMemo(() => {
    if (!scoreView || !scoreUnit || !inspectedScore) return null;
    const site = settlementSite(scoreView, scoreUnit, inspectedScore.pos, reserved);
    return site ? { ...site, rank: inspectedScore.rank } : null;
  }, [scoreView, scoreUnit, inspectedScore, reserved]);
  const hoverTile = view && hover ? view.tiles[tileIndex(hover, view.width, view.height)] : null;
  const blockedSiteNote = useMemo(() => {
    if (lens.lens !== 'settle' || !view || !hover || !hoverTile?.explored || !hoverTile.terrain || !scoreUnit || siteAt(hover)) return undefined;
    return settleTileNote(view, hover);
  }, [lens.lens, view, hover?.q, hover?.r, hoverTile, scoreUnit, sitesByHex]); // eslint-disable-line react-hooks/exhaustive-deps
  if (lens.lens === 'air' && view && inspectedHex) {
    const index = tileIndex(inspectedHex, view.width, view.height);
    if (view.tiles[index]?.explored) {
      const count = lens.lensTiles.find((tile) => tile.index === index)?.fighters ?? 0;
      const note = count === 1 ? 'One of your Fighters can reach this tile.' : count ? `${count} of your Fighters can reach this tile.` : 'None of your Fighters can reach this tile.';
      return { inspectedSite, blockedSiteNote: note };
    }
  }
  return { inspectedSite, blockedSiteNote };
}
