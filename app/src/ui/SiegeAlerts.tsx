import { useState } from 'react';
import { useGame } from '../store';
import type { CityAlarm } from '../siege';
import { isOccupied, lastCitiesOccupied, lastCityWarning } from '../limitedWars';
import { feel } from '../feel';
import { counted, upperFirst } from '../plural';
import { isNoGoldPlayer, itemKey, itemName, sameItem, UNIT_STATS, unitClass } from '../data';
import { hexEq } from '../hex';
import { acceptedOrders, effectiveProduction } from '../orders';
import { withArticle } from '../resources';
import { thousands } from '../score';
import type { Order, OrderError, PlayerView, ProductionItem, ProductionOption } from '../types';
import { Icon } from './bits';
import { Tip } from './Tip';
import { cityNow, pendingSpend, purchasePreviews } from './productionPurchases';
import { useCityAlarms } from './useCityAlarms';
import { WALLS_STONE } from '../map/siegeMark';
import './siege.css';

/** What the attackers are doing, in plain sentences: "A Field Cannon from Sparta is hitting the Walls for about 75 a turn. One more is within 3 tiles."
 * Before any hit has landed, it says what they can do: "...can hit the Walls for about 75 a turn." (#1665). */
export function whoLine(a: CityAlarm): string {
  if (a.kind === 'approach') return `${a.force} from ${a.from} within 3 tiles.`;
  if (a.attackers.length) {
    const verb = !a.attackedLastTurn ? 'can hit' : a.attackers.length === 1 ? 'is hitting' : 'are hitting';
    const who = `${a.force.charAt(0).toUpperCase()}${a.force.slice(1)} from ${a.from} ${verb}`;
    const loss = a.walls > 0 ? `the ${a.wallsName ?? 'Walls'} for about ${a.wallsPerTurn} a turn` : `the city for about ${a.perTurn} health a turn`;
    const k = a.approaching.length;
    const more = k ? ` ${k === 1 ? 'One more is' : `${k} more are`} within 3 tiles.` : '';
    return `${who} ${loss}.${more}`;
  }
  return 'Hit last turn; nothing can strike it next turn.';
}

/** "−80 last turn", or the plain fact when only the city's own record is left (a loaded game). */
function lostText(a: CityAlarm): string | null {
  if (a.walls > 0) return a.hit?.wallsLost ? `−${a.hit.wallsLost} last turn` : a.attackedLastTurn ? 'Hit last turn' : null;
  if (a.hit) return `−${a.hit.lost} last turn`;
  return a.attackedLastTurn ? 'Took damage last turn' : null;
}

function useGoToCity(a: CityAlarm): () => void {
  const select = useGame((s) => s.select);
  return () => { select({ kind: 'city', id: a.cityId }, true); feel.select(); };
}

const alarmTitle = (a: CityAlarm) => a.kind === 'approach' ? `Army closing on ${a.name}` : a.forecast.level === 'quiet' ? `${a.name} was attacked` : `${a.name} is under attack`;
const approachTime = (a: CityAlarm) => a.forecast.text.includes('next turn') ? '1 turn away' : '2 turns away';

/** The forecast in a few words, for the short window's card and the one-line rows. */
function compactForecast(a: CityAlarm): string {
  // Before any hit lands, the countdown is what could happen, not what is happening (#1665).
  const hit = a.attackedLastTurn, { turns, joinTurns, short, level, text } = a.forecast;
  if (joinTurns !== undefined) {
    if (turns !== null) return hit ? `Falls in ${joinTurns}–${turns} turns` : `Could fall in ${joinTurns}–${turns} turns`;
    return joinTurns <= 1 ? 'May fall next turn' : `May fall in about ${joinTurns} turns`;
  }
  if (turns === 1) return hit ? 'Falls next turn' : 'Could fall next turn';
  if (turns !== null) return hit ? `Falls in about ${turns} turns` : `Could fall in about ${turns} turns`;
  if (level === 'quiet') return text;
  return short === 'holding for now' ? 'Holds for now' : short.charAt(0).toUpperCase() + short.slice(1);
}

