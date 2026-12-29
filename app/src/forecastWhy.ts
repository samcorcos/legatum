// The forecast's lines, for both layouts (issue 2142). `forecastLines` decides which lines a forecast shows and words
// them (what a capture scores, the risks, the Walls, city fire, the rules); the desktop forecast card (ui/ForecastCard.tsx)
// draws them under its own testids, and `forecastWhy` adds what the phone's "Why?" sheet (mobile/trays/WhySheet.tsx,
// docs/design/phone-native/02-spec.md "Attack and the forecast") shows around them: every number the fight turns on,
// each with its breakdown, as rows of an icon and a figure (pillar 5). No JSX. The numbers are the shared forecast
// model's (forecastModel.ts) and the sentences the shared warning helpers' (ui/forecastWarnings.ts).
import { isFighter } from './airText';
import { CITY_HEAL, outriderBlocks, siegeTier } from './combat';
import { attacksInMelee, itemName, RULES, unitClass, unitIconName } from './data';
import { factionIfMet } from './empires';
import {
  airDefenceSpentText, assaultText, capturedNow, capturePointFor, combinedSummary, healthSplit, laterAttackText, laterAttackTitle, tradeMark, type forecastModel,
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
/** One side's health: before, after (null: lost), and what took it (city fire first, then the fight). `walls`: a city's Walls, whatever its people call them. */
export interface WhyHealth { label: string; walls?: true; hp: number; after: number | null; max: number; split: { label: string; value: number }[] }
/** A line that changes the decision. `vp`: a point a capture scores; `bad`: a cost or a risk; `good`: it helps you. */
export interface WhyNote { key: string; text: string; tone: 'vp' | 'bad' | 'good' | 'plain'; icon: string }
/** A rule the forecast rests on. */
export interface WhyRule { key: 'city-fire-how' | 'capture' | 'pursuit' | 'visible'; text: string }
/** A whole-fight block (several attacks on one target): a title, a row per wave or defender, and the result. */
export interface WhyBlock { key: string; title: string; rows: { key: string; label: string; value: string; note?: string }[]; result: string; tone: 'good' | 'bad' | 'plain' }

export interface ForecastWhy {
  title: string;
  tone: 'good' | 'bad' | 'even';
  /** Who takes more damage, with both numbers, and its ▲/▼ mark. */
  detail: string | null;
  detailTone: 'good' | 'bad' | 'even';
  /** Strength on each side, total and terms. Null when no fight is forecast (a later attack, a bombardment). */
  strength: { you: { total: number; terms: WhyTerm[] }; them: { who: string; total: number; terms: WhyTerm[] } } | null;
  health: WhyHealth[];
  /** Whether the city is captured this turn, under Health (the whole-fight result when only this attack hits it). */
  result: { text: string; tone: 'good' | 'bad' | 'plain' } | null;
  blocks: WhyBlock[];
  notes: WhyNote[];
  /** The rules the forecast rests on, quiet, last. */
  rules: WhyRule[];
}

const airDefenceNote = (f: BattleForecast): WhyNote[] => {
  if (f.air_defence && f.air_defence_teammate) return [{ key: 'air-defence', text: "A teammate's strike may meet the Air Defence first.", tone: 'plain', icon: 'unit-bomber' }];
  const text = airDefenceSpentText(f);
  return text ? [{ key: 'air-defence', text, tone: 'good', icon: 'unit-bomber' }] : [];
};

/** "This assumes the Spearman stays fortified (+5 strength)." and what changes if it fires first. */
export function fortifyText(m: Model): string | null {
  if (!m.fortify) return null;
  const fires = m.fortify.shoots && m.fortify.win !== m.win;
  return `This assumes the ${m.defName} stays fortified (+${m.fortify.bonus} strength).${fires ? (m.fortify.win >= 100 ? ' If it fires first, it loses that bonus, and then you destroy it.' : ' If it fires first, it loses that bonus.') : ''}`;
}

export interface ForecastLines {
  notes: WhyNote[];
  rules: WhyRule[];
}

/**
 * The lines one attack's forecast shows, in order, each keyed (the desktop card finds its line by key): what a capture
 * scores first, then the risks, the Walls and city fire, then the rules. `shot`: the other order on the same target
 * (the Keshig's), which the phone says as a line and the desktop card as its own block.
 */
export function forecastLines(f: BattleForecast, m: Model, view: PlayerView, unit: UnitView, target: Hex, o: {
  ranged: boolean; shot?: { f: BattleForecast; m: Model } | null; routeWarning?: string | null; bowNote?: string | null;
}): ForecastLines {
  const city = m.city;
  const air = unitClass(unit.kind as UnitKind) === 'Air';
  const faction = view.players.find((p) => p.id === unit.owner)?.faction;
  const defFaction = factionIfMet(view, m.defOwner);
  const melee = !o.ranged && attacksInMelee(unit.kind);
  const sacks = m.sacked;
  const notes: WhyNote[] = [];
  const note = (key: string, text: string | null | undefined, tone: WhyNote['tone'], icon: string) => { if (text) notes.push({ key, text, tone, icon }); };

  // What a capture scores, first: it can decide the attack.
  if (city && !m.assault?.city_destroyed) {
    if (!o.ranged && capturePointFor(view, city, unit.owner)) note('capital-vp', `+1 VP while you hold ${city.name}`, 'vp', 'vp');
    if (!o.ranged && !sacks) for (const { g, vp } of goalCityCaptures(view, city.id, unit.owner)) note(`goal-${g.kind}`, goalCityCaptureLine(view, g, vp), 'vp', GOAL_CITY_ICON[g.kind]);
    if (melee && !sacks) note('hold', captureHoldLine(view, city), 'vp', 'vp');
    note('homecoming', homecomingLine(city, unit, o.ranged, capturedNow(m)), 'good', 'city');
    if (melee && city.owner !== unit.owner && !sacks) note('upkeep', captureUpkeepForecast(view), 'bad', 'yield-gold');
    if (m.sackGold != null && m.sackGold > 0) {
      const reward = `+${m.sackGold} Gold (${RULES.celtsSackGoldPerPopulation} per population).`;
      note('sack', m.takenNow ? `The city burns for ${reward}` : `If you take the city, it burns for ${reward}`, m.takenNow ? 'good' : 'plain', 'yield-gold');
    }
  }
  const outrider = !o.ranged && !!m.defUnit && outriderBlocks(unit.kind as UnitKind, m.defUnit.kind as UnitKind, distance(unit.pos, target));
  if (m.peak) note('peak', m.peak, 'plain', 'mark-move');
  if (outrider) note('outrider', `If the ${m.defName} moves this turn, it gets away.`, 'bad', 'mark-move');
  if (m.defUnit?.military && outclasses(m.defUnit.kind as UnitKind, view.players.find((p) => p.id === m.defOwner)?.faction, unit.kind as UnitKind, faction, f.defender_strength.total, f.attacker_strength.total))
    note('era', forecastEraHeadline(m.defUnit.kind as UnitKind, defFaction, unit.kind as UnitKind, f.defender_strength.total, f.attacker_strength.total), 'bad', 'ui-alert');
  if (o.shot) note('shot', `Or shoot instead: strength ${o.shot.f.attacker_strength.total} vs ${o.shot.f.defender_strength.total}. ${o.shot.m.headline.title}. ${o.shot.m.headline.detail}${city ? ' A shot can’t take a city.' : ''}`, 'plain', 'unit-archer');
  if (m.aftermath) note('aftermath', m.aftermath.line, m.aftermath.severe ? 'bad' : 'plain', 'mark-move');
  note('lock', m.lockWarning, 'bad', 'mark-lock');
  note('last-city', m.rebelWarning, 'bad', 'ui-alert');
  if (city && !m.assault && f.garrison) note('garrison', garrisonHeadline(f, view, city.name, o.ranged, air, sacks), 'plain', 'fortify');
  if (city && f.spill) note('spill', spillLine(f.spill, city.name), f.spill.destroys ? 'bad' : 'plain', 'ui-alert');
  // A strike Air Defence stops never reaches the Walls: no Walls line, so no "This hit breaks them".
  // The city's Walls under its owner's name ("Bern's Alpine Redoubt. This hit breaks it."; #2183).
  const cityWalls = city ? itemName({ kind: 'Building', building: 'Walls' }, factionIfMet(view, city.owner)) : 'Walls';
  const walls = city && !f.air_defence ? wallsLine(f, city.name, m.unitLabel, siegeTier(view.research.known), m.dealt, cityWalls) : null;
  // Your attacks break the Walls together: "halve this hit" beside "100 → 0" reads as a contradiction (#2682).
  // Every plain Walls line goes then; the full-damage Siege line stays.
  const breakTogether = m.pooledCity && m.wallsLoss > 0 && m.wallsLoss >= (f.walls?.hp ?? 0) && (f.walls?.break_chance ?? 0) < 100;
  if (walls && !(breakTogether && walls.tone === 'plain')) note('walls', walls.text, walls.tone === 'good' ? 'good' : 'plain', 'ui-siege');
  if (city && !m.assault?.city_destroyed && city.hp > 0 && city.hp < city.max_hp && m.dealt > 0 && !capturedNow(m)) note('city-heal', `Damaging ${city.name} stops its +${CITY_HEAL} health end-of-turn heal this turn.`, 'good', 'mark-heal');
  notes.push(...airDefenceNote(f));
  if (air && !isFighter(unit.kind as UnitKind) && (!f.air_defence || f.air_defence_teammate)) {
    note('air-superiority', unit.kind === 'StealthBomber'
      ? 'After dogfights, a free Stealth Fighter can stop this strike.'
      : 'Fighters duel first. A free enemy Fighter can stop this strike.', 'plain', 'unit-fighter');
  }
  note('counter', m.counterText, 'plain', 'fortify');
  if (m.fire && city && m.strike) note('city-fire', `City fire: ${city.name} ${f.walls && f.walls.covered > 0 ? 'still ' : ''}fires first, −${m.fire.fire} health to your ${m.unitLabel}${m.strike.deadly ? ', which destroys it' : ''}.`, 'bad', 'city');
  if (m.strike && !m.fire) note('city-fire-elsewhere', m.elsewhereText ?? m.strike.text, 'plain', 'city');
  if (city && !m.strike && m.quiet) note('no-city-fire', `${city.name} cannot fire back: it has no standing ${cityWalls}.`, 'good', 'city');
  if (o.routeWarning) note('route', o.routeWarning, isCalmRouteNote(o.routeWarning) ? 'plain' : 'bad', isCalmRouteNote(o.routeWarning) ? 'mark-move' : 'ui-alert');
  note('bow', o.bowNote, 'plain', 'unit-archer');
  note('risk', m.risk, 'bad', 'ui-alert');
  note('fortify', fortifyText(m), 'plain', 'fortify');

  const rules: WhyRule[] = [];
  if (m.fire && m.strike) rules.push({ key: 'city-fire-how', text: `A city fires at the unit with the least health in range. ${m.strike.details}${o.ranged ? '' : ' Your unit then attacks with the health it has left.'}` });
  else if (m.strike) rules.push({ key: 'city-fire-how', text: m.strike.details });
  // With the whole-fight block the capture rule is still there to open, even when the spill destroys the unit.
  // A strike Air Defence stops reaches nothing, so how to take the city is beside the point (#2539). A "may" strike keeps it.
  if (city && !m.assault?.city_destroyed && (m.assault || !f.spill?.destroys) && !(f.air_defence && !f.air_defence_teammate)) rules.push({ key: 'capture', text: cityEntryWarning(unit, o.ranged, sacks) });
  if (!o.ranged && !m.assault?.city_destroyed) {
    rules.push({ key: 'pursuit', text: outrider ? `If it rides away, your ${m.unitLabel} stops where it is and needs orders. If it stays, your ${m.unitLabel} attacks once.`
      : `Your ${m.unitLabel} attacks once, then needs orders.${!city && m.defUnit ? ` If the ${m.defName} moves, your ${m.unitLabel} follows if it can.` : ''}` });
    rules.push({ key: 'visible', text: 'A unit that moves in may defend instead. It gets no terrain or Fortify bonus.' });
  }
  return { notes, rules };
}

/** The icon for a strength term, from its label (the core's own words: "Fortified", "Hills terrain", "Wounded"). */
export function termIcon(label: string, value: number, base: boolean, kind: UnitKind | null, faction?: Faction): string {
  if (base) return kind ? unitIconName(kind, faction) : 'city';
  const l = label.toLowerCase();
  if (l.includes('wounded')) return 'mark-heal';
  if (l.includes('fortif')) return 'fortify';
  if (l.includes('wall') || l.includes('siege') || l.includes('masonry')) return 'ui-siege';
  if (l.includes('population')) return 'title-most-populous';
  if (l === 'city' || l.includes('city') || l.includes('capital')) return 'city';
  if (l.includes('terrain') || l.includes('river') || l.includes('hills') || l.includes('forest')) return 'mark-move';
  if (l.includes('level') || l.includes('rank') || l.includes('veteran') || l.includes('promot') || l.includes('elite')) return 'effect-insight';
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
  // Rules 141: nothing left to defend it, so no strengths to compare.
  const bomb = bombardText(f, city?.name ?? null, air);
  if (f.bombard && bomb && m.sackGold == null) {
    return { title: bomb.title, tone: 'good', detail: bomb.detail, detailTone: 'even', strength: null, health: [], result: null, blocks: [],
      notes: [...airDefenceNote(f), ...(bomb.note ? [{ key: 'bombard', text: bomb.note, tone: 'plain' as const, icon: 'ui-alert' }] : [])], rules: [] };
  }
  // A melee route that arrives on a later turn: no fight this turn, so no numbers (#1551); only the shot and the route.
  if (!o.ranged && o.reachTurns && o.reachTurns > 1) {
    const later = forecastLines(f, m, view, unit, target, o).notes.filter((n) => n.key === 'shot' || n.key === 'route');
    return { title: laterAttackTitle(!!o.shot), tone: 'even', detail: o.doomed ? null : laterAttackText(m.unitLabel, city ? city.name : `the enemy ${m.defName}`, o.reachTurns), detailTone: 'even',
      strength: null, health: [], result: null, blocks: [], notes: later, rules: [] };
  }
  const faction = view.players.find((p) => p.id === unit.owner)?.faction;
  const defFaction = factionIfMet(view, m.defOwner);
  const { notes, rules } = forecastLines(f, m, view, unit, target, o);

  // Health on each side; a city's Walls first, which take the hit before its health (rules 62).
  const lost = m.headline.kind === 'loss';
  // The parts sum to the loss above them, as on the desktop card: the counterattack is your share of it (#2682).
  const split = healthSplit(f, m);
  const youSplit = split ? [{ label: 'City fire', value: split.fire }, { label: 'Counterattack', value: split.attack }].filter((s) => s.value > 0) : [];
  const health: WhyHealth[] = [{ label: `Your ${m.unitLabel}`, hp: f.attacker_hp, after: lost ? null : m.hpAfter, max: 100, split: youSplit }];
  const cityHeld = !!city && !(m.defUnit && m.defUnit.military);
  const wallsHit = cityHeld && !!f.walls && (f.walls.max_hp ?? 0) > 0 && m.wallsLoss > 0;
  if (wallsHit && f.walls) health.push({ walls: true, label: `${city!.name}'s ${itemName({ kind: 'Building', building: 'Walls' }, factionIfMet(view, city!.owner))}`, hp: f.walls.hp ?? 0, after: (f.walls.hp ?? 0) - m.wallsLoss, max: f.walls.max_hp ?? 0, split: [] });
  // Walls that take the whole hit leave the city's own health as it was: that row says nothing (#2696).
  if (!m.interceptedWithCombined && !m.wallsTakeAll) health.push({ label: city && !cityHeld ? `${m.defName} garrison` : m.defName, hp: f.defender_hp, after: m.assault?.city_destroyed || (!cityHeld && m.win >= 100) ? null : m.defAfter, max: m.defMax, split: [] });

  const blocks: WhyBlock[] = [];
  let result: ForecastWhy['result'] = null;
  const a = city && m.assault ? assaultText(m, view, homecoming(city, unit, o.ranged)) : null;
  // The capture rule at the bottom already says ranged units can't capture cities; don't repeat it in the result (#2696).
  const captureText = a && !m.assault!.can_capture && rules.some((r) => r.key === 'capture')
    ? a.capture.replace(/^A shot cannot (?:capture|sack) a city\.\s*/, '')
    : a?.capture ?? '';
  // Only this attack on the city: Health already has the city, so a garrison whose health changes joins Health and
  // the result sits under it. Other attacks share the target: the whole fight is its own block.
  if (a && m.assault!.attacks > 1) blocks.push({ key: 'assault', title: a.title, rows: a.rows.map((r) => ({ key: r.key, label: r.label, value: `${r.hp} → ${r.after}`, note: r.note })), result: captureText, tone: a.captureTone });
  else if (a) {
    for (const r of a.rows) if (r.key !== 'city') health.push({ label: r.label, hp: r.hp, after: r.after <= 0 ? null : r.after, max: 100, split: [] });
    if (captureText) result = { text: captureText, tone: a.captureTone };
  }
  if (!city && o.combined) {
    const c = combinedSummary(o.combined);
    blocks.push({ key: 'combined', title: `${c.title}: health ${o.combined.defender_hp} → ${o.combined.hp_after}`, rows: c.rows.map((r) => ({ key: r.key, label: r.label, value: r.detail, note: r.note })), result: c.outcome, tone: c.tone === 'good' ? 'good' : 'plain' });
  }

  // The city's shot has the totals of the tables above: say the rule, not the same terms again; when it fights at
  // different strengths, state them in plain English rather than a formula. When the shot goes to another unit
  // (!m.fire), keep only the rule so it never states a shot at this unit (#2696).
  const shot = f.city_strike;
  const sameTerms = !!m.fire && !!shot && shot.city_strength.total === m.strengths.them.total && shot.attacker_defense.total === m.strengths.you.total;
  const shown = !shot || !city ? rules : rules.map((r) => {
    if (r.key !== 'city-fire-how') return r;
    if (!m.fire) return { ...r, text: 'A city fires at the unit with the least health in range, before anyone moves.' };
    if (sameTerms) return { ...r, text: `A city fires at the unit with the least health in range, before anyone moves.${o.ranged ? '' : ' Your unit then attacks with the health it has left.'}` };
    const strengths = `Its strength is ${shot.city_strength.total} against your ${m.unitLabel}'s ${shot.attacker_defense.total}.`;
    return { ...r, text: `${city.name} fires at the unit with the least health in range, before anyone moves. ${strengths}${o.ranged ? '' : ' Your unit then attacks with the health it has left.'}` };
  });

  return {
    title: m.headline.title, tone: m.tone, detail: `${tradeMark(m.headline.tradeTone)}${m.headline.detail}`, detailTone: m.headline.tradeTone,
    strength: { you: { total: m.strengths.you.total, terms: terms(m.strengths.you, unit.kind as UnitKind, faction) }, them: { who: m.intercepted ? 'Air Defence' : 'Their', total: m.strengths.them.total, terms: terms(m.strengths.them, m.intercepted ? 'JetFighter' : cityHeld ? null : (m.defUnit?.kind as UnitKind | undefined) ?? null, defFaction) } },
    health, result, blocks, notes, rules: shown,
  };
}
