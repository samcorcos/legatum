// The forecast strip (docs/design/phone-native/02-spec.md, "Attack and the forecast"; issue 2112): a tap on a tagged
// target aims at it, and the unit's tray becomes this short strip. The outcome in words, coloured by its own claim;
// both sides as numbers on health bars (a city's Walls first); one plain warning when something changes the decision;
// "Why?" with the strengths, which opens every number with its breakdown (WhySheet.tsx); and the one filled order. A second tap on the target gives
// the same order. Every number comes from the shared forecast model (forecastModel.ts), as the desktop card's do.
import { useCallback, useState } from 'react';
import { forecastModel, forecastStrip, type ForecastStrip as Strip, type StripSide } from '../../forecastModel';
import { hexEq } from '../../hex';
import type { ForecastAim } from '../../map/forecastAim';
import { isCalmRouteNote } from '../../path';
import { useGame } from '../../store';
import type { PlayerView } from '../../types';
import { forecastWhy } from '../../forecastWhy';
import { bombardText, occupationLockShort } from '../../ui/forecastWarnings';
import { Icon } from '../../ui/index';
import { WhySheet } from './WhySheet';
import './combat.css';

/** A side's health (and a city's Walls): a bar of what is left, then `before → after` and the loss in red. The unit's
 * name alone, never "Your Spartan Hoplite" (it was cut at 320): yours is on the left, theirs carries its War badge. */
function Side({ side, mine, war }: { side: StripSide; mine: boolean; war?: boolean }) {
  const bar = (hp: number, after: number, max: number, stone = false) => (
    <span className={`m-fbar${stone ? ' walls' : ''}`} role="img" aria-label={`${hp} to ${after}`}>
      <i style={{ width: `${(Math.max(0, after) / Math.max(1, max)) * 100}%` }} />
      <i className="lost" style={{ width: `${(Math.max(0, hp - Math.max(0, after)) / Math.max(1, max)) * 100}%` }} />
    </span>
  );
  return (
    <div className="m-fside" data-testid={mine ? 'strip-you' : 'strip-them'}>
      <div className="m-fname"><b>{side.name}</b>{war && <span className="m-rb">War</span>}</div>
      {side.walls && <div className="m-fhp" data-testid="strip-walls">
        <span className="m-fword">Walls</span>{bar(side.walls.hp, side.walls.after, side.walls.max, true)}
        <span className="m-num">{side.walls.hp} → <b>{side.walls.after}</b></span>
        {side.walls.after < side.walls.hp && <span className="m-neg">−{side.walls.hp - side.walls.after}</span>}
      </div>}
      <div className="m-fhp" data-testid={mine ? 'strip-you-hp' : 'strip-them-hp'} data-after={side.lost ? 'lost' : side.after}>
        {side.walls && <span className="m-fword">Health</span>}
        {bar(side.hp, side.lost ? 0 : side.after, side.max)}
        {/* Sparta's kill heal reads as on the desktop card: "63 → 100" after the fight's loss (#2113 review). */}
        <span className="m-num">{side.hp} → {side.lost ? <b>lost</b> : side.healTo ? <>{side.after !== side.hp && <>{side.after} → </>}<b>{side.healTo}</b></> : <b>{side.after}</b>}</span>
        {/* No loss figure after a heal: the chain already shows it, and "−35" ran off the tray at 320 (#2174). */}
        {!side.lost && !side.healTo && side.after < side.hp && <span className="m-neg">−{side.hp - side.after}</span>}
      </div>
    </div>
  );
}

