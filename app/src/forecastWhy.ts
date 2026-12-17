// "Why?" behind the phone's forecast strip (docs/design/phone-native/02-spec.md, "Attack and the forecast"; issue 2142):
// every number the fight turns on, each with its breakdown, as rows of an icon and a figure (pillar 5), then the lines
// that change the decision. No JSX: the phone sheet (mobile/trays/WhySheet.tsx) draws it. The numbers are the shared
// forecast model's (forecastModel.ts) and the sentences the shared warning helpers' (ui/forecastWarnings.ts), the same
// ones the desktop forecast card (ui/ForecastCard.tsx) shows, so the two never disagree.
import { CITY_HEAL, outriderBlocks, siegeTier } from './combat';
import { attacksInMelee, RULES, unitClass, unitIconName } from './data';
import {
  assaultText, capturedNow, capturePointFor, combinedSummary, killHeals, laterAttackText, laterAttackTitle, tradeMark, type forecastModel,
} from './forecastModel';
import { goalCityCaptureLine, goalCityCaptures, GOAL_CITY_ICON } from './goalCities';
import { distance } from './hex';
import { captureHoldLine } from './holdSources';
import { forecastEraHeadline, outclasses } from './map/unitEra';
import { isCalmRouteNote } from './path';
import type { BattleForecast, Breakdown, CombinedUnitForecast, Faction, Hex, PlayerView, UnitKind, UnitView } from './types';
import { captureUpkeepForecast } from './ui/cityUpkeepForecast';
import { bombardText, cityEntryWarning, garrisonHeadline, homecoming, homecomingLine, spillLine, wallsLine } from './ui/forecastWarnings';

type Model = ReturnType<typeof forecastModel>;

/** One strength term: its icon, the core's own label and its value (the first term is the unit's base strength). */
export interface WhyTerm { icon: string; label: string; value: number; base: boolean }
/** One side's health: before, after (null: lost), and what took it (city fire first, then the fight). */
export interface WhyHealth { label: string; hp: number; after: number | null; max: number; split: { label: string; value: number }[] }
/** A line that changes the decision. `vp`: a point a capture scores; `bad`: a cost or a risk; `good`: it helps you. */
export interface WhyNote { key: string; text: string; tone: 'vp' | 'bad' | 'good' | 'plain'; icon: string }
/** A whole-fight block (several attacks on one target): a title, a row per wave or defender, and the result. */
export interface WhyBlock { key: string; title: string; rows: { key: string; label: string; value: string; note?: string }[]; result: string; tone: 'good' | 'bad' | 'plain' }

export interface ForecastWhy {
  title: string;
  tone: 'good' | 'bad' | 'even';
  /** Who takes more damage, with both numbers, and its ▲/▼ mark. */
  detail: string | null;
  detailTone: 'good' | 'bad' | 'even';
  /** Strength on each side, total and terms. Null when no fight is forecast (a later attack, a bombardment). */
  strength: { you: { total: number; terms: WhyTerm[] }; them: { total: number; terms: WhyTerm[] } } | null;
  health: WhyHealth[];
  blocks: WhyBlock[];
  notes: WhyNote[];
  /** The rules the forecast rests on, quiet, last. */
  rules: string[];
}

/** The icon for a strength term, from its label (the core's own words: "Fortified", "Hills terrain", "Wounded"). */
export function termIcon(label: string, value: number, base: boolean, kind: UnitKind | null, faction?: Faction): string {
  if (base) return kind ? unitIconName(kind, faction) : 'city';
  const l = label.toLowerCase();
  if (l.includes('wounded')) return 'mark-heal';
  if (l.includes('fortif')) return 'fortify';
  if (l.includes('wall') || l.includes('siege') || l.includes('masonry')) return 'ui-siege';
  if (l === 'city' || l.includes('city') || l.includes('capital')) return 'city';
  if (l.includes('terrain') || l.includes('river') || l.includes('hills') || l.includes('forest')) return 'mark-move';
  if (l.includes('rank') || l.includes('veteran') || l.includes('promot') || l.includes('elite')) return 'effect-insight';
  if (l.includes('supply') || l.includes('unsupplied')) return 'ui-alert';
  return value < 0 ? 'ui-trend-down' : 'ui-trend-up';
}

const terms = (b: Breakdown, kind: UnitKind | null, faction?: Faction): WhyTerm[] => b.parts.map(([label, value], i) => ({ icon: termIcon(label, value, i === 0, kind, faction), label, value, base: i === 0 }));

