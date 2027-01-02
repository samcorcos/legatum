// The questions the command bar answers, each from the player's own view. No JSX, no order: an answer may only point at a control.
import { showEmpire } from '../../map/empireOpen';
import { dealsOn } from '../../deals';
import { canTrade, freeNow, goldLedger, howToGet } from '../../market';
import { isExploring } from '../../automation';
import { siegeTier } from '../../combat';
import { plannedGrowth } from '../../citiesOverview';
import { builtInSiege, canHaveSiege, itemKey, itemName, isNoGoldPlayer, sameItem, SIEGE_USES_IRON, techName } from '../../data';
import { RECIPES, buildingIndustryCosts, isIndustryMode } from '../../industry';
import { atWar } from '../../diplomacy';
import { empireTitle } from '../../empires';
import { cityFireView, cityFireIsLethal, upgradeSaves } from '../../cityFire';
import { cityOccupiedLine, occupationRefusal } from '../forecastWarnings';
import { distance } from '../../hex';
import { tombOnAfterOrders } from '../../goalCities';
import { missionsOpen, savingWarning } from '../../missions/model';
import { counted } from '../../plural';
import { isOccupied } from '../../limitedWars';
import { itemCosts } from '../../resources';
import { SMALL_COST, amountOf } from '../../stockpile';
import { thousands } from '../../score';
import { effectiveProduction, effectiveResearchQueue, onTheWay as comesTo, pendingUnitOrder, productionQueue } from '../../orders';
import type { State } from '../../store';
import { campId, hireChoices, noCampLine, soldierName } from '../../hire';
import { hireSteps } from '../advisorTips';
import { pendingDecisions } from '../../turnFlow';
import type { CityView, Order, OrderError, PlayerView, ProductionItem, ProductionOption, UnitKind, UnitView } from '../../types';
import { FIGHT_RULE, FIGHT_TO_WIN, hasFought } from '../../vp';
import { holdOf, holdRule, HOLD_TURNS } from '../../victoryHold';
import type { AdvisorTarget, Suggestion } from '../advisorModel';
import { adviceLines, adviceQuestion, framing, settlerErrand } from './advice';
import { waitingBuild, waitingTag } from '../forecastWarnings';
import { foodHelp, foodHelpFull } from '../foodHelp';
import { unitLines } from '../productionChoices';
import { productionAdvice, type ProductionFacts } from '../productionAdvice';
import { cityAdvised, liveResourceBlocker, pendingSpend } from '../productionPurchases';
import { siegeBlocker, upgradeCheck } from '../UnitImprovements';

export interface AskContext {
  view: PlayerView; orders: Order[]; errors: OrderError[];
  /** The selected city if it is yours, else your capital. */
  city?: CityView;
  /** The open city's own forecast, from its panel. */
  production?: ProductionFacts | null;
  /** What the turn button knows besides the view (alarms already opened), so both count the same decisions. */
  local?: Parameters<typeof pendingDecisions>[3];
  /** What the advisor suggests, or suggested when this chat began. */
  advice?: Suggestion | null;
  /** The turn is already handed in. */
  ready?: boolean;
}
/** Where "Show me" leads: `go` opens the place, then `ring` is the control to point at. */
export interface Show { label: string; go(s: State): void; ring?: AdvisorTarget }
export interface Answer { text: string[]; show?: Show; next: string[] }
interface Question {
  id: string;
  ask(c: Partial<Pick<AskContext, 'city' | 'view' | 'advice'>>): string;
  /** Words that mark this question, and weaker ones that only settle a tie. */
  words: string; weak?: string;
  answer(c: AskContext): Answer;
}