/** The strip itself, for a land unit's aim or an aircraft's strike. `warn`: the one line that changes the decision. */
export function StripView({ s, warn, blocked, canOrder, onOrder, onClose, onWhy, testid }: {
  s: Strip; warn: string | null; blocked: string | null; canOrder: boolean; onOrder: () => void; onClose: () => void; onWhy: () => void; testid: string;
}) {
  return (
    <section className="m-fl m-tray m-forecast" data-map-aim data-testid={testid} data-mark={s.mark} aria-label={s.title}>
      <div className="m-th">
        <h2 className={`m-fhead ${s.tone}`} data-testid="strip-headline">
          {s.mark === 'win' && <Icon name="ui-check" size={16} />}{s.mark === 'loss' && <Icon name="ui-alert" size={16} />}{s.title}
        </h2>
        <span className="m-grow" />
        <button type="button" className="m-x" aria-label="Close forecast" onClick={onClose}><Icon name="ui-cross" size={16} /></button>
      </div>
      {s.line && <p className="m-line" data-testid="strip-line">{s.line}</p>}
      {s.you && s.them && <div className="m-fc"><Side side={s.you} mine /><Side side={s.them} mine={false} war /></div>}
      {(blocked ?? warn) && <p className="m-line warn" role="alert" data-testid="strip-warning">{blocked ?? warn}</p>}
      <div className="m-aim">
        {/* A jump in health says why next to "Why?" (Sparta's kill heal, #2160). */}
        <button type="button" className="m-link m-grow m-why" data-testid="strip-why" onClick={onWhy}>
          {s.why && <span className="m-why-note" data-testid="strip-why-note">{s.why} </span>}
          Why?{s.strength && <> Strength <span className="m-num">{s.strength[0]}</span> vs <span className="m-num">{s.strength[1]}</span></>}
        </button>
        {canOrder && <button type="button" className="m-btn pri" data-primary-action data-testid="strip-order" disabled={!!blocked} onClick={onOrder}>{s.verb}</button>}
      </div>
    </section>
  );
}

/** The plain warning a strip carries, first that applies: a route that halts, the last-city revolt, the occupation lock
 * (in one line: the rest of its rule is behind "Why?"), a fight that leaves the winner exposed. Everything else is in
 * the breakdown behind "Why?". */
function warning(m: ReturnType<typeof forecastModel>, routeWarning: string | null, view: PlayerView, aim: ForecastAim): string | null {
  if (routeWarning && !isCalmRouteNote(routeWarning)) return routeWarning;
  const lock = m.lockWarning ? occupationLockShort(view, aim.unit, m.city ?? undefined) ?? m.lockWarning : null;
  return m.rebelWarning ?? lock ?? (m.aftermath?.severe ? m.aftermath.line : null) ?? m.risk ?? null;
}

/** The strip for the attack a tap aimed (published by the map: map/forecastAim.ts). */
export function ForecastStrip({ aim, view: planning }: { aim: ForecastAim; view: PlayerView }) {
  // A War declared this turn is in force for the attack (#2099): the model reads the map's projected view.
  const view = aim.view ?? planning;
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const [why, setWhy] = useState(false);
  const closeWhy = useCallback(() => setWhy(false), []);
  const f = aim.forecast;
  const m = forecastModel(f, aim.ranged, view, aim.unit, aim.target, orders, aim.assault, aim.partners, aim.combined);
  const city = view.cities.find((c) => hexEq(c.pos, aim.target));
  const s = forecastStrip(f, m, { ranged: aim.ranged, reachTurns: aim.reachTurns, canShoot: !!aim.shot, doomed: aim.doomed, bombard: bombardText(f, city?.name ?? null, false) });
  return <>
    <StripView s={s} testid="forecast-strip" warn={s.mark === 'later' || s.mark === 'bombard' ? (aim.routeWarning && !isCalmRouteNote(aim.routeWarning) ? aim.routeWarning : null) : warning(m, aim.routeWarning, view, aim)}
      blocked={aim.blocked} canOrder={!aim.doomed} onOrder={aim.confirm} onClose={aim.cancel} onWhy={() => setWhy(true)} />
    {why && <WhySheet why={forecastWhy(f, m, view, aim.unit, aim.target, { ranged: aim.ranged, reachTurns: aim.reachTurns, doomed: aim.doomed, combined: aim.combined,
      shot: aim.shot ? { f: aim.shot, m: forecastModel(aim.shot, true, view, aim.unit, aim.target, orders) } : null, routeWarning: aim.routeWarning, bowNote: aim.bowNote })} onClose={closeWhy} />}
  </>;
}
