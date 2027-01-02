import {
  ageName, BUILDING_KINDS, BUILDING_NAME, buildingRequires, FACTIONS, FACTION_INFO, IMPROVEMENT_INFO, IMPROVEMENT_KINDS, siegeRule, TECH_ERA, TERRAIN_NAME,
  RULES, UNIT_KINDS, UNIT_NAME, unitRequires, availableToPlayer, CONSCRIPT_EDGE, defenseBonus, eraName, eraWords, isConscript, isGreatWork, isNoGoldPlayer, itemDescription, itemName, itemSummary, pluralUnit, resourceRevealedBy, techName, terrainYieldsFor, treeTechs, viewerMoveCost,
} from '../data';
import { buildingIndustryCosts, MACHINES_UNITS, MICROCHIP_UNITS, MUNITIONS_UNITS, STEEL_UNITS, isIndustryMode } from '../industry';
import { perkName, perkSummary } from '../promotion';
import { amountOf } from '../stockpile';
import { MACHINES_RULE, MICROCHIPS_RULE, MUNITIONS_RULE, RESOURCES, STEEL_RULE, RESOURCE_INFO, improvementUseless, isStrategic, nileYields, resourceBenefitLines, revealHint, unitCosts, unitSupplyLine } from '../resources';
import { missionTree } from '../missions/catalog';
import { cityOf, keepWords, missionNode, missionsOpen } from '../missions/model';
import { openMissions } from '../missions/state';
import { upperFirst } from '../plural';
import { andList } from '../rivalWin';
import type { State } from '../store';
import type { ProductionItem, SupplyKind, TechId, Terrain, UnitKind, VeteranPerk } from '../types';
import type { Destination } from './commandDestinations';
import { useGuide, type GuideSection } from './guideState';
import { benefitLine, techCardUnlocks } from './techCardUnlocks';
import { YIELD_KEYS, YIELD_LABEL } from './yieldKeys';

/** Their card's second line continues the first, so both are needed. */
const TWO_LINES = new Set<string>(['FertilizerWorks', 'HaberBoschPlant', 'MunitionsWorks', 'ChipFab']);
const sentence = (text: string) => /[.!?]$/.test(text) ? text : text + '.';

/**
 * Every named thing in the rules, with what it is. The words are the ones its card shows, so nothing is written twice.
 * The Guide's own headings and rules are added by `guideIndex.tsx`.
 */
