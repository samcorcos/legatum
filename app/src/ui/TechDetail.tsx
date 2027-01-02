import { isIndustryMode } from '../industry';
import { Fragment, useMemo } from 'react';
import type { PlayerView, TechUnlock } from '../types';
import { costInFactionYield, costYield, effectiveTurnLimit, factionItemName, hasBuilding, INDIA_CAPITAL_RADIUS, INDIA_NETWORK_RADIUS, INDIA_NETWORK_PERCENT_PER_CITY, INDIA_YIELD_PERCENT_PER_HEX, itemDescription, itemSummary, isGreatWork, isNoGoldPlayer, isProductionBuilding, itemName, RULES, WORK_RADIUS } from '../data';
import { hasUnlimitedAirRange, isAircraft } from '../airText';
import { firstBuildForecast } from '../research';
import { useGame } from '../store';
import { cityAfterTombOrder, unlockAfterTombOrder } from '../tombForecast';
import { tombOnAfterOrders } from '../goalCities';
import { ALL_HAVE_IT, ALREADY_BUILT, plainReason, showsWhereToBuild, turnsWord, whereSummary, whereToBuild, withArticle } from '../whereToBuild';
import { arrivalText } from './eraResearch';
import { BreakdownTable, Tip, YieldSourceTable } from './index';
import { YIELD_KEYS, YIELD_LABEL } from './bits';
import { Amount, Amounts } from './Amounts';
import { isOccupied } from '../limitedWars';
import type { AmountUnit } from './amountParts';
import { WhereToBuild } from './WhereToBuild';

/** India's city rules, said once above every unlock that adds yields. */
export function IndiaForecastNote({ unlocks }: { unlocks: TechUnlock[] }) {
  if (!unlocks.some((unlock) => YIELD_KEYS.some((k) => unlock.yields[k]))) return null;
  return <p className="research-faction-note">India: each other Indian city within {INDIA_NETWORK_RADIUS} tiles adds {INDIA_NETWORK_PERCENT_PER_CITY}% Food and Production. Corruption cuts city yields by {INDIA_YIELD_PERCENT_PER_HEX}% per tile beyond {INDIA_CAPITAL_RADIUS} from the capital, up to 100%. A Revenue Office halves that rate in its city. The city forecasts below include both.</p>;
}

/** "Population 8 in 9 turns", or what stops it. */
const growth = (population: number, turns: number | null) => (turns === null ? `Population ${population} needs more Food` : `Population ${population} in ${turnsWord(turns)}`);

/** Why there is no first-build forecast. Null when a city could build it: it is known already, or has no research date. */
function noBuildYet(view: PlayerView, unlock: TechUnlock, tomb: boolean, output: string): string | null {
  const able = unlock.cities?.filter((c) => c.blocker === null) ?? [];
  if (able.some((c) => c.build_turns !== null)) return null;
  if (able.length > 0) return tomb ? 'Your cities build nothing while you work on the Royal Tomb' : `No city has ${output} to build it now`;
  const without = unlock.cities?.filter((c) => plainReason(c.blocker!) !== ALREADY_BUILT) ?? [];
  if (without.length === (unlock.cities?.length ?? 0)) return 'No city can build it yet';
  if (without.length === 0) return ALL_HAVE_IT;
  // As the Where to build line says it: the one city without it by name, or all of them.
  const only = without.length === 1 ? view.cities.find((c) => c.id === without[0]!.city)?.name : null;
  return `${only ?? 'The cities without it'} can't build it yet`;
}

