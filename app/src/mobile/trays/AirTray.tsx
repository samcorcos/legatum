// The air tray (docs/design/phone-native/02-spec.md, "Air wing"; issue 2112): tapping an airbase, or a city with
// aircraft, shows its hangar as compact rows (health, whether its one order this turn is still free, and what it is
// doing), and the selected aircraft's answers as orbs. Strike aims on the map: every target in reach is tagged, the
// tray shrinks to one line with a List button for targets off screen, a tap on a target shows the forecast strip, and a
// second tap (or Strike) orders it. What it can be told and which answer leads is the desktop card's own rule
// (airWing.ts::airChoices). More opens the air wing page (pages/AirWingPage.tsx): the base's aircraft, range and strength,
// rebase, the upgrade, the name, the record and Disband.
import { useCallback, useEffect, useMemo, useState } from 'react';
import { airChoices, aircraftAsUnit, peaceStrikeText, peaceWord, strikeTargets, withoutAsk, type Spot, type StrikeTarget } from '../../airWing';
import { distance, hexEq } from '../../hex';
import { RULES, itemName } from '../../data';
import { bearing, factionIfMet } from '../../empires';
import { promptWar } from '../../commands';
import { queuedWarTeams, relationKindOf, withQueuedWars } from '../../diplomacy';
import { warForecast } from '../../map/targetTags';
import { feel } from '../../feel';
import { forecastModel, forecastStrip, strikeOutcome, targetTag } from '../../forecastModel';
import { pickerClick } from '../../map/tilePickers';
import { clearAirOrder, pendingPromoteOrder } from '../../orders';
import { upperFirst } from '../../plural';
import { isReadOnlyObserver, useGame } from '../../store';
import type { AirPick, AircraftView, CityView, Hex, PlayerView } from '../../types';
import { unitCardUrl, unitThumbUrl } from '../../unitArt';
import { bombardText } from '../../ui/forecastWarnings';
import { Icon } from '../../ui/index';
import { UNSUPPLIED_STRENGTH_PERCENT } from '../../resources';
import { unsuppliedConverterHint, unsuppliedManufacturedGood } from '../../industry';
import { forecastWhy } from '../../forecastWhy';
import { AirWingPage } from '../pages/AirWingPage';
import { useConnectionOver } from '../shared';
import { StripView } from './ForecastStrip';
import { WhySheet } from './WhySheet';
import { OrbButton } from './UnitTray';
import type { Orb } from './unitOrbs';

const setAir = (plane: number | null, what: AirPick | null, hover: Hex | null = null) => useGame.getState().set({ air: { plane, what, hover } });

/** Keep the same action name as the card, shortening only Wait. */
const holdWord = (label: string) => (label === 'Wait for target' ? 'Wait' : label);

/** The forecasts for what this aircraft can hit now (core `forecast_air_strike`), best first. */
function useStrikeTargets(view: PlayerView, plane: AircraftView, reach: ReturnType<typeof airChoices>['reach'], enabled: boolean): StrikeTarget[] {
  const client = useGame((s) => s.client);
  const orders = useGame((s) => s.orders[s.seat]);
  const errors = useGame((s) => s.errors[s.seat]);
  const tick = useGame((s) => s.forecastTick);
  return useMemo(() => {
    if (!enabled || !client) return [];
    const promote = pendingPromoteOrder(orders ?? [], plane.id);
    // A War declared this turn opens before the strike lands, so its targets have a forecast (#2099).
    const w = warForecast(client, view, orders ?? [], errors);
    return strikeTargets(reach.hostile, reach.peaceful, (at) => {
      try { return w.forecast(plane.id, at, 'Ranged', promote ? [{ unit: plane.id, perk: promote.perk }] : undefined); } catch { return null; }
    });
  }, [enabled, client, view, plane.id, reach, orders, errors, tick]); // eslint-disable-line react-hooks/exhaustive-deps
}