export function topics(s: State): Destination[] {
  const view = s.views?.[s.seat];
  const faction = view?.players.find((p) => p.id === view.me)?.faction;
  if (!view || !faction) return [];
  const { research } = view;
  const industry = isIndustryMode(view);
  const topic = (label: string, detail: string, aliases: string, text: string[], go: () => void): Destination =>
    ({ label, detail, aliases, text: text.map(sentence), topic: true, go });
  const guide = (section: GuideSection, heading: string) => () => useGuide.getState().show(section, heading);
  const tech = (id: TechId) => () => s.set({ techOpen: true, techFocus: { tech: id } });
  const researched = (id: TechId | null) => !!id && research.catalog.some((t) => t.tech === id);
  const rows: Destination[] = [];

  /** What a material is for comes before how it is made: that is what players ask. */
  const unitNames = (units: readonly UnitKind[]) => andList(units.map((unit) => ({ kind: 'Unit', unit }) as const)
    .filter((it) => availableToPlayer(faction, it, industry)).map((it) => pluralUnit(itemName(it, faction))));
  const usedBy = (units: readonly UnitKind[], material: SupplyKind) => {
    const amounts = [...new Set(units.map((u) => amountOf(unitCosts(u, industry), material)))].sort((a, b) => a - b);
    return `Each of these costs ${material}: ${amounts.map((n) => `${n} for ${unitNames(units.filter((u) => amountOf(unitCosts(u, industry), material) === n))}`).join('; ')}`;
  };
  if (industry) rows.push(
    topic('Steel', 'Industry good', 'forge foundry factory', [usedBy(STEEL_UNITS, 'Steel'), STEEL_RULE], guide('cities', 'Steel, Munitions, Machines and Microchips')),
    topic('Munitions', 'Industry good', 'munitions works powder', [usedBy(MUNITIONS_UNITS, 'Munitions'), MUNITIONS_RULE], guide('cities', 'Steel, Munitions, Machines and Microchips')),
    topic('Machines', 'Industry good', 'machine factory', [usedBy(MACHINES_UNITS, 'Machines'), MACHINES_RULE], guide('cities', 'Steel, Munitions, Machines and Microchips')),
    topic('Microchips', 'Industry good', 'chips microchip chip fab semiconductor', [usedBy(MICROCHIP_UNITS, 'Microchips'), MICROCHIPS_RULE], guide('cities', 'Steel, Munitions, Machines and Microchips')));

  for (const r of RESOURCES) {
    const direct = UNIT_KINDS.filter((u) => amountOf(unitCosts(u, industry), r as SupplyKind) > 0);
    const users = direct.length ? [usedBy(direct, r as SupplyKind)] : [];
    if (industry) users.push(...BUILDING_KINDS.filter((b) => amountOf(buildingIndustryCosts(b), r as SupplyKind) > 0)
      .map((b) => `A ${itemName({ kind: 'Building', building: b }, faction)} costs ${amountOf(buildingIndustryCosts(b), r as SupplyKind)} ${r}, once`));
    rows.push(topic(RESOURCE_INFO[r].name, isStrategic(r) ? 'Strategic resource' : 'Resource', 'deposit',
      [...users,
        ...resourceBenefitLines(r, research.known, faction, false, industry),
        ...(isStrategic(r) && !research.known.includes(resourceRevealedBy(r, industry)!) ? [revealHint(r, resourceRevealedBy(r, industry))] : [])],
      guide('cities', 'Resources: strategic resources begin with Iron')));
  }

  for (const id of treeTechs(industry)) {
    const unlocks = techCardUnlocks(research, id, faction, industry);
    const things = unlocks.filter((u) => u.kind !== 'Effect').map((u) => u.label);
    const needs = research.catalog.find((t) => t.tech === id)?.prerequisites ?? [];
    rows.push(topic(techName(id, industry), 'Technology · ' + eraWords(eraName(TECH_ERA[id])), 'tech research', [
      ...(things.length ? ['Unlocks ' + things.join(', ')] : []),
      ...unlocks.filter((u) => u.kind === 'Effect').map(benefitLine),
      ...(!researched(id) ? ['Your empire has no use for it, so you never research it'] : research.known.includes(id) ? ['You know it']
        : needs.length ? ['Needs ' + needs.map((t) => techName(t, industry)).join(', ')] : []),
    ], researched(id) ? tech(id) : () => s.set({ techOpen: true })));
  }

  // Each people's own version is a thing of its own to look up: the Granary, and Egypt's Royal Granary.
  const item = (it: ProductionItem, detail: string, aliases: string, requires: TechId | null, elsewhere: () => void) => {
    const mine = availableToPlayer(faction, it, industry) ? itemName(it, faction) : null, named = new Set<string>();
    for (const people of [...(mine ? [faction] : []), ...FACTIONS]) {
      const name = itemName(it, people);
      if (named.has(name) || !availableToPlayer(people, it, industry)) continue;
      named.add(name);
      const own = name === mine, standard = it.kind === 'Unit' ? UNIT_NAME[it.unit] : it.kind === 'Building' ? BUILDING_NAME[it.building] : name;
      const summary = itemSummary(it, people, industry, research.known), full = itemDescription(it, people, industry);
      const supply = it.kind === 'Unit' ? unitSupplyLine(it.unit, industry, people, { canBuy: !isNoGoldPlayer(view) }) : null;
      rows.push(topic(name, name === standard ? detail : `${detail} · ${FACTION_INFO[people].name}`, own ? `${standard} ${aliases}` : '', [
        ...(isConscript(it, people) ? [upperFirst(CONSCRIPT_EDGE)] : []),
        ...(supply ? [supply] : []),
        // An improvement's description leaves out what it gives.
        ...(it.kind === 'Building' && TWO_LINES.has(it.building) ? [summary, full] : it.kind !== 'Improvement' ? [full] : improvementUseless(people, it.improvement) ? [`Gives you nothing: you have no ${people === 'Inca' ? 'Gold' : 'Production'}`] : [summary, full]),
        ...(name !== standard && !standard.startsWith('Upgrade') && !full.includes('eplaces') ? ['Replaces the ' + standard] : []),
        ...(!own ? ["Your empire can't build it" + (mine ? `. It has the ${mine} instead` : '')] : researched(requires) && !full.includes('Needs ' + techName(requires!, industry)) ? ['Unlocked by ' + techName(requires!, industry)] : []),
      ], own && researched(requires) ? tech(requires!) : elsewhere));
    }
  };
  for (const unit of UNIT_KINDS) {
    const it = { kind: 'Unit', unit } as const;
    item(it, 'Unit type', pluralUnit(itemName(it, faction)), unitRequires(unit, industry), guide('combat', 'Three classes, one triangle'));
  }
  for (const building of BUILDING_KINDS) item({ kind: 'Building', building }, isGreatWork(building) ? 'World wonder' : 'Building',
    '', buildingRequires(building, industry), guide('cities', 'Growth and production'));
  for (const improvement of IMPROVEMENT_KINDS) item({ kind: 'Improvement', improvement, tile: { q: 0, r: 0 } }, 'Improvement', IMPROVEMENT_INFO[improvement].upgradedName, null,
    guide('cities', 'Improvements: resources and terrain'));
  for (const project of ['Gold', 'Science', 'Food', 'Grow'] as const) item({ kind: 'Project', project }, 'City project', '', null, guide('cities', 'Growth and production'));

  // The tree is hidden until its first Age.
  if (missionsOpen(view)) missionTree(faction)?.missions.forEach((m) => {
    const node = missionNode(view, view.me, m, s.orders[s.seat] ?? []), city = node.view?.city != null ? cityOf(view, node.view) : null;
    rows.push(topic(m.name, 'Mission · ' + ageName(m.age_name), 'deed', [`${m.vp} VP. Its city: ${city ?? (m.site.join('; ') || 'any city of yours')}`, ...node.words.mine,
      ...(m.held ? [keepWords(m, city, true)] : [])],
      () => openMissions({ slot: { chapter: m.chapter, route: m.route } })));
  });

  for (const terrain of Object.keys(TERRAIN_NAME) as Terrain[]) {
    const worked = nileYields(faction, terrainYieldsFor(faction, terrain));
    const yields = YIELD_KEYS.filter((k) => worked[k]).map((k) => `+${worked[k]} ${YIELD_LABEL[k]}`);
    const moves = viewerMoveCost(view, terrain), defence = defenseBonus(terrain);
    rows.push(topic(TERRAIN_NAME[terrain], 'Terrain', '', [
      yields.length ? 'A worked tile gives ' + yields.join(', ') : 'A worked tile gives nothing by itself',
      ...(moves === null ? [] : [`Costs ${moves} ${moves === 1 ? 'move' : 'moves'} to enter`]),
      ...(defence ? [`A unit defending here gets +${defence} strength`] : []),
    ], guide('combat', 'Sight and terrain')));
  }
  for (const perk of Object.keys(RULES.promotion.perks) as VeteranPerk[]) rows.push(topic(perkName(perk), 'Promotion', 'perk', [perkSummary(perk)], guide('combat', 'Veterans')));
  rows.push(topic('Siege', 'Combat', '', [siegeRule(industry)], guide('combat', 'Walls levels')));
  return rows;
}
