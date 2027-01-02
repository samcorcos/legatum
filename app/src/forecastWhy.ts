// The forecast's lines (issue 2142). `forecastLines` decides which lines a forecast shows and words them (what a capture
// scores, the risks, the Walls, city fire, the rules); the forecast card (ui/ForecastCard.tsx) draws them under its own
// testids. No JSX. The numbers are the forecast model's (forecastModel.ts) and the sentences the warning helpers'
// (ui/forecastWarnings.ts).
import { liberationLine } from './ui/forecastWarnings';
import { isFighter } from './airText';
import { knownFighterWarning } from './knownFighters';
import { CITY_HEAL, outriderBlocks, siegeTier } from './combat';
import { attacksInMelee, canHaveSiege, itemName, RULES, unitClass } from './data';
import { capitalFallOf } from './buyCity';
import { factionIfMet, unmetPlayer } from './empires';
import { airDefenceSpentText, capturedNow, capturePointFor, type forecastModel } from './forecastModel';
import { returnsHome } from './foreignCity';
import { distance } from './hex';
import { captureHoldLine } from './holdSources';
import { forecastEraHeadline, outclasses } from './map/unitEra';
import { isCalmRouteNote } from './path';
import type { BattleForecast, Hex, PlayerView, UnitKind, UnitView } from './types';
import { cityEntryWarning, garrisonHeadline, spillLine, wallsLine } from './ui/forecastWarnings';

type Model = ReturnType<typeof forecastModel>;

/** A line that changes the decision. `vp`: a point a capture scores; `bad`: a cost or a risk; `good`: it helps you. */
export interface WhyNote { key: string; text: string; tone: 'vp' | 'bad' | 'good' | 'plain'; icon: string }
/** A rule the forecast rests on. */
export interface WhyRule { key: 'city-fire-how' | 'capture' | 'pursuit' | 'visible'; text: string }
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
 * The lines one attack's forecast shows, in order, each keyed (the card finds its line by key): what a capture scores
 * first, then the risks, the Walls and city fire, then the rules.
 */