const VOWEL = /^[aeiou]/i;
const a = (name: string) => `${VOWEL.test(name) ? 'an' : 'a'} ${name}`;
const factionOf = (v: PlayerView) => v.players.find((p) => p.id === v.me)?.faction;
const unitName = (v: PlayerView, u: Pick<UnitView, 'kind'>) => itemName({ kind: 'Unit', unit: u.kind }, factionOf(v));
const wallsItem: ProductionItem = { kind: 'Building', building: 'Walls' };
const ownCities = (v: PlayerView) => v.cities.filter((c) => c.owner === v.me && c.detail);
const ownUnits = (v: PlayerView) => v.units.filter((u) => u.owner === v.me && u.hp > 0);
const accepted = ({ orders, errors }: AskContext) => orders.filter((_, i) => !errors.some((e) => e.index === i));
const list = (names: string[], word = 'and') => names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} ${word} ${names.at(-1)}`;
/** "Spearman near Bern". */
function where(v: PlayerView, u: UnitView): string {
  const home = [...ownCities(v)].sort((x, y) => distance(x.pos, u.pos) - distance(y.pos, u.pos) || x.id - y.id)[0];
  return unitName(v, u) + (home ? (distance(home.pos, u.pos) ? ' near ' : ' in ') + home.name : '');
}
/** Why a unit's card offers no Siege, Heal or Upgrade, so no answer points at one. `saved`: an upgrade survives city fire. */
function noOrders(c: AskContext, u: UnitView, saved = false): string | null {
  const v = c.view;
  const held = occupationRefusal(v, u);
  if (held) return `${held}.`;
  return !saved && cityFireIsLethal(cityFireView(v, accepted(c)), u) ? `City fire will destroy your ${where(v, u)} this turn.` : null;
}
/** Why this is no city to choose builds in, so no answer points at one. */
function noBuilds({ view: v, orders }: AskContext, city: CityView): string | null {
  const held = cityOccupiedLine(v, city);
  if (held) return `Occupied: ${city.name} ${held}.`;
  if (orders.reduce((on, o) => o.type === 'Raze' && o.city === city.id ? o.razing !== false : on, !!city.razing)) return `You are razing ${city.name}. It loses 1 population each turn. Work on its current build can continue.`;
  return city.detail?.colony ? `${city.name} is a colony. It chooses its own builds.` : null;
}
/** What a city builds once this turn's orders apply, then what waits behind it. */
const queueOf = ({ orders }: AskContext, city: CityView) => productionQueue(orders, city.id, city.detail!.producing, city.detail!.production_queue);
/** What a city is building: its own build, or one chosen this turn that can start. A waiting queue is only that: core settles who gets the last Iron. */
function building(c: AskContext, city: CityView, pending: ReturnType<typeof pendingSpend>): ProductionOption | undefined {
  const { producing, options } = city.detail!, item = noBuilds(c, city) ? null : effectiveProduction(accepted(c), city.id, producing);
  const o = options.find((x) => sameItem(x.item, item));
  return sameItem(item, producing) || (o && !o.no_room && !liveResourceBlocker(c.view, city, o, pending)) ? o : undefined;
}
/** The same for any city, one that takes no new builds included: its current build can go on. */
export function buildingNow(c: AskContext, city: CityView): ProductionItem | null {
  const { producing } = city.detail!;
  return sameItem(effectiveProduction(accepted(c), city.id, producing), producing) ? producing : building(c, city, pendingSpend(c.view, c.orders, c.errors))?.item ?? null;
}
/**
 * The builds to recommend in this city: they could start now, and take nothing that a sale, a deal or another city's queue needs this
 * turn. The first in its queue has no card to point at.
 */
function startable(c: AskContext, city: CityView, pending = pendingSpend(c.view, c.orders, c.errors)): ProductionOption[] {
  if (noBuilds(c, city)) return [];
  const now = queueOf(c, city)[0];
  return cityAdvised(c.view, city, pending).detail!.options.filter((o) => !o.no_room && !sameItem(o.item, now) && !o.resource_blocker);
}
const onTheWay = (c: AskContext, city: CityView, item: ProductionItem) => comesTo(accepted(c), city.id, queueOf(c, city), item);
const pick = (u: UnitView, name: 'siege' | 'heal' | 'upgrade'): Show => ({ label: 'Show me', ring: { kind: 'control', name }, go: (s) => {
  const v = s.views?.[s.seat];
  // A waiting promotion opens over the unit's orders: put it off, as its Later does. Next still asks for it.
  if (u.promotion_choices && v) s.set({ promotionModalOpen: false, promotionModalDismissed: { ...s.promotionModalDismissed, [v.me]: v.turn } });
  s.select({ kind: 'unit', id: u.id }, true);
} });
const tech = (value: string): Show => ({ label: 'Show me in Research', go: (s) => s.set({ techOpen: true }), ring: { kind: 'control', name: 'tech', value } });
const openCity = (c: CityView, ring?: AdvisorTarget): Show => ({ label: `Show me ${c.name}`, go: (s) => s.select({ kind: 'city', id: c.id }, true), ring });

function siege(c: AskContext): Answer {
  const { view: v, orders, errors } = c;
  const text = ['Melee, ranged, and armoured units with Siege. Without it, attacks do half damage to a city’s Walls. A city with no Walls needs no Siege.'];
  const next = ['capture', 'war', 'iron'];
  const siegeUnit = (kind: UnitKind) => canHaveSiege(kind) || builtInSiege(kind);
  const army = ownUnits(v).filter((u) => siegeUnit(u.kind));
  const ready = army.filter((u) => u.siege || builtInSiege(u.kind));
  if (ready.length) text.push(`You already have ${list([...new Set(ready.map((u) => a(unitName(v, u))))].slice(0, 3))} with Siege.`);
  // What a city of yours can train now, by today's technology and materials.
  const pending = pendingSpend(v, orders, errors);
  const soldier = (o: ProductionOption | undefined) => o?.item.kind === 'Unit' && siegeUnit(o.item.unit);
  const training = ownCities(v).flatMap((city) => {
    const o = building(c, city, pending);
    return o && soldier(o) ? [{ city, o }] : [];
  });
  const choices = ownCities(v).map((city) => ({ city, options: startable(c, city, pending).filter(soldier) })).filter((x) => x.options.length);
  const trains = [...new Set([...training.map((t) => t.o), ...choices.flatMap((x) => x.options)].map((o) => itemName(o.item, factionOf(v))))];
  // The Celts hire their soldiers.
  const hires = [...new Set((v.hire?.sites ?? []).flatMap((s) => hireChoices(v, s, orders, errors)).flatMap((h) => (h.queued ? [] : h.rows.filter((r) => !r.reason && siegeUnit(r.option.unit)))).map((r) => soldierName(r.option.unit)))];
  if (hires.length) text.push(`You can hire these now: ${list(hires)}.`);
  if (trains.length) text.push(`You can train these now: ${list(trains)}.`);
  const industry = isIndustryMode(v);
  const siegeMaterial = industry ? 'Steel' : 'Iron';
  if (!siegeTier(v.research.known)) {
    const mathLabel = techName('Mathematics', industry);
    text.push(effectiveResearchQueue(accepted(c), v.research)[0] === 'Mathematics' ? `You are researching ${mathLabel}.`
      : `Research ${mathLabel} first.`, `Then a melee or ranged unit in your own territory can equip Siege${SIEGE_USES_IRON ? ` for ${SMALL_COST} ${siegeMaterial}` : ''}. Scouts and horse-mounted units can’t.`);
    return { text, show: tech('Mathematics'), next };
  }
  const spend = pendingSpend(v, orders, errors), given = accepted(c);
  const offers = army.filter((u) => u.siege_offer && !given.some((o) => o.type === 'UpgradeSiege' && o.unit === u.id)).map((u) => {
    const { gold, stock } = spend.available({ type: 'UpgradeSiege', unit: u.id });
    return { u, held: noOrders(c, u), blocker: siegeBlocker(u, v, gold, stock) };
  });
  const open = offers.find((o) => !o.blocker && !o.held);
  if (open) {
    text.push(`Your ${where(v, open.u)} can equip Siege now. It costs ${SIEGE_USES_IRON ? `${SMALL_COST} ${siegeMaterial} and ` : ''}the unit’s turn.`);
    return { text, show: pick(open.u, 'siege'), next };
  }
  const equipping = army.find((u) => given.some((o) => o.type === 'UpgradeSiege' && o.unit === u.id));
  if (equipping) return { text: [...text, `Your ${where(v, equipping)} equips Siege when the turn ends.`], next };
  if (!offers.length && !ready.length && v.hire) {
    const home = ownCities(v).find((x) => x.is_capital) ?? ownCities(v)[0], hire = home && hireSteps(v, false, null, home.pos, orders, undefined, siegeUnit);
    if (!hire) return { text: [...text, v.hire.sites.length ? 'You can’t hire another siege-capable soldier now.' : noCampLine(v)], next };
    text.push(`Hire ${a(soldierName(hire.unit))} at ${hire.city ? hire.city.name : 'a barbarian camp'}.`, builtInSiege(hire.unit) ? 'It has Siege built in.' : `Then select it in your territory and choose Siege.${SIEGE_USES_IRON ? ` That costs ${SMALL_COST} ${siegeMaterial}.` : ''}`);
    const ring = { kind: 'control' as const, name: 'hire' as const, value: hire.unit };
    return { text, show: hire.city ? openCity(hire.city, ring) : { label: 'Show me the camp', go: (s) => s.select({ kind: 'camp', id: campId(v, hire.at) }, true), ring }, next };
  }
  if (!offers.length && !ready.length) {
    // No soldier to equip yet: train one first. The build list folds older units under a newer one, the one waiting in the
    // queue included, so group the whole list as it does and name a soldier whose card shows.
    const start = training[0] ?? choices.flatMap(({ city, options }) =>
      unitLines(city.detail!.options.map((o) => ({ ...o, resource_blocker: liveResourceBlocker(v, city, o, pending) })), factionOf(v)!)
        .flatMap((line) => options.filter((o) => sameItem(o.item, line.main.item))).map((o) => ({ city, o })))[0];
    if (!start) {
      const queued = ownCities(v).filter((x) => !noBuilds(c, x)).flatMap((x) => {
        const head = waitingBuild(v, x, pending);
        return head?.item.kind === 'Unit' && siegeUnit(head.item.unit) ? [{ x, head }] : [];
      })[0];
      const held = ownCities(v).some((x) => !noBuilds(c, x) && x.detail!.options.some((o) => soldier(o) && !o.no_room && !liveResourceBlocker(v, x, o, pending)));
      if (!queued) return { text: [...text, held ? 'This turn’s orders leave too little for another soldier.' : 'None of your cities can train a soldier now.'], next: ['production', ...next.slice(0, 2)] };
      const { x, head } = queued;
      return { text: [...text, `The ${itemName(head.item, factionOf(v))} in ${x.name} is ${head.block ? waitingTag(head) : 'first in its queue'}.`], next: ['iron', 'production', 'capture'] };
    }
    const unit = itemName(start.o.item, factionOf(v)), under = start === training[0];
    text.push(under ? `${start.city.name} is training ${a(unit)}.` : `Train ${a(unit)} in ${start.city.name}.`);
    if (start.o.item.kind === 'Unit' && builtInSiege(start.o.item.unit)) text.push('It has Siege built in.');
    else text.push(`Then select it in your territory and choose Siege.${SIEGE_USES_IRON ? ` That costs ${SMALL_COST} ${siegeMaterial}.${amountOf(itemCosts(v, start.o.item), siegeMaterial) ? ` ${a(unit).replace(/^a/, 'A')} costs ${amountOf(itemCosts(v, start.o.item), siegeMaterial)} as well.` : ''}` : ''}`);
    return { text, show: openCity(start.city, under ? undefined : { kind: 'control', name: 'build', value: itemKey(start.o.item) }), next: ['iron', 'capture', 'war'] };
  }
  const first = offers.find((o) => !o.held);
  if (!first && offers[0]) text.push(offers[0].held!);
  const reason = first && first.blocker?.replace(/^Siege: /, '');
  if (first && reason) text.push(`Your ${where(v, first.u)} can’t equip Siege yet. ${reason.charAt(0).toUpperCase()}${reason.slice(1)}${/[.!]$/.test(reason) ? '' : '.'}`);
  return { text, next };
}

function capture({ view: v }: AskContext): Answer {
  const text = ['Attack until its health is 0, then move a melee or horse unit in. Archers and other ranged units can’t take a city. If it has Walls, they take the hits first.'];
  text.push(factionOf(v) === 'Celts' ? 'You burn captured cities, except original capitals and cities you founded.'
    : 'A city loses half its people the first time it falls in a War. You occupy it until Peace settles who owns it, and it makes nothing until then. One you founded keeps its people.');
  const foes = v.cities.filter((c) => c.owner !== v.me && c.visible && atWar(v, c.owner)).sort((x, y) => x.hp - y.hp || x.id - y.id);
  if (foes[0]) text.push(`You are at War with the owner of ${foes[0].name}. It has ${foes[0].hp} health${foes[0].walls ? ' and Walls' : foes[0].walls_hp ? ' and unfinished Walls' : ' and no Walls'}.`);
  return { text, show: foes[0] && openCity(foes[0]), next: ['siege', 'war', 'heal'] };
}

function production(c: AskContext): Answer {
  const { view: v, city, production: facts } = c;
  const next = ['food', 'gold', 'next'];
  if (!city) return { text: ['Found a city first.'], next: ['settle', 'next'] };
  const none = noBuilds(c, city);
  if (none) return { text: [none], next };
  if (!facts || facts.cityId !== city.id) return { text: [`Open ${city.name}, then ask again. I’ll look at what it can build.`], show: openCity(city), next };
  const r = productionAdvice({ ...facts, view: v, errors: c.errors });
  if (r.tomb) return { text: [r.why, r.keep, 'Changing the build won’t free up Food. Pause work on the Royal Tomb to use this city’s surplus Food here.'], next };
  return {
    text: [r.warning, r.why, r.pick?.text ?? 'I don’t see another build that would help right now.', r.keep].filter((t): t is string => !!t),
    show: r.pick && { label: 'Show me', go: () => {}, ring: { kind: 'control', name: 'build', value: r.pick.value } }, next,
  };
}

function food(c: AskContext): Answer {
  const { view: v, orders, city } = c;
  const help = city?.detail && !noBuilds(c, city) ? foodHelp(v, city, orders, c.errors, plannedGrowth(v, city, accepted(c)).planned.total.food) : null;
  const planned = city && plannedGrowth(v, city, orders);
  const text = planned?.razing ? [] : [`Surplus Food grows a city. ${help ? foodHelpFull(help, city!.name) : 'Farms, Pastures and a Granary add Food.'}`];
  if (city && planned) {
    const { surplus, growth, taken, razing } = planned;
    const turns = growth?.state === 'growing' ? growth.turns : null, grows = turns ? ` It grows in ${counted(turns, 'turn')}.` : '';
    const tomb = tombOnAfterOrders(v, orders);
    text.push(isOccupied(city) ? `${city.name} is occupied. It doesn’t grow until Peace settles who owns it.` : growth?.state === 'resisting' ? `${city.name} doesn’t grow until its resistance ends.`
      : razing ? `${city.name} doesn’t grow while you raze it.`
      : surplus < 0 ? `${city.name} needs ${-surplus} more Food per turn to feed its people.${growth?.state === 'starving' ? ' It will lose population.' : ''}`
      : tomb ? `The Royal Tomb takes your surplus Food. Pause work on it to let ${city.name} store Food again.${grows}`
      : taken && city.detail?.colony ? `${city.name} uses surplus Food for its current build. The colony chooses when to Grow.`
      : taken ? `Surplus Food also pays for builds in Egypt. Choose Grow in ${city.name} to put it into population.`
      : `${city.name} has ${surplus} Food per turn left after feeding its people.${grows}`);
  }
  return { text, show: city && openCity(city), next: ['production', 'settle', 'gold'] };
}

function gold(c: AskContext): Answer {
  const { view: v } = c;
  if (isNoGoldPlayer(v)) return { text: ['The Inca use no Gold. Your upgrades, armies and cities cost none.'], next: ['food', 'production'] };
  const e = v.economy;
  const income = goldLedger(v, c.orders, c.errors);
  const parts = [...income.parts].filter(([, n]) => n);
  const best = parts.filter(([, n]) => n > 0).sort((x, y) => y[1] - x[1])[0], worst = parts.filter(([, n]) => n < 0).sort((x, y) => x[1] - y[1])[0];
  const text = [`You have ${thousands(e.gold)} Gold and ${income.total < 0 ? 'lose' : 'make'} ${thousands(Math.abs(income.total))} per turn.`
    + (best ? ` Your biggest income is ${best[0]} (+${best[1]}).` : '') + (worst ? ` Your biggest cost is ${worst[0]} (−${-worst[1]}).` : '')];
  const market: ProductionItem = { kind: 'Building', building: 'Market' };
  const name = itemName(market, factionOf(v));
  const planned = ownCities(v).find((x) => onTheWay(c, x, market));
  const at = ownCities(v).find((x) => !onTheWay(c, x, market) && startable(c, x).some((o) => sameItem(o.item, market)));
  if (!v.research.known.includes('Currency')) return { text: [...text, `Research ${techName('Currency', isIndustryMode(v))} to build ${a(name)}, which makes Gold.`], show: tech('Currency'), next: ['production', 'iron', 'win'] };
  if (at) text.push(`${a(name).replace(/^a/, 'A')} in ${at.name} would make more Gold.`);
  else if (planned) text.push(`${planned.name} already has ${a(name)} on the way.`);
  text.push('You can also sell resources in a deal.');
  return { text, show: at && openCity(at, { kind: 'control', name: 'build', value: itemKey(market) }), next: ['production', 'iron', 'win'] };
}

function heal(c: AskContext): Answer {
  const { view: v, orders } = c;
  const text = ['Leave the unit alone. A unit that doesn’t move or fight heals each turn, and it heals faster in your own territory.'];
  const hurtUnits = ownUnits(v).filter((u) => u.military && u.hp < 100).sort((x, y) => x.hp - y.hp || x.id - y.id);
  const hurt = hurtUnits.find((u) => !noOrders(c, u) && !isExploring(u, orders));
  if (!hurt) {
    const u = hurtUnits[0];
    return { text: [...text, !u ? 'None of your units on the map are hurt now.'
      : noOrders(c, u) ?? `Your ${where(v, u)} is exploring by itself. It heals first.`], next: ['upgrade', 'next'] };
  }
  const rate = hurt.resting_heal?.total ?? 0;
  text.push(`Your ${where(v, hurt)} has ${hurt.hp} health. ${rate > 0 ? `Resting there heals ${rate} per turn.` : 'It can’t heal where it stands, so move it into your territory.'}`);
  return { text, show: rate > 0 && hurt.standing_order !== 'Heal' ? pick(hurt, 'heal') : { ...pick(hurt, 'heal'), ring: undefined }, next: ['upgrade', 'defend'] };
}

function upgrade(c: AskContext): Answer {
  const { view: v, orders, errors } = c;
  const inca = isNoGoldPlayer(v), chosen = c.local?.selection?.kind === 'unit' ? c.local.selection.id : null;
  const text = [inca ? 'Research newer units, then upgrade in one of your cities. The Inca pay no Gold for it.'
    : 'Research newer units, then select an old one in your own territory. Upgrading costs Gold, and some units also need a resource.'];
  const spend = pendingSpend(v, orders, errors), given = accepted(c);
  let held: string | null = null, blocked: string | null = null;
  // The selected unit comes first, and what stops it is said even when another can upgrade.
  for (const u of [...ownUnits(v)].sort((x, y) => Number(y.id === chosen) - Number(x.id === chosen))) {
    if (pendingUnitOrder(given, u.id)) continue;
    const { gold: left, stock } = spend.available({ type: 'UpgradeUnit', unit: u.id });
    const check = upgradeCheck(u, v, left, stock);
    if (check?.blocker) {
      const why = `Your ${where(v, u)} can’t become ${a(itemName({ kind: 'Unit', unit: check.to }, factionOf(v)))} yet. ${check.blocker.replace(/\.?$/, '.')}`;
      if (u.id === chosen) text.push(why); else blocked ??= why;
    }
    if (!check || check.blocker || check.cost == null) continue;
    const why = noOrders(c, u, upgradeSaves(cityFireView(v, given), u, check.to));
    if (why) { if (u.id === chosen) text.push(why); else held ??= why; continue; }
    text.push(`Your ${where(v, u)} can become ${a(itemName({ kind: 'Unit', unit: check.to }, factionOf(v)))} now${inca ? '' : ` for ${thousands(check.cost)} Gold`}.`);
    const saving = !inca && check.cost > 0 ? savingWarning(v, orders) : null;
    if (saving) text.push(saving);
    return { text, show: pick(u, 'upgrade'), next: ['gold', 'iron', 'siege'] };
  }
  return { text: text.length > 1 ? text : [...text, held ?? blocked ?? 'None of your units can upgrade right now.'], next: ['gold', 'iron', 'siege'] };
}

function win({ view: v }: AskContext): Answer {
  const race: Show = { label: 'Show me the Victory race', go: (s) => s.set({ vpExpanded: true }) };
  const mine = v.standings.find((s) => s.team === v.team), lead = [...v.standings].filter((s) => s.team !== v.team).sort((x, y) => y.vp - x.vp || x.team - y.team)[0];
  const rule = holdRule(mine?.target ?? 0, mine?.victory_hold?.turns_needed ?? HOLD_TURNS), hold = holdOf(v, v.team);
  const text = [...(mine ? [rule] : []), missionsOpen(v) ? 'Missions and rival capitals score VP.' : 'Rival capitals score VP now. Missions open in the Classical Age.'];
  if (mine) text.push(`You have ${mine.vp} of ${mine.target} VP.${lead ? ` The best rival has ${lead.vp} of ${lead.target}.` : ''}`);
  if (mine && !hasFought(mine)) text.push(`${FIGHT_TO_WIN} ${FIGHT_RULE}`);
  if (hold) text.push(`You have held your target for ${counted(hold.held, 'turn')} of ${hold.needed}.`);
  return { text, show: race, next: ['next', 'capture', 'settle'] };
}

/** For the Settler named, since the map's marks are for the one in hand. */
const goodSites = (unit?: number): Show => ({ label: 'Show me good sites', go: (s) => {
  // An open city would cover the map.
  s.select(unit === undefined ? null : { kind: 'unit', id: unit });
  window.dispatchEvent(new CustomEvent('legatum:choose-lens', { detail: 'settle' }));
} });
function settle({ view: v }: AskContext): Answer {
  const rome = factionOf(v) === 'Rome';
  return {
    text: [`${factionOf(v) === 'Egypt' ? 'Look for Food, Gold and resources you need. Egypt builds with surplus Food.' : 'Look for Food and Production nearby, and for resources you need.'} The Settle lens shades good sites on the map and rings the best three.`,
      rome ? 'Rome trains no Settlers. A full-health melee veteran founds a city.' : 'A city needs 2 population to train a Settler, and gives up 1 when it is done.'],
    show: goodSites(),
    next: ['food', 'production', 'defend'],
  };
}

function war({ view: v }: AskContext): Answer {
  const foes = v.standings.filter((s) => s.team !== v.team && v.players.some((p) => p.team === s.team && atWar(v, p.id))).map((s) => empireTitle(v, s.team));
  return {
    text: ['Open an empire in Diplomacy and choose Declare War. Attacking an empire you are at Peace with also asks you first. For 10 turns after a Peace deal, you can’t.',
      'You can’t declare War on an empire while you have units in its territory. Move them out first.',
      foes.length ? `You are at War with ${list(foes)}.` : 'You are not at War with any empire.'],
    show: { label: 'Show me Diplomacy', go: () => showEmpire(null) },
    next: ['siege', 'capture', 'defend'],
  };
}

function defend(c: AskContext): Answer {
  const { view: v } = c;
  const faction = factionOf(v);
  const next = ['heal', 'upgrade', 'war'];
  if (faction === 'Mongols') return { text: ['Keep a unit in each city that is close to a rival. The Mongols never build Walls.'], next };
  const name = itemName(wallsItem, faction);
  const text = [`Build ${name} and keep a unit inside. Work continues after combat. Even unfinished defenses absorb hits. The city fires only when construction finishes. Choose Reinforce ${name} to repair damage after combat.`];
  if (!v.research.known.includes('Masonry')) return { text: [...text, `Research ${techName('Masonry', isIndustryMode(v))} first to build ${name}.`], show: tech('Masonry'), next };
  const open = ownCities(v).filter((x) => !x.walls && !isOccupied(x) && !onTheWay(c, x, wallsItem));
  const can = open.find((x) => startable(c, x).some((o) => sameItem(o.item, wallsItem)));
  text.push(open.length ? `${counted(open.length, 'city', 'cities')} of yours ${open.length === 1 ? 'needs' : 'need'} to finish ${name}: ${list(open.length > 4 ? [...open.slice(0, 3).map((c) => c.name), `${open.length - 3} more`] : open.map((c) => c.name))}.`
    : `All your cities have ${name}, or have them on the way.`);
  return { text, show: can && openCity(can, { kind: 'control', name: 'build', value: itemKey(wallsItem) }), next };
}

function iron({ view: v, orders, errors }: AskContext): Answer {
  const s = pendingSpend(v, orders, errors).forecast().find((x) => x.kind === 'Iron');
  const next = ['siege', 'upgrade', 'settle'];
  if (!s?.revealed) return { text: [`You can’t see Iron yet. ${s?.hint ?? ''}`.trim()], show: s?.revealed_by ? tech(s.revealed_by) : undefined, next };
  const income = s.income.total, forge = itemName({ kind: 'Building', building: 'Forge' }, v.players.find((p) => p.id === v.me)?.faction);
  return { text: [`You have ${freeNow(v, orders, errors, 'Iron')} Iron free and get ${income > 0 ? income : 'none'} a turn.${isIndustryMode(v) ? ` A ${forge} costs ${amountOf(buildingIndustryCosts('Forge'), 'Iron')} once, then uses ${amountOf(RECIPES.Steel.uses, 'Iron')} every turn to make Steel.` : ` A unit or building that needs Iron costs ${SMALL_COST}.`}`, s.hint,
    ...(canTrade(v, 'Iron') ? [`You can also buy it at the world market in Trade${dealsOn(v) ? ', or from another empire in a deal' : ''}.`]
      : howToGet(v, 'Iron') ? [`You can also ${howToGet(v, 'Iron', 'it')} with another empire.`] : [])], next };
}

/** The advisor's own suggestion, explained. */
/** Points at what the advisor's card rings, opening the place it is in first: the card may be gone by then. */
function pointAt(target: AdvisorTarget, city: number | undefined, said: Suggestion, first?: Show): Show | undefined {
  if (!target || (target.kind === 'control' && target.name === 'closeResearch')) return undefined;
  return { label: 'Show me', ring: target, go: (s) => {
    first?.go(s);
    if (target.kind === 'tile') s.jumpTo(framing(said, target.hex), true);
    else if (target.name === 'tech' || target.name === 'queueTech') s.set({ techOpen: true });
    else if (target.name === 'build' && city !== undefined) s.select({ kind: 'city', id: city }, true);
  } };
}
function why({ view: v, orders, advice }: AskContext): Answer {
  if (!advice) return { text: ['I have no suggestion for you right now.'], next: ['next', 'win', 'settle'] };
  const about = advice.about, site = about && 'site' in about ? about.site : undefined, unit = site && v.units.find((u) => u.id === site.unit);
  const errand = !!site && !!unit && settlerErrand(v, unit, site.pos) !== null;
  const target: AdvisorTarget = errand ? { kind: 'tile', hex: site.pos } : advice.steps[advice.current]?.target ?? null;
  const point = pointAt(target, about && 'item' in about ? about.city : undefined, advice);
  // The site itself, with the Settle view shading the land round it.
  const show = site && !errand ? pointAt({ kind: 'tile', hex: site.pos }, undefined, advice, goodSites(site.unit)) : point;
  return { text: adviceLines(v, orders, advice), show: advice.show ?? show,
    next: advice.next ?? (!about ? ['next', 'defend', 'win'] : 'site' in about ? ['food', 'defend', 'win'] : 'tech' in about ? ['next', 'win'] : ['production', 'next', 'defend']) };
}

function todo({ view: v, orders, errors, local, ready }: AskContext): Answer {
  if (ready) return { text: ['You have ended your turn. The others are still playing theirs.'], next: ['win', 'gold', 'settle'] };
  const left = pendingDecisions(v, orders, errors, local);
  if (!left.length) return { text: ['Nothing needs you now. End the turn when you’re ready.'], next: ['win', 'gold', 'settle'] };
  return { text: [`${counted(left.length, 'thing')} still ${left.length === 1 ? 'needs' : 'need'} you this turn.`],
    show: { label: 'Take me to the next one', go: (s) => s.nextDecision() }, next: ['win', 'production', 'settle'] };
}

export const QUESTIONS: Question[] = [
  { id: 'advice', ask: (c) => c.advice ? c.advice.about ? adviceQuestion(c.view, c.advice) : c.advice.next ? c.advice.title : 'Why do you suggest that?' : 'What do you suggest?', words: 'suggest recommend advise advice advisor reason', weak: 'why here there best', answer: why },
  { id: 'siege', ask: () => 'What units are good for attacking cities?', words: 'attack siege wall besiege assault take conquer break catapult', weak: 'unit city good best', answer: siege },
  { id: 'capture', ask: () => 'How do I capture a city?', words: 'capture take conquer raze seize', weak: 'city', answer: capture },
  { id: 'production', ask: (c) => c.city ? `How can ${c.city.name} build faster?` : 'How can my cities build faster?', words: 'production build faster hammer construct quicker improve slow', weak: 'city', answer: production },
  { id: 'food', ask: (c) => c.city ? `How do I grow ${c.city.name}?` : 'How do I grow a city?', words: 'food grow growth population starve farm hungry bigger', weak: 'city people', answer: food },
  { id: 'gold', ask: () => 'How do I get more Gold?', words: 'gold money income market treasury rich broke upkeep coin cash', weak: 'get more', answer: gold },
  { id: 'heal', ask: () => 'How do I heal my units?', words: 'heal hurt health wound damage rest repair', weak: 'unit', answer: heal },
  { id: 'upgrade', ask: () => 'How do I upgrade my units?', words: 'upgrade stronger old obsolete modernise modernize', weak: 'unit', answer: upgrade },
  { id: 'win', ask: () => 'How do I win?', words: 'win victory vp point score goal winning mission', answer: win },
  { id: 'settle', ask: () => 'Where should I settle?', words: 'settle settler found expand new site', weak: 'city where', answer: settle },
  { id: 'war', ask: () => 'How do I declare War?', words: 'war declare peace fight enemy hostile', answer: war },
  { id: 'defend', ask: () => 'How do I defend my cities?', words: 'defend defense defence protect wall garrison safe guard', weak: 'city', answer: defend },
  { id: 'iron', ask: () => 'How do I get Iron?', words: 'iron resource deposit stockpile', weak: 'get more', answer: iron },
  { id: 'next', ask: () => 'What should I do next?', words: 'next now stuck todo help start', weak: 'should', answer: todo },
];

/** Asked first with nothing typed: what the player has open, then what most turns raise. */
export function suggested(c: AskContext): string[] {
  const ids = [...(c.advice ? ['advice'] : []), ...(c.production ? ['production', 'food'] : ['next'])];
  if (c.view.cities.some((x) => x.owner !== c.view.me && atWar(c.view, x.owner))) ids.push('siege');
  return [...new Set([...ids, 'win', 'gold', 'siege'])].slice(0, 4);
}

const stem = (word: string) => word.replace(/(ing|ed|es|s|e)$/, '').replace(/ie$|i$/, 'y');
const words = (text: string) => text.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '').split(/[^a-z0-9]+/).filter(Boolean).map(stem);
const BANK = QUESTIONS.map((q) => ({ id: q.id, strong: new Set(words(q.words)), weak: new Set(words(q.weak ?? '')) }));

/** Questions about the typed words, best first. */
export function matchQuestions(query: string): string[] {
  const typed = [...new Set(words(query))];
  return BANK.map((q) => ({ id: q.id, strong: typed.filter((w) => q.strong.has(w)).length, weak: typed.filter((w) => q.weak.has(w)).length }))
    .filter((q) => q.strong).sort((x, y) => y.strong - x.strong || y.weak - x.weak).slice(0, 4).map((q) => q.id);
}
/** Whether the words read as a question, so its answers come before the places that share its words. */
export const isQuestion = (query: string) => /\?|^\s*(how|what|where|which|who|why|when|can|could|should|do|does|is|are)\s+\S/i.test(query);
