// The lens bar on the minimap
// and the Settle lens's words on a tile: its site card and, on land that is not
// a site, why not.
import { useMemo } from 'react';
import { isFighter } from '../airText';
import { itemName } from '../data';
import { COLONIA_RING_KEY, isColoniaFounder } from '../goalCities';
import { tileIndex } from '../hex';
import { settlementSite } from '../settlement';
import { useGame } from '../store';
import type { Hex, PlayerView, UnitView } from '../types';
import { pinBlocked, pinTooClose, editPins } from '../mapPins';
import { useEmpire } from './empire';
import { LensSwitcher } from './LensSwitcher';
import { Minimap } from './Minimap';
import { clearTouch, setTapPreview, setTouchInfo } from './mapTouch';
import { settleTileNote } from './settleAdvice';
import type { useMapLens } from './useMapLens';

type MapLensState = ReturnType<typeof useMapLens>;

/** The lens bar on the minimap (the desktop frame shows only its label).
 * `onInspect` runs when a recommended site is picked, after the map jumps there and opens the site's card. */
export function MapLensBar({ view, ownSel, lens, desk, onInspect }: { view: PlayerView | null; ownSel: UnitView | null; lens: MapLensState; desk: boolean; onInspect(): void }) {
  const selection = useGame((s) => s.selection);
  const canPin = useGame((s) => s.canPin());
  const { settleUnit, key, pins } = lens;
  // The small map is put away on the Empire map. The bar of a lens that is on stays, to say what its colours mean and to turn it off.
  const flat = useEmpire((s) => s.empire) && lens.lens !== 'default';
  const bar = <LensSwitcher hasFighters={view?.aircraft?.some((a) => a.owner === view.me && isFighter(a.kind))}
    hasCoverage={lens.lens === 'air' && !!lens.lensTiles.length} players={view?.players ?? []} me={view?.me} lens={lens.lens} collapsed={!!selection || desk} docked={!desk && !flat} flat={flat}
    onChange={(next) => { clearTouch(); useGame.getState().setPinMode(false); lens.setLens(next); }}
    pins={canPin && key && !flat ? { on: lens.pinning, count: pins.length, toggle: () => { clearTouch(); useGame.getState().setPinMode(!lens.pinning); }, clear: () => editPins(key, () => []) } : undefined} sites={lens.sites} settlerId={settleUnit?.id ?? null}
    founderInHand={!!settleUnit && ownSel?.id === settleUnit.id} coloniaFounder={!!lens.scoreView && !!settleUnit && isColoniaFounder(lens.scoreView, settleUnit.id)} ringKey={COLONIA_RING_KEY}
    founderName={settleUnit ? itemName({ kind: 'Unit', unit: settleUnit.kind }, view?.players.find((p) => p.id === settleUnit.owner)?.faction) : undefined}
    onInspect={(hex) => {
      useGame.getState().jumpTo(hex);
      onInspect();
      setTapPreview(null);
      setTouchInfo({ hex, context: false, placement: 'bottom' });
    }} />;
  return <><Minimap lenses={flat ? undefined : bar} />{flat && bar}</>;
}

/** Why a tile near a pin has no shading while pinning. */
export const PIN_TOO_CLOSE = 'Too close to your pin. Remove that pin to put a city here.';

/** The Settle lens's words for the inspected tile (the touch card's, else the hovered one once its card may show):
 * the site card's facts, and for the hovered explored land that is not a site, why it is not (the core's rule). */
export function useSettleCard(view: PlayerView | null, lens: MapLensState, inspectedHex: Hex | null | undefined, hovered: Hex | null | undefined) {
  const { scoreView, scoreUnit, reserved, founding, siteAt, sitesByHex, pinning, pins, pinAt } = lens;
  const inspectedScore = inspectedHex ? siteAt(inspectedHex) : undefined;
  const inspectedSite = useMemo(() => {
    if (!scoreView || !scoreUnit || !inspectedScore) return null;
    const site = settlementSite(scoreView, scoreUnit, inspectedScore.pos, reserved, founding);
    return site ? { ...site, rank: inspectedScore.rank } : null;
  }, [scoreView, scoreUnit, inspectedScore, reserved, founding]);
  // A finger has no hover: the tapped tile stands in for it.
  const hover = hovered ?? inspectedHex;
  const hoverTile = view && hover ? view.tiles[tileIndex(hover, view.width, view.height)] : null;
  const blockedSiteNote = useMemo(() => {
    if (view && hover && pinAt(hover) && pinBlocked(view, hover)) return settleTileNote(view, hover);
    if (view && hover && pinning && hoverTile?.explored && !settleTileNote(view, hover) && pinTooClose(view, pins, hover)) return PIN_TOO_CLOSE;
    if (lens.lens !== 'settle' || !view || !hover || !hoverTile?.explored || !hoverTile.terrain || !scoreUnit || siteAt(hover)) return undefined;
    return settleTileNote(view, hover);
  }, [lens.lens, view, hover?.q, hover?.r, hoverTile, scoreUnit, sitesByHex, pinning, pins]); // eslint-disable-line react-hooks/exhaustive-deps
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