/** A hangar row's status while its order is free: the order pip already says it needs orders, so the words say why
 *  ("At Peace with Byzantium"), whole in the narrow column (#2131). The shared status keeps the prefix elsewhere. */
const rowStatus = (status: string): string => status.replace(/^Needs orders · (.)/, (_, c: string) => c.toUpperCase());

export function AirTray({ plane, view }: { plane: AircraftView; view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const held = useGame((s) => s.airHeld[view.me]);
  const air = useGame((s) => s.air);
  const readOnly = useGame(isReadOnlyObserver);
  const quiet = useConnectionOver();
  const [more, setMore] = useState(false);
  const [list, setList] = useState(false);
  // An order from the page that aims on the map (Recon, Strike, Rebase) puts the page away, as the unit page does.
  useEffect(() => { if (air.what && air.plane === plane.id) setMore(false); }, [air.what, air.plane, plane.id]);
  const city = view.cities.find((c) => c.id === plane.city);
  if (!city) return null;
  const shown = air.plane === plane.id ? air.what : null;
  const c = airChoices(view, city, plane, orders, errors, held, shown, readOnly);
  const faction = view.players.find((p) => p.id === plane.owner)?.faction;
  const name = itemName({ kind: 'Unit', unit: plane.kind }, faction);
  const close = () => useGame.getState().select(null);
  const over = readOnly || view.finished;

  // Aiming: the strip for the aimed target, else one line while the map is the control.
  if (shown && !over) {
    const aimed = shown === 'strike' && air.hover ? air.hover : null;
    if (aimed && c.reach.hostile.some((s) => hexEq(s.at, aimed))) return <AirStrikeStrip plane={plane} city={city} view={view} target={aimed} />;
    const line = shown === 'strike' ? { title: c.canStrike ? 'Tap a target to strike' : 'No target to strike this turn', sub: `${reachWords(view, c.reach.hostile.length, c.reach.peaceful)} · ${name} from ${city.name}` }
      : shown === 'recon' ? { title: 'Tap a tile to scout', sub: `You see ${RULES.reconRadius} tiles around it next turn` }
      : { title: 'Tap a city to move it there', sub: `${c.rebases.filter((r) => r.available).length} with room · ${name} from ${city.name}` };
    return <>
      <section className="m-fl m-tray m-air-aim" data-testid="air-aim" aria-label={line.title}>
        <div className="m-aim">
          <p data-testid="phone-targeting">{line.title}<small>{line.sub}</small></p>
          {shown === 'strike' && <button type="button" className="m-btn" data-testid="air-target-list" onClick={() => { setList(true); feel.select(); }}><Icon name="ui-chevron-up" size={16} />List</button>}
          <button type="button" className="m-x" aria-label="Stop aiming" onClick={() => setAir(null, null)}><Icon name="ui-cross" size={16} /></button>
        </div>
      </section>
      {list && <AirTargetSheet plane={plane} city={city} view={view} reach={c.reach} onClose={() => setList(false)} />}
    </>;
  }

  const planes = (view.aircraft ?? []).filter((a) => a.city === city.id && a.owner === plane.owner);
  const promote = !!plane.promotion_choices && !pendingPromoteOrder(orders, plane.id);
  const ordered = c.state.kind === 'ordered' || !!c.refused;
  const pick = (what: AirPick) => { setAir(plane.id, what); feel.select(); };
  const s = useGame.getState();
  const orbs: Orb[] = [];
  if (!over) {
    if (promote) orbs.push({ key: 'promote', label: 'Promote', icon: 'effect-insight', primary: true, onClick: () => useGame.getState().set({ promotionModalOpen: true }) });
    if (ordered) orbs.push({ key: 'cancel', label: 'Cancel order', icon: 'ui-cross', onClick: () => s.editOrders((o) => clearAirOrder(o, plane.id)) });
    else {
      if (c.inReach > 0) orbs.push({ key: 'strike', label: 'Strike', sub: c.reach.hostile.length || !c.reach.peaceful.length ? `${c.reach.hostile.length} target${c.reach.hostile.length === 1 ? '' : 's'}` : upperFirst(peaceWord(view, c.reach.peaceful)), icon: 'unit-bomber', primary: !promote && c.strikePrimary, onClick: () => pick('strike') });
      if (c.healOffered && c.healPrimary) orbs.push({ key: 'heal', label: 'Heal', icon: 'mark-heal', primary: !promote, on: c.healing, onClick: () => s.healAir(plane.id) });
      if (c.showHold) orbs.push({ key: 'hold', label: holdWord(c.holdLabel), icon: c.fighter ? 'fortify' : 'mark-sleep', primary: !promote && c.holdPrimary, on: c.answered || (c.fighter && c.asleep),
        onClick: () => (c.holdSleeps ? s.sleepAir(plane.id) : s.holdAir(plane.id)) });
      if (c.healOffered && !c.healPrimary) orbs.push({ key: 'heal', label: 'Heal', icon: 'mark-heal', on: c.healing, onClick: () => s.healAir(plane.id) });
      if (c.showSkip) orbs.push({ key: 'skip', label: 'Skip turn', icon: 'mark-skip', on: c.answered, onClick: () => s.holdAir(plane.id) });
      if (!c.reconWhy) orbs.push({ key: 'recon', label: 'Recon', icon: 'unit-scout', onClick: () => pick('recon') });
      if (c.canRebase) orbs.push({ key: 'rebase', label: 'Rebase', icon: 'mark-move', onClick: () => pick('rebase') });
    }
  }
  // Once an online connection is over, the banner's Rejoin or Reclaim is the one filled button.
  if (quiet) for (const o of orbs) o.primary = false;
  const shownOrbs = orbs.slice(0, 4);
  shownOrbs.push({ key: 'more', label: 'More', icon: 'ui-chevron-up', onClick: () => { setMore(true); feel.select(); } });

  // The page takes the tray's place (one bottom surface), as the unit page does for a unit, with the orders the tray had
  // no room for (Recon past the fourth orb, say) at its foot.
  if (more) return <AirWingPage plane={plane} city={city} view={view} rest={orbs.slice(4)} onClose={() => setMore(false)} />;
  return <>
    <section className="m-fl m-tray m-air" data-testid="air-tray" data-advisor-actions aria-label={`${city.name} aircraft`} data-plane={plane.id} data-air-state={c.state.kind}>
      <ul className="m-rows m-hangar" aria-label={`Aircraft based in ${city.name}`}>
        {planes.map((a, i) => {
          const ac = a.id === plane.id ? c : airChoices(view, city, a, orders, errors, held, null, readOnly);
          const art = unitThumbUrl(a.kind, faction) ?? unitCardUrl(a.kind, faction);
          const free = ac.state.kind !== 'ordered' && !ac.answered;
          return <li key={a.id} className={a.id === plane.id ? 'on' : undefined}>
            <button type="button" className="m-row m-plane" aria-pressed={a.id === plane.id} data-testid={`air-row-${a.id}`}
              onClick={() => { if (a.id !== plane.id) { useGame.getState().select({ kind: 'air', id: a.id }, true); feel.select(); } }}>
              {art ? <img className="m-row-art" src={art} alt="" width={40} height={40} draggable={false} /> : <span className="m-row-art" />}
              <span className="m-row-text">
                <span className="m-row-line"><b>{a.name ?? itemName({ kind: 'Unit', unit: a.kind }, faction)}</b>{i === 0 && <> <span className="m-mut">· {city.name}</span></>}</span>
                <small className={ac.refused || ac.stopped ? 'm-neg' : undefined}>{ac.state.kind === 'ready' && !ac.refused ? 'Ready' : free ? (quiet ? withoutAsk : rowStatus)(ac.status) : ac.status}</small>
              </span>
              <span className="m-plane-stats">
                <span className={`m-meter${a.hp < 35 ? ' low' : a.hp < 70 ? ' mid' : ''}`} role="img" aria-label={`Health ${a.hp}`}><i style={{ width: `${a.hp}%` }} /></span><b className="m-num">{a.hp}</b>
                <span className="m-pips" role="img" aria-label={free ? 'Its order this turn is free' : 'Its order this turn is given'}><i className={free ? '' : 'o'} /></span>
              </span>
            </button>
          </li>;
        })}
        {/* × for the tray sits on the first row: no title bar of its own. */}
        <li className="m-air-x"><button type="button" className="m-x" aria-label="Close aircraft" onClick={close}><Icon name="ui-cross" size={16} /></button></li>
      </ul>
      {(() => {
        const mfg = unsuppliedManufacturedGood(plane);
        if (!plane.unsupplied && !mfg) return null;
        return <p className="m-line warn" data-testid="air-unsupplied">{plane.unsupplied && mfg ? `No ${plane.unsupplied} or ${mfg}: −${UNSUPPLIED_STRENGTH_PERCENT}% strength` : plane.unsupplied ? `No ${plane.unsupplied}: −${UNSUPPLIED_STRENGTH_PERCENT}% strength` : `−${UNSUPPLIED_STRENGTH_PERCENT}%: no ${mfg} supply — ${unsuppliedConverterHint(mfg!)}`}</p>;
      })()}
      <div className="m-orbs">{shownOrbs.map((o) => <OrbButton key={o.key} o={o} finished={view.finished} />)}</div>
    </section>
  </>;
}

/** "3 in reach", or "1 at Peace" (or "1 allied") when only targets that need War first are in reach, or both. */
function reachWords(view: PlayerView, hostile: number, peaceful: Spot[]): string {
  const waiting = `${peaceful.length} ${peaceWord(view, peaceful)}`;
  return !peaceful.length ? `${hostile} in reach` : hostile ? `${hostile} in reach, ${waiting}` : waiting;
}

/** An aimed strike: the forecast strip, with its interception line in the headline when an Air Defence meets it. */
function AirStrikeStrip({ plane, city, view: planning, target }: { plane: AircraftView; city: CityView; view: PlayerView; target: Hex }) {
  const client = useGame((s) => s.client);
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]);
  const tick = useGame((s) => s.forecastTick);
  const [why, setWhy] = useState(false);
  const closeWhy = useCallback(() => setWhy(false), []);
  const unit = useMemo(() => aircraftAsUnit(plane, city), [plane, city]);
  // A War declared this turn opens before the strike lands (#2099): forecast and read it with that War in force.
  const { f, view } = useMemo(() => {
    if (!client) return { f: null, view: planning };
    const w = warForecast(client, planning, orders, errors);
    const promote = pendingPromoteOrder(orders, plane.id);
    try { return { f: w.forecast(plane.id, target, 'Ranged', promote ? [{ unit: plane.id, perk: promote.perk }] : undefined), view: w.view }; } catch { return { f: null, view: w.view }; }
  }, [client, planning, plane.id, target, orders, errors, tick]); // eslint-disable-line react-hooks/exhaustive-deps
  const back = () => useGame.getState().set({ air: { ...useGame.getState().air, hover: null } });
  // A target of a War declared this turn has no forecast until the War starts: the strike still goes in with it.
  if (!f) return (
    <section className="m-fl m-tray m-air-aim" data-testid="air-strike-strip" aria-label="Strike">
      <div className="m-aim">
        <p>Strike here<small>Strikes when the War starts · tap again</small></p>
        <button type="button" className="m-btn pri" data-primary-action data-testid="strip-order" onClick={() => pickerClick(target, true)}>Strike</button>
        <button type="button" className="m-x" aria-label="Close forecast" onClick={back}><Icon name="ui-cross" size={16} /></button>
      </div>
    </section>
  );
  const m = forecastModel(f, true, view, unit, target, orders);
  const targetCity = view.cities.find((c) => hexEq(c.pos, target));
  const s = forecastStrip(f, m, { ranged: true, air: true, bombard: bombardText(f, targetCity?.name ?? null, true) });
  return <>
    <StripView s={s} testid="air-strike-strip" warn={m.rebelWarning ?? null} blocked={null} canOrder onOrder={() => pickerClick(target, true)} onClose={back} onWhy={() => setWhy(true)} />
    {why && <WhySheet why={forecastWhy(f, m, view, unit, target, { ranged: true })} onClose={closeWhy} />}
  </>;
}