/** What the city's defenders have left: its Walls while they stand (they take the hits first), else its health. */
function defenses(a: CityAlarm) {
  const walled = a.walls > 0 && a.wallsMax > 0;
  return walled ? { walled, now: a.walls, max: a.wallsMax, unit: a.wallsName ?? 'Walls' } : { walled, now: a.hp, max: a.maxHp, unit: 'health' };
}

/**
 * For an own besieged or approached city with no defender inside, name the strongest land combat unit that can be
 * bought now (with its Gold price), or else the strongest one that would finish this turn (#5246). Null when the city
 * already has a defender, is buying one this turn, or has no buyable/1-turn defender.
 */
export function siegeDefenseLine(
  view: PlayerView | undefined,
  cityId: number,
  orders: readonly Order[] = [],
  errors: readonly OrderError[] = [],
): string | null {
  if (!view) return null;
  const city = view.cities.find((c) => c.id === cityId && c.owner === view.me);
  if (!city?.detail || city.detail.colony || city.detail.resistance || isOccupied(city)) return null;
  const ours = new Set(view.players.filter((p) => p.team === view.team).map((p) => p.id));
  const defended = view.units.some((u) => u.military && u.kind !== 'Scout' && u.hp > 0 && ours.has(u.owner) && hexEq(u.pos, city.pos));
  if (defended) return null;
  const accepted = acceptedOrders(orders, errors);
  const isLandCombat = (item: ProductionItem | null | undefined): item is Extract<ProductionItem, { kind: 'Unit' }> =>
    item?.kind === 'Unit' && UNIT_STATS[item.unit].military && item.unit !== 'Scout' && unitClass(item.unit) !== 'Air';
  if (accepted.some((o) => o.type === 'BuyItem' && o.city === city.id && isLandCombat(o.item))) return null;
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const landUnits = city.detail.options.filter((o) => isLandCombat(o.item));
  const strengthOf = (o: ProductionOption) => (o.item.kind === 'Unit' ? UNIT_STATS[o.item.unit].strength : 0);

  if (!isNoGoldPlayer(view)) {
    const preview = purchasePreviews(null, city, view, [...accepted], []);
    const buyable = landUnits.flatMap((o) => {
      if (o.no_room) return [];
      const q = preview.options.get(itemKey(o.item));
      return q && !q.reason && q.cost !== null ? [{ option: o, cost: q.cost }] : [];
    }).sort((a, b) => strengthOf(b.option) - strengthOf(a.option) || a.cost - b.cost);
    if (buyable[0]) {
      const { option, cost } = buyable[0];
      const name = itemName(option.item, faction);
      return `Buy ${withArticle(name)} now (${thousands(cost)} Gold).`;
    }
  }

  const live = cityNow(view, city, pendingSpend(view, accepted));
  const producing = effectiveProduction(accepted, city.id, city.detail.producing ?? null);
  const oneTurn = (live.detail?.options ?? []).filter((o) => {
    if (!isLandCombat(o.item) || o.resource_blocker || o.no_room) return false;
    const turns = sameItem(o.item, city.detail!.producing ?? null)
      ? (city.detail!.turns_to_complete ?? o.turns)
      : o.turns;
    return turns === 1;
  }).sort((a, b) => Number(sameItem(b.item, producing)) - Number(sameItem(a.item, producing)) || strengthOf(b) - strengthOf(a) || a.cost - b.cost);
  if (oneTurn[0]) {
    const name = itemName(oneTurn[0].item, faction);
    return sameItem(oneTurn[0].item, producing)
      ? `${upperFirst(withArticle(name))} finishes this turn.`
      : `Can finish ${withArticle(name)} this turn.`;
  }
  return null;
}

const fullStory = (a: CityAlarm, defense: string | null = null) => <>{a.forecast.text}. {whoLine(a)}<br />{a.stake && <>{a.stake}<br /></>}{defense && <>{defense}<br /></>}{a.forecast.detail}</>;

