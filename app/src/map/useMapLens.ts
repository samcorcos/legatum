// The map's lens and overlays: the chosen lens per seat, the temporary Settle lens a
// selected founder brings, the scored city sites, and the tiles each lens and overlay marks.
import { useEffect, useMemo, useState } from 'react';
import type { Hex, Order, PlayerView, UnitView } from '../types';
import { foundingThisTurn, isReadyFounder, reservedSettlements, settlementScores } from '../settlement';
import { buildLensTiles, resolveLens, type MapLens } from './lenses';
import { buildOverlayTiles, useOverlays } from './overlays';
import { pinKey, useGame } from '../store';
import { editPins, openPins, pinTooClose, pinsOf, usePins } from '../mapPins';
import { hexEq } from '../hex';
import { coloniaView } from '../goalCities';
import { airCoverage } from './airCoverage';
import { withProxySettler } from './settleAdvice';

export function useMapLens(view: PlayerView | null, ownSel: UnitView | null, seat: number, orders: Order[]) {
  const [lensChoices, setLensChoices] = useState<Record<number, MapLens>>({});
  const [settlerLens, setSettlerLens] = useState<{ seat: number; unit: number; lens: MapLens } | null>(null);
  const selectedSettler = view && ownSel && !ownSel.exit_path && isReadyFounder(view, ownSel) ? ownSel : null;
  // Auto-Settle is temporary; it never overwrites a player's chosen lens.
  const pinning = useGame((s) => s.pinMode);
  const lens = pinning ? 'settle' : resolveLens(seat, selectedSettler?.id ?? null, lensChoices, settlerLens);
  const key = useGame(pinKey);
  const saved = usePins((s) => pinsOf(s.games, key));
  const pins = useMemo(() => view ? openPins(view, saved) : [], [view, saved]);
  // A pin whose city stands is done for good, even if that city later falls.
  useEffect(() => { if (view && key && pins.length < saved.length) editPins(key, (list) => openPins(view, list)); }, [view, key, pins, saved]);
  // Overlays are the viewer's own and ride through every lens, auto-Settle included.
  const overlays = useOverlays();
  useEffect(() => { setSettlerLens(null); }, [seat, selectedSettler?.id]);
  const setLens = (next: MapLens) => {
    setLensChoices((choices) => ({ ...choices, [seat]: next }));
    if (selectedSettler) setSettlerLens({ seat, unit: selectedSettler.id, lens: next });
  };
  useEffect(() => {
    const choose = (e: Event) => setLens((e as CustomEvent<MapLens>).detail);
    window.addEventListener('legatum:choose-lens', choose);
    return () => window.removeEventListener('legatum:choose-lens', choose);
  }, [seat, selectedSettler?.id]);
  const settleUnit = selectedSettler ?? (lens === 'settle' ? view?.units.find((u) => u.owner === view.me && isReadyFounder(view, u)) : null);
  // No Settler on the map: the lens still marks the explored map, scored for a stand-in Settler at the capital.
  const proxy = useMemo(() => view && lens === 'settle' && !settleUnit ? withProxySettler(view) : null, [view, lens, settleUnit]);
  const scoreUnit = settleUnit ?? proxy?.unit ?? null;
  const scoreView = useMemo(() => proxy?.view ?? (view && coloniaView(view, orders)), [proxy, view, orders]);
  // While pinning, a pinned site counts as taken: the top three skip it, and the tiles too close to it lose their shading.
  // A Settler on its way to a pin still sees that site scored as usual.
  const reserved = useMemo(() => view && scoreUnit ? [...reservedSettlements(view, scoreUnit.id, orders), ...(pinning ? pins : [])] : [], [view, scoreUnit, orders, pinning, pins]);
  const founding = useMemo(() => view && scoreUnit ? foundingThisTurn(view, scoreUnit.id, orders) : [], [view, scoreUnit, orders]);
  const sites = useMemo(() => scoreView && scoreUnit && lens === 'settle'
    ? settlementScores(scoreView, scoreUnit, reserved).filter((s) => !pinning || !pinTooClose(scoreView, pins, s.pos)) : [], [scoreView, scoreUnit, lens, reserved, pinning, pins]);
  const sitesByHex = useMemo(() => new Map(sites.map((s) => [`${s.pos.q},${s.pos.r}`, s])), [sites]);
  const siteAt = (h: Hex) => sitesByHex.get(`${h.q},${h.r}`);
  const held = useGame((s) => view ? s.airHeld[view.me] : undefined);
  const lensTiles = useMemo(() => {
    if (!view) return [];
    return lens === 'air' ? airCoverage(view, orders, held) : buildLensTiles(view, lens, sites);
  }, [view, lens, sites, orders, held]);
  const overlayTiles = useMemo(() => view ? buildOverlayTiles(view, overlays) : { yields: [] }, [view, overlays]);
  const pinAt = (h: Hex) => pins.some((p) => hexEq(p, h));
  return { key, pinning, pins, pinAt, lens, setLens, overlays, settleUnit, scoreUnit, scoreView, reserved, founding, sites, sitesByHex, siteAt, lensTiles, overlayTiles };
}