/** Everything the strip's "Why?" opens for one aimed attack. */
export function forecastWhy(f: BattleForecast, m: Model, view: PlayerView, unit: UnitView, target: Hex, o: {
  ranged: boolean; reachTurns?: number; doomed?: boolean; shot?: { f: BattleForecast; m: Model } | null; combined?: CombinedUnitForecast | null;
  routeWarning?: string | null; bowNote?: string | null;
}): ForecastWhy {
  const city = m.city;
  const air = unitClass(unit.kind as UnitKind) === 'Air';
  const route: WhyNote[] = o.routeWarning ? [{ key: 'route', text: o.routeWarning, tone: isCalmRouteNote(o.routeWarning) ? 'plain' : 'bad', icon: isCalmRouteNote(o.routeWarning) ? 'mark-move' : 'ui-alert' }] : [];
  const shotNote = (s: { f: BattleForecast; m: Model } | null | undefined): WhyNote[] => s ? [{
    key: 'shot', tone: 'plain', icon: 'unit-archer',
    text: `Or shoot instead: strength ${s.f.attacker_strength.total} vs ${s.f.defender_strength.total}. ${s.m.headline.title}. ${s.m.headline.detail}${city ? ' A shot can’t take a city.' : ''}`,
  }] : [];
  // Rules 141: nothing left to defend it, so no strengths to compare.
  const bomb = bombardText(f, city?.name ?? null, air);
  if (f.bombard && bomb) {
    return { title: bomb.title, tone: 'good', detail: bomb.detail, detailTone: 'even', strength: null, health: [], blocks: [],
      notes: bomb.note ? [{ key: 'bombard', text: bomb.note, tone: 'plain', icon: 'ui-alert' }] : [], rules: [] };
  }
  // A melee route that arrives on a later turn: no fight this turn, so no numbers (#1551).
  if (!o.ranged && o.reachTurns && o.reachTurns > 1) {
    return { title: laterAttackTitle(!!o.shot), tone: 'even', detail: o.doomed ? null : laterAttackText(m.unitLabel, city ? city.name : `the enemy ${m.defName}`, o.reachTurns), detailTone: 'even',
      strength: null, health: [], blocks: [], notes: [...shotNote(o.shot), ...route], rules: [] };
  }
  const faction = view.players.find((p) => p.id === unit.owner)?.faction;
  const defFaction = view.players.find((p) => p.id === m.defOwner)?.faction;
  const melee = !o.ranged && attacksInMelee(unit.kind);
  const sacks = faction === 'Celts' && !!city && city.founder !== unit.owner;
  const notes: WhyNote[] = [];
  const note = (key: string, text: string | null | undefined, tone: WhyNote['tone'], icon: string) => { if (text) notes.push({ key, text, tone, icon }); };

  // What a capture scores, first: it can decide the attack.
  if (city && !o.ranged && capturePointFor(view, city, unit.owner)) note('capital-vp', `+1 VP while you hold ${city.name}`, 'vp', 'vp');
  if (city && !o.ranged && !sacks) for (const { g, vp } of goalCityCaptures(view, city.id, unit.owner)) note(`goal-${g.kind}`, goalCityCaptureLine(view, g, vp), 'vp', GOAL_CITY_ICON[g.kind]);
  if (city && melee) note('hold', captureHoldLine(view, city), 'vp', 'vp');
  if (city) note('homecoming', homecomingLine(city, unit, o.ranged, capturedNow(m)), 'good', 'city');
  if (city && melee && city.owner !== unit.owner && !sacks) note('upkeep', captureUpkeepForecast(view), 'bad', 'yield-gold');
  if (city && f.sack_gold !== undefined) note('sack', `Sack: +${f.sack_gold} Gold (${RULES.celtsSackGoldPerPopulation} per population).`, 'good', 'yield-gold');
  const outrider = !o.ranged && !!m.defUnit && outriderBlocks(unit.kind as UnitKind, m.defUnit.kind as UnitKind, distance(unit.pos, target));
  if (outrider) note('outrider', `If the ${m.defName} moves this turn, it gets away.`, 'bad', 'mark-move');
  if (m.defUnit?.military && outclasses(m.defUnit.kind as UnitKind, defFaction, unit.kind as UnitKind, faction, f.defender_strength.total, f.attacker_strength.total))
    note('era', forecastEraHeadline(m.defUnit.kind as UnitKind, defFaction, unit.kind as UnitKind, f.defender_strength.total, f.attacker_strength.total), 'bad', 'ui-alert');
  notes.push(...shotNote(o.shot));
  if (m.aftermath) note('aftermath', m.aftermath.line, m.aftermath.severe ? 'bad' : 'plain', 'mark-move');
  note('lock', m.lockWarning, 'bad', 'mark-lock');
  note('last-city', m.rebelWarning, 'bad', 'ui-alert');
  if (city && !m.assault && f.garrison) note('garrison', garrisonHeadline(f, view, city.name, o.ranged, air), 'plain', 'fortify');
  if (city && f.spill) note('spill', spillLine(f.spill, city.name), f.spill.destroys ? 'bad' : 'plain', 'ui-alert');
  const walls = city && !f.air_defence ? wallsLine(f, city.name, m.unitLabel, siegeTier(view.research.known), m.dealt) : null;
  if (walls) note('walls', walls.text, walls.tone === 'good' ? 'good' : 'plain', 'ui-siege');
  if (city && city.hp > 0 && city.hp < city.max_hp && m.dealt > 0) note('city-heal', `Damaging ${city.name} stops its +${CITY_HEAL} health end-of-turn heal this turn.`, 'good', 'mark-heal');
  note('counter', m.counterText, 'plain', 'fortify');
  if (m.fire && city && m.strike) note('city-fire', `${city.name} ${f.walls && f.walls.covered > 0 ? 'still ' : ''}fires first: −${m.fire.fire} health to your ${m.unitLabel}${m.strike.deadly ? ', which destroys it' : ''}.`, 'bad', 'city');
  if (m.strike && !m.fire) note('city-fire-elsewhere', m.elsewhereText ?? m.strike.text, 'plain', 'city');
  if (city && !m.strike && m.quiet) note('no-city-fire', `${city.name} cannot fire back: it has no standing Walls.`, 'good', 'city');
  notes.push(...route);
  note('bow', o.bowNote, 'plain', 'unit-archer');
  note('risk', m.risk, 'bad', 'ui-alert');
  if (m.fortify) {
    const fires = m.fortify.shoots && m.fortify.win !== m.win;
    note('fortify', `This assumes the ${m.defName} stays fortified (+${m.fortify.bonus} strength).${fires ? (m.fortify.win >= 100 ? ' If it fires first, it loses that bonus, and then you destroy it.' : ' If it fires first, it loses that bonus.') : ''}`, 'plain', 'fortify');
  }
  if (killHeals(view, unit, m)) note('sparta', 'A kill restores up to 100 health, shared by your surviving melee infantry that hit the target.', 'good', 'mark-heal');

  // Health on each side; a city's Walls first, which take the hit before its health (rules 62).
  const lost = m.headline.kind === 'loss';
  const youSplit = m.fire ? [{ label: 'City fire', value: m.fire.fire }, ...(m.fire.attack ? [{ label: 'Counterattack', value: m.fire.attack }] : [])]
    : m.preContactDamage > 0 ? [{ label: 'City fire', value: m.preContactDamage }, ...(m.combinedReply ? [{ label: 'Counterattack', value: m.combinedReply }] : [])] : [];
  const health: WhyHealth[] = [{ label: `Your ${m.unitLabel}`, hp: f.attacker_hp, after: lost ? null : m.hpAfter, max: 100, split: youSplit }];
  const cityHeld = !!city && !(m.defUnit && m.defUnit.military);
  if (cityHeld && f.walls && (f.walls.max_hp ?? 0) > 0) health.push({ label: `${city!.name} Walls`, hp: f.walls.hp ?? 0, after: (f.walls.hp ?? 0) - m.wallsLoss, max: f.walls.max_hp ?? 0, split: [] });
  if (!m.interceptedWithCombined) health.push({ label: m.defName, hp: f.defender_hp, after: !cityHeld && m.win >= 100 ? null : m.defAfter, max: m.defMax, split: [] });

  const blocks: WhyBlock[] = [];
  const a = city && m.assault ? assaultText(m, view, homecoming(city, unit, o.ranged)) : null;
  if (a) blocks.push({ key: 'assault', title: a.title, rows: a.rows.map((r) => ({ key: r.key, label: r.label, value: `${r.hp} → ${r.after}`, note: r.note })), result: a.capture, tone: a.captureTone });
  if (!city && o.combined) {
    const c = combinedSummary(o.combined);
    blocks.push({ key: 'combined', title: `${c.title}: health ${o.combined.defender_hp} → ${o.combined.hp_after}`, rows: c.rows.map((r) => ({ key: r.key, label: r.label, value: r.detail, note: r.note })), result: c.outcome, tone: c.tone === 'good' ? 'good' : 'plain' });
  }

  const rules: string[] = [];
  if (m.fire && m.strike) rules.push(`City fire: it fires at the unit with the least health in range. ${m.strike.details}${o.ranged ? '' : ' Your attack then fights at the reduced health.'}`);
  else if (m.strike) rules.push(`City fire: ${m.strike.details}`);
  if (city && !f.spill?.destroys) rules.push(cityEntryWarning(unit, o.ranged));
  if (!o.ranged) {
    rules.push(outrider ? `If it rides away, your ${m.unitLabel} stops where it is and needs orders. If it stays, your ${m.unitLabel} attacks once.`
      : `One attack this turn, then your ${m.unitLabel} needs orders.${!city && m.defUnit ? ` It targets the ${m.defName}, not its tile: if the ${m.defName} moves this turn, your ${m.unitLabel} pursues it and attacks where it stops, if it can reach it.` : ''}`);
    rules.push('Based on visible positions. Incoming units can change the defender and fight without terrain or fortify bonuses.');
  }

  return {
    title: m.headline.title, tone: m.tone, detail: `${tradeMark(m.headline.tradeTone)}${m.headline.detail}`, detailTone: m.headline.tradeTone,
    strength: { you: { total: f.attacker_strength.total, terms: terms(f.attacker_strength, unit.kind as UnitKind, faction) }, them: { total: f.defender_strength.total, terms: terms(f.defender_strength, cityHeld ? null : (m.defUnit?.kind as UnitKind | undefined) ?? null, defFaction) } },
    health, blocks, notes, rules,
  };
}