/** A one-line alarm's hover opens with the numbers the full card shows, last turn's loss included. */
function AlarmStory({ a, defense = null }: { a: CityAlarm; defense?: string | null }) {
  const { now, max, unit } = defenses(a), lost = lostText(a);
  return <>{a.kind === 'attack' && <><b>{now}/{max} {unit}</b>{lost && <> · {lost}</>}<br /></>}{fullStory(a, defense)}</>;
}

/** One alarm on one line: the city and its countdown, the whole row going there, with the rest on hover. */
function SiegeRow({ a, defense }: { a: CityAlarm; defense: string | null }) {
  const go = useGoToCity(a);
  const fact = a.kind === 'attack' ? compactForecast(a) : `Army ${approachTime(a)}`;
  return (
    <Tip content={<AlarmStory a={a} defense={defense} />} className="siege-row-tip" placement="top">
      <button className={`siege-row ${a.kind}`} data-city={a.cityId} data-kind={a.kind} onClick={go} aria-label={`${alarmTitle(a)}. ${fact}. Go to ${a.name}`}>
        <span className="siege-mark" aria-hidden="true"><Icon name={a.kind === 'attack' ? 'ui-siege' : 'ui-alert'} size={14} /></span>
        <span className="siege-row-text"><b>{a.name}</b><span className="siege-row-fact"> · {fact}</span></span>
        <span className="siege-row-chev" aria-hidden="true">›</span>
      </button>
    </Tip>
  );
}

function SiegeCard({ a, defense }: { a: CityAlarm; defense: string | null }) {
  const go = useGoToCity(a);
  const lost = lostText(a);
  const { walled, now, max, unit } = defenses(a);
  const fill = Math.max(0, Math.min(100, (now / max) * 100));
  const before = walled
    ? (a.hit?.wallsBefore != null ? Math.max(0, Math.min(100, (a.hit.wallsBefore / a.wallsMax) * 100)) : fill)
    : (a.hit ? Math.max(0, Math.min(100, (a.hit.before / a.maxHp) * 100)) : fill);
  const title = alarmTitle(a);
  const approachingWhen = a.kind === 'approach' ? approachTime(a) : null;
  return (
    <section className={`siege-card ${a.kind} ${a.forecast.level}`} aria-label={title} data-city={a.cityId} data-level={a.forecast.level} data-kind={a.kind}>
      <header className="siege-head">
        <span className="siege-mark" aria-hidden="true"><Icon name={a.kind === 'attack' ? 'ui-siege' : 'ui-alert'} size={20} /></span>
        <h4 className="siege-title">{title}</h4>
        {a.kind === 'attack' && a.fromLabel && <span className="siege-empire"> · {a.fromLabel}</span>}
      </header>
      {a.kind === 'attack' && <div className="siege-hp" role="img" aria-label={`${now} of ${max} ${unit}${walled ? (a.hit?.wallsLost ? `, ${a.hit.wallsLost} lost last turn` : '') : (a.hit ? `, ${a.hit.lost} lost last turn` : '')}`} data-walls={walled || undefined}>
        <span className="siege-bar" aria-hidden="true">
          <span className="siege-lostbar" style={{ width: `${before}%` }} />
          <span className="siege-fillbar" style={walled ? { width: `${fill}%`, background: WALLS_STONE } : { width: `${fill}%` }} />
        </span>
        <b className="siege-num">{now}<span className="siege-of">/{max} {unit}</span></b>
        {lost && <b className="siege-lost">{lost}</b>}
      </div>}
      <Tip content={a.forecast.detail} className="siege-forecast-tip" placement="bottom">
        <span className="siege-forecast"><Icon name="ui-alert" size={14} className="ui-mark" />{a.forecast.text}</span>
      </Tip>
      {a.stake && <span className="siege-stake" data-testid="siege-stake">{a.stake}</span>}
      {defense && <span className="siege-defense" data-testid="siege-defense">{defense}</span>}
      <div className="siege-foot">
        <span className="siege-who">{whoLine(a)}</span>
        <button className="btn siege-go" onClick={go} aria-label={`Go to ${a.name}`}><span className="siege-go-full">Go to city</span><span className="siege-go-short">Go</span></button>
      </div>
      {/* The short window's card: the deciding facts on one line, with who is attacking and the full forecast on hover. */}
      <Tip content={<AlarmStory a={a} defense={defense} />} className="siege-compact-tip" placement="top">
        <span className="siege-compact-facts">{approachingWhen
          ? <><b>{approachingWhen}</b> · <span className="siege-compact-who">{whoLine(a)}</span><span className="siege-compact-army">{a.approaching.length} units from {a.from}</span></>
          : <><b>{now}/{max} {unit}</b>{lost && <span className="siege-compact-lost"> · {lost}</span>} · {compactForecast(a).replace(/(\d) turns/, '$1\u00a0turns')}</>}</span>
      </Tip>
    </section>
  );
}