export function forecastLines(f: BattleForecast, m: Model, view: PlayerView, unit: UnitView, target: Hex, o: {
  ranged: boolean; routeWarning?: string | null; bowNote?: string | null;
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
  if (city) {
    const back = city.occupied_from === unit.owner;
    // Freed for another empire, it goes back to them this turn.
    const freed = !back && returnsHome(view, city, unit.owner);
    if (!o.ranged && !freed && capturePointFor(view, city, unit.owner)) note('capital-vp', back ? `+1 VP if you retake ${city.name}`
      // Byzantium's capital is yours when it falls, every other at the Peace. Before contact one line is true of both, so it gives neither away (#4553).
      : unmetPlayer(view, city.owner) ? `+1 VP once ${city.name} is yours`
      : capitalFallOf(view, city.id) ? `+1 VP while you hold ${city.name}` : `+1 VP if you keep ${city.name} at Peace`, 'vp', 'vp');
    if (melee && !sacks) note('hold', captureHoldLine(view, city), 'vp', 'vp');
    note('homecoming', capturedNow(m) ? null : m.homeLine, 'good', 'city');
    if (m.sackGold != null && m.sackGold > 0) {
      const reward = `+${m.sackGold} Gold (${RULES.celtsSackGoldPerPopulation} per population).`;
      note('sack', m.takenNow ? `The city burns for ${reward}` : `If you take the city, it burns for ${reward}`, m.takenNow ? 'good' : 'plain', 'yield-gold');
    }
  }
  const outrider = !o.ranged && !!m.defUnit && outriderBlocks(unit.kind as UnitKind, m.defUnit.kind as UnitKind, distance(unit.pos, target));
  if (m.peak) note('peak', m.peak, 'plain', 'mark-move');
  if (outrider) note('outrider', `If the ${m.defName} moves this turn, it gets away.`, 'bad', 'mark-move');
  const strengths = m.intercepted ? { you: f.attacker_strength, them: f.defender_strength } : m.strengths;
  if (strengths && m.defUnit?.military && outclasses(m.defUnit.kind as UnitKind, view.players.find((p) => p.id === m.defOwner)?.faction, unit.kind as UnitKind, faction, strengths.them.total, strengths.you.total))
    note('era', forecastEraHeadline(m.defUnit.kind as UnitKind, defFaction, unit.kind as UnitKind, strengths.them.total, strengths.you.total), 'bad', 'ui-alert');
  if (m.aftermath) note('aftermath', m.aftermath.line, m.aftermath.severe ? 'bad' : 'plain', 'mark-move');
  note('lock', m.lockWarning, 'bad', 'mark-lock');
  note('last-city', m.rebelWarning, 'bad', 'ui-alert');
  note('conquests', m.conquestWarning, 'bad', 'ui-tally-city');
  if (city && !m.assault && f.garrison) note('garrison', f.liberated_to != null ? liberationLine(view, city.name, f.liberated_to) : garrisonHeadline(f, view, city.name, o.ranged, air, sacks), 'plain', 'fortify');
  if (city && f.spill) note('spill', spillLine(f.spill, city.name), 'plain', 'ui-alert');
  // A strike Air Defence stops never reaches the Walls: no Walls line, so no "This hit breaks them".
  // The city's Walls under its owner's name ("Bern's Alpine Redoubt. This hit breaks it."; #2183).
  const cityWalls = city ? itemName({ kind: 'Building', building: 'Walls' }, factionIfMet(view, city.owner)) : 'Walls';
  const walls = city && !f.air_defence ? wallsLine(f, city.name, m.unitLabel, canHaveSiege(unit.kind as UnitKind) ? siegeTier(view.research.known) : 0, m.dealt, cityWalls) : null;
  // Your attacks break the Walls together: "halve this hit" beside "100 → 0" reads as a contradiction (#2682).
  // Every plain Walls line goes then; the full-damage Siege line stays.
  const breakTogether = m.pooledCity && m.wallsLoss > 0 && m.wallsLoss >= (f.walls?.hp ?? 0) && (f.walls?.break_chance ?? 0) < 100;
  if (walls && !(breakTogether && walls.tone === 'plain')) note('walls', walls.text, walls.tone === 'good' ? 'good' : 'plain', 'ui-siege');
  if (city && city.hp > 0 && city.hp < city.max_hp && m.dealt > 0 && !capturedNow(m)) note('city-heal', `Damaging ${city.name} stops its +${CITY_HEAL} health end-of-turn heal this turn.`, 'good', 'mark-heal');
  notes.push(...airDefenceNote(f));
  const fighter = air && (!f.air_defence || f.air_defence_teammate) ? knownFighterWarning(view, unit.kind as UnitKind, target) : null;
  if (fighter) note('known-fighter', `${fighter}.`, 'plain', 'unit-fighter');
  else if (air && !isFighter(unit.kind as UnitKind) && (!f.air_defence || f.air_defence_teammate)) {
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
  // With the whole-fight block the capture rule is still there to open.
  // A strike Air Defence stops reaches nothing, so how to take the city is beside the point (#2539). A "may" strike keeps it.
  if (city && !(f.air_defence && !f.air_defence_teammate)) rules.push({ key: 'capture', text: cityEntryWarning(unit, o.ranged, sacks) });
  if (!o.ranged) {
    rules.push({ key: 'pursuit', text: outrider ? `If it rides away, your ${m.unitLabel} stops where it is and needs orders. If it stays, your ${m.unitLabel} attacks once.`
      : `Your ${m.unitLabel} attacks once, then needs orders.${!city && m.defUnit ? ` If the ${m.defName} moves, your ${m.unitLabel} follows if it can.` : ''}` });
    rules.push({ key: 'visible', text: 'A unit that moves in may defend instead. It gets no terrain or Fortify bonus.' });
  }
  return { notes, rules };
}