export function UnlockDetail({ view, unlock: standing, turns }: { view: PlayerView; unlock: TechUnlock; turns: number | null }) {
  // A Royal Tomb order given this turn changes what every city can put into a build.
  const orders = useGame((s) => s.orders[s.seat]);
  const unlock = useMemo(() => unlockAfterTombOrder(view, orders ?? [], standing), [view, orders, standing]);
  const tomb = tombOnAfterOrders(view, orders ?? []);
  const build = firstBuildForecast(view, unlock, turns);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  // Egypt builds from surplus Food, not Production: the cost, the forecasts and each city's yields say Food.
  const pay = faction ? costYield(faction) : 'Production';
  const output = pay === 'Food' ? 'surplus Food' : 'Production';
  const cost = faction ? costInFactionYield(faction, unlock.cost) : unlock.cost;
  const yieldKeys = YIELD_KEYS.filter((k) => !(pay === 'Food' && k === 'production'));
  // A city short of the resource this uses ("Needs Oil") can't start it, whatever its output: the list above says the same.
  const where = useMemo(() => whereToBuild(view, unlock.item, orders ?? []), [view, orders, unlock]);
  const short = new Map(where.sites.filter((s) => s.short).map((s) => [s.cityId, s.reason]));
  const free = unlock.cities?.filter((c) => !c.blocker && !short.has(c.city)) ?? [];
  const industry = isIndustryMode(view);
  const building = unlock.item.kind === 'Building';
  const population = (id: number) => view.cities.find((city) => city.id === id)?.population ?? 0;
  // What is left after feeding the city matters for a building that changes its Food. Germany's production buildings each cost some, which `yields` leaves out.
  const fertilizes = unlock.item.kind === 'Building' && unlock.item.building === 'FertilizerWorks';
  const changesFood = unlock.item.kind === 'Building' && (fertilizes || !!unlock.yields.food || (faction === 'Germany' && isProductionBuilding(unlock.item.building)));
  // The Where to build line above already says that no city can, unless the reason is that none has any output.
  const line = showsWhereToBuild(where) ? whereSummary(where) : null;
  const said = line?.kind === 'none' && (tomb || free.length === 0);
  // "Needs a Bank first" is not said twice (the Where to build line may give it as the reason), nor when every city has a Bank.
  const needs = unlock.predecessor ? `Needs ${withArticle(itemName({ kind: 'Building', building: unlock.predecessor }, faction))} first` : null;
  const own = view.cities.filter((c) => c.owner === view.me && c.detail && !isOccupied(c));
  const needsMet = !!unlock.predecessor && own.length > 0 && own.every((c) => hasBuilding(c.detail!.buildings, unlock.predecessor!));
  const showNeeds = !!needs && !needsMet && line?.reason !== needs;
  // "Compare all cities" above already gives each city's build turns or its reason, so under it the forecasts keep
  // only what that list lacks, in the same order: what a city makes once this is built. A building that changes no
  // city's yields (Air Defence) has no figures to give.
  // The core forecasts a city with nothing in production, so compare with that: a Gold project, or Egypt's build, moves its yields.
  const now = new Map(own.map((c) => { const d = cityAfterTombOrder(view, c, orders ?? []).detail!; return [c.id, (d.idle_yields ?? d.yields)?.total]; }));
  const figures = building && (changesFood || free.some((c) => YIELD_KEYS.some((k) => c.yields_after.total[k] !== now.get(c.city)?.[k])));
  /** " (+3)" after a yield this building changes, against the city with nothing in production. */
  const gain = (c: (typeof free)[number], k: (typeof YIELD_KEYS)[number]) => {
    const before = now.get(c.city)?.[k], more = before === undefined ? 0 : c.yields_after.total[k] - before;
    return more ? ` (${more > 0 ? '+' : '−'}${Math.abs(more)})` : '';
  };
  const order = new Map(where.sites.map((s, i) => [s.cityId, i]));
  const rows = !line ? unlock.cities ?? [] : figures ? [...free].sort((a, b) => (order.get(a.city) ?? 0) - (order.get(b.city) ?? 0)) : [];
  // Your empire builds a Great Work in one city, so its figures are what each city would make, not what all of them will.
  const greatWork = unlock.item.kind === 'Building' && isGreatWork(unlock.item.building);
  const noBuild = build || said ? null : noBuildYet(view, unlock, tomb, output);
  const ready = build ? view.turn + build.totalTurns - 1 : 0;
  const late = ready > effectiveTurnLimit(view.turn_limit);
  const first = late ? `First ${unlock.name}: ${arrivalText(ready, effectiveTurnLimit(view.turn_limit))}` : `First ${unlock.name} ≈ turn ${ready}`;
  const benefits = YIELD_KEYS.filter((k) => unlock.yields[k]).map((k) => `${unlock.yields[k] > 0 ? "+" : ""}${unlock.yields[k]} ${YIELD_LABEL[k]}`);
  if (unlock.city_strength) benefits.push(`+${unlock.city_strength} city strength`);
  if (unlock.unit_strength) benefits.push(`${unlock.unit_strength} strength`);
  if (unlock.unit_ranged) benefits.push(`${unlock.unit_ranged} ranged, ${unlock.item.kind === 'Unit' && hasUnlimitedAirRange(unlock.item.unit) ? 'strikes anywhere on the map' : `range ${unlock.unit_range}`}${unlock.item.kind === 'Unit' && isAircraft(unlock.item.unit) ? '' : `, ${unlock.unit_moves} moves`}`);
  if (unlock.siege_bonus) benefits.push(`+${unlock.siege_bonus} ranged against city health`);

  const noGold = isNoGoldPlayer(view);
  // No yield or strength to list, so what it does is its short rule.
  if (unlock.item.kind === 'Building' && (unlock.item.building === 'Agoge' || unlock.item.building === 'AirDefence')) benefits.push(itemDescription(unlock.item, faction, industry));
  if (fertilizes || (unlock.item.kind === 'Building' && (unlock.item.building === 'HaberBoschPlant' || unlock.item.building === 'MunitionsWorks' || unlock.item.building === 'ChipFab'))) benefits.push(itemSummary(unlock.item, faction, true, view.research.known));
  if (unlock.item.kind === 'Building' && unlock.item.building === 'Roadworks') benefits.push('roads to every city within 8 tiles');
  // Faction rules that change an ordinary item (Mongol commerce, Byzantine Science, Germany's Markets);
  // replacements already show their own name and numbers.
  const factionNote = faction && unlock.item.kind === 'Building' && unlock.item.building !== 'Agoge' && !factionItemName(faction, unlock.item.building)
    && itemDescription(unlock.item, faction, industry) !== itemDescription(unlock.item, undefined, industry) ? itemDescription(unlock.item, faction, industry) : null;
  return <div className="research-unlock">
    <p><strong>{unlock.name}</strong>{benefits.length > 0 && <> · <Amounts text={benefits.join(', ')} /></>}</p>
    <p>{unlock.cost_breakdown ? <Tip content={<BreakdownTable b={unlock.cost_breakdown} title={`${pay} cost`} />}><span><Amount n={cost} unit={pay} /></span></Tip> : <Amount n={cost} unit={pay} />} · {unlock.buy_cost === null ? 'Cannot be bought' : <><Amount n={unlock.buy_cost} unit="Gold" /> to buy</>}
      {unlock.upgrade_cost !== null && <> · {unlock.upgrade_from ? itemName({ kind: 'Unit', unit: unlock.upgrade_from }, faction) : 'Unit'} upgrade: {noGold ? 'free in your own cities' : <><Amount n={unlock.upgrade_cost} unit="Gold" /> in your territory</>}</>}</p>
    <WhereToBuild item={unlock.item} preview />
    {factionNote && <p className="research-faction-note"><Amounts text={factionNote} /></p>}
    {/* Once "Compare all cities" is open, its rows say it. */}
    {showNeeds && <p className={where.sites.some((s) => s.reason === needs) ? 'needs-in-rows' : undefined}>{needs}.</p>}
    {greatWork && <p>{'You build one when a mission asks for it.'} It goes on your land, within {WORK_RADIUS} tiles of the city{faction === 'Byzantium' && !view.rule_experiments?.faction_rules_off?.includes('byzantium_capital_supply') && ` (${RULES.territory.capitalReach} for your capital)`}.</p>}
    {(unlock.units ?? 1) > 1 && <p>One build or purchase gives {unlock.units}.</p>}
    {!!unlock.min_population && <p>Needs population {unlock.min_population} to start or buy{building && ', not to keep'}.</p>}
    {/* The headline forecast; its research + build split and assumptions are the breakdown (pillar 5). */}
    {(build || noBuild) && <p className="research-first-build">{build && turns !== null
      ? <Tip summary={`Research ${turns} turn${turns === 1 ? '' : 's'}, then ${build.buildTurns} to build`} content={<div className="bd">
          <div className="bd-title">{first}</div>
          <div className="bd-row"><span>Research</span><span>{turns} turn{turns === 1 ? '' : 's'}</span></div>
          <div className="bd-row"><span>Build in {build.city}</span><span>{build.buildTurns} turn{build.buildTurns === 1 ? '' : 's'}</span></div>
          <div className="bd-note">Starts right after research, at today's output.</div>
        </div>}><span><strong>{first}</strong>{!late && ` in ${build.city}`}</span></Tip>
      : <span className="muted">{noBuild}</span>}</p>}
    {rows.length > 0 && <details><summary>City forecasts</summary>
      {figures && free.length > 0 && <p className="muted">{greatWork ? 'What a city would make with this built' : line ? 'What each city makes once this is built' : 'Under each city: what it makes once this is built'}, at today's population.</p>}
      <ul className="city-forecasts">{rows.map((c) => <li key={c.city}>
      <b>{view.cities.find((city) => city.id === c.city)?.name}</b>{!line && <>: {c.blocker ? plainReason(c.blocker) : short.get(c.city) ?? (c.build_turns !== null ? `${turnsWord(c.build_turns)} to build from scratch` : tomb ? 'Waits for the Royal Tomb' : `No ${output} to build it now`)}</>}
      {figures && free.includes(c) && <><br />{yieldKeys.map((k, i) => <Fragment key={k}>{i > 0 && ' · '}<Tip content={<YieldSourceTable yields={c.yields_after} k={k} />}><span><Amount n={c.yields_after.total[k]} unit={YIELD_LABEL[k] as AmountUnit} />{gain(c, k)}</span></Tip></Fragment>)}{changesFood && <><br /><Tip content={<div className="bd-note">The Food left after feeding the city's population.</div>}><span>Surplus Food: {c.food_surplus_after}</span></Tip></>}
        {(unlock.yields.food > 0 || fertilizes) && c.turns_to_eight_after !== undefined && population(c.city) < 8 && <><br /><Tip content={<div className="bd-note">As if the {unlock.name} were built today. New tiles are not counted.</div>}><span>{population(c.city) < 6 && c.turns_to_six_after !== undefined && <>{growth(6, c.turns_to_six_after)}<br /></>}{growth(8, c.turns_to_eight_after)}</span></Tip></>}</>}
    </li>)}</ul></details>}
  </div>;
}