/** Every city you own is occupied: Peace can end your game, so this comes before any other alarm (#4422). */
function LastCityCard() {
  const view = useGame((s) => s.views?.[s.seat]);
  const select = useGame((s) => s.select);
  const held = view && !view.finished ? lastCitiesOccupied(view) : [];
  if (!view || !held.length) return null;
  const { title, danger, hope, city } = lastCityWarning(view, held);
  return <div className="siege-alerts" role="region" aria-label={title} data-testid="last-city-alert">
    <section className="siege-card last-city" data-city={city.id}>
      <header className="siege-head">
        <span className="siege-mark" aria-hidden="true"><Icon name="ui-alert" size={20} /></span>
        <h4 className="siege-title">{title}</h4>
      </header>
      <span className="siege-forecast">{danger}</span>
      <div className="siege-foot">
        <span className="siege-who">{hope}</span>
        <button className="btn siege-go" onClick={() => { select({ kind: 'city', id: city.id }, true); feel.select(); }} aria-label={`Go to ${city.name}`}><span className="siege-go-full">Go to city</span><span className="siege-go-short">Go</span></button>
      </div>
    </section>
  </div>;
}

/**
 * The top of This Turn (user, 2026-10-08: "I shouldn't be surprised to see that one of my cities
 * is about to get taken over"): every city under attack or about to be. The most urgent has a card with its HP, the
 * attackers, a capture forecast from public numbers and a button that goes there; each other city is one line with its
 * countdown. Above everything routine.
 */
export function SiegeAlerts() {
  const alarms = useCityAlarms();
  const view = useGame((s) => s.views?.[s.seat]);
  const orders = useGame((s) => s.orders[s.seat]);
  const errors = useGame((s) => s.errors[s.seat]);
  const [all, setAll] = useState(false);
  // Only the most urgent city gets the full card: a second one is cut off below the fold, even at 1440x900 (#2320).
  const [first, ...rest] = alarms;
  if (!first) return <LastCityCard />;
  const attacked = alarms.filter((a) => a.kind === 'attack').length;
  const defenseFor = (a: CityAlarm) => siegeDefenseLine(view, a.cityId, orders ?? [], errors ?? []);
  return (<>
    <LastCityCard />
    <div className="siege-alerts" role="region" aria-label={attacked ? 'Cities under attack' : 'Armies closing on your cities'} data-testid="siege-alerts">
      <SiegeCard key={`${first.kind}-${first.cityId}`} a={first} defense={defenseFor(first)} />
      {rest.length > 0 && <div className={`siege-rest${all ? ' all' : ''}`}>
        {rest.map((a) => <SiegeRow key={`${a.kind}-${a.cityId}`} a={a} defense={defenseFor(a)} />)}
        {/* A short window puts two on one line; this opens the list of every city (sidebar.css). */}
        {rest.length > 2 && <button type="button" className="link siege-more" data-testid="siege-more" aria-expanded={all} onClick={() => setAll(!all)}>{all ? 'Show fewer' : counted(rest.length - 2, 'more city', 'more cities')}</button>}
      </div>}
    </div>
  </>);
}