/** The target list: every target in reach as a row (what, whose, how far, the expected result), for targets off screen.
 * A row aims at its target, as a tap on the map does; a target at Peace asks about War first. */
function AirTargetSheet({ plane, city, view, reach, onClose }: { plane: AircraftView; city: CityView; view: PlayerView; reach: ReturnType<typeof airChoices>['reach']; onClose: () => void }) {
  const targets = useStrikeTargets(view, plane, reach, true);
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const unit = aircraftAsUnit(plane, city);
  // The tags read the view with this turn's surprise wars in force, as the forecasts do (#2099).
  const warView = withQueuedWars(view, queuedWarTeams(view, orders));
  const aimAt = (t: StrikeTarget) => {
    onClose();
    if (t.peace) { setAir(null, null); promptWar(t.spot.team, plane.id, t.at, true, true); return; }
    useGame.getState().set({ air: { plane: plane.id, what: 'strike', hover: t.at } });
    useGame.getState().jumpTo(t.at);
    feel.select();
  };
  return <>
    <div className="m-dim" aria-hidden="true" onClick={onClose} />
    <section className="m-fl m-sheet m-air-targets" role="dialog" aria-label="Targets in reach" data-testid="air-target-sheet">
      <div className="m-sh"><h2>Targets</h2><span className="m-mut">{reachWords(view, targets.filter((t) => !t.peace).length, targets.filter((t) => t.peace).map((t) => t.spot))}</span><span className="m-grow" />
        <button type="button" className="m-x" aria-label="Close targets" onClick={onClose}><Icon name="ui-cross" size={16} /></button></div>
      <div className="m-sheet-body">
        <ul className="m-rows">
          {targets.map((t) => {
            const [what, owner] = t.name.split(' · ');
            const relation = t.peace ? relationKindOf(view, t.spot.owner) ?? 'Peace' : 'War';
            const tag = t.forecast ? targetTag(t.forecast, (() => { try { return forecastModel(t.forecast!, true, warView, unit, t.at, orders); } catch { return null; } })()) : null;
            const result = t.peace ? peaceStrikeText(view, t.spot.team, orders) : !t.forecast ? 'When the War starts' : t.forecast.air_defence ? (t.forecast.air_defence_teammate ? 'Air Defence may stop it' : 'Air Defence stops it') : strikeOutcome(t.forecast, t.spot.city, itemName({ kind: 'Building', building: 'Walls' }, factionIfMet(view, t.spot.owner)));
            return <li key={`${t.at.q},${t.at.r}`}>
              <button type="button" className="m-row" data-testid="air-target-row" data-relation={relation} onClick={() => aimAt(t)}>
                <span className="m-row-text">
                  <span className="m-row-line"><b>{what}</b>{owner ? <span className="m-mut"> · {owner}</span> : null} <span className={`m-rb${t.peace ? ' peace' : ''}`}>{relation}</span></span>
                  <small>{distance(t.at, city.pos)} tiles {bearing(city.pos, t.at)} · {result}</small>
                </span>
                {tag && <span className={`m-ftag ${tag.tone}`}>{tag.tone === 'loss' ? `▼ ${tag.text}` : tag.text}</span>}
              </button>
            </li>;
          })}
        </ul>
      </div>
    </section>
  </>;
}
