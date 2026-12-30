import {
  ageName, BUILDING_KINDS, BUILDING_NAME, buildingRequires, FACTIONS, FACTION_INFO, IMPROVEMENT_INFO, IMPROVEMENT_KINDS, siegeRule, TECH_ERA, TERRAIN_NAME,
  RULES, UNIT_KINDS, UNIT_NAME, unitRequires, availableToPlayer, defenseBonus, eraName, eraWords, isGreatWork, isNoGoldPlayer, itemDescription, itemName, itemSummary, pluralUnit, resourceRevealedBy, techName, terrainYieldsFor, treeTechs, viewerMoveCost,
} from '../data';
import { INDUSTRY_UNITS_BY_ERA, MACHINES_UNITS, MICROCHIP_UNITS, MUNITIONS_UNITS, STEEL_UNITS, isIndustryMode } from '../industry';
import { perkName, perkSummary } from '../promotion';
import { COST } from '../stockpile';
import { MACHINES_RULE, MICROCHIPS_RULE, MUNITIONS_RULE, RESOURCES, STEEL_RULE, RESOURCE_INFO, improvementUseless, isStrategic, nileYields, resourceBenefitLines, revealHint, unitSupplyKinds, unitSupplyLine, unitUsesResourceIn } from '../resources';
import { missionTree } from '../missions/catalog';
import { missionsOpen } from '../missions/model';
import { openMissions } from '../missions/state';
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
  const usedBy = (units: readonly UnitKind[], material: SupplyKind) => `Your ${unitNames(units)} each cost ${COST} ${material}`;
  if (industry) rows.push(
    topic('Steel', 'Industry material', 'forge foundry factory', [usedBy(STEEL_UNITS, 'Steel'), STEEL_RULE, MACHINES_RULE], guide('cities', 'Steel, Munitions, Machines and Microchips')),
    topic('Munitions', 'Industry material', 'munitions works powder', [usedBy(MUNITIONS_UNITS, 'Munitions'), MUNITIONS_RULE], guide('cities', 'Steel, Munitions, Machines and Microchips')),
    topic('Machines', 'Industry material', 'machine factory', [usedBy(MACHINES_UNITS, 'Machines'), MACHINES_RULE, MICROCHIPS_RULE], guide('cities', 'Steel, Munitions, Machines and Microchips')),
    topic('Microchips', 'Industry material', 'chips microchip chip fab semiconductor', [usedBy(MICROCHIP_UNITS, 'Microchips'), MICROCHIPS_RULE, MACHINES_RULE], guide('cities', 'Steel, Munitions, Machines and Microchips')));

  for (const r of RESOURCES) {
    const direct = UNIT_KINDS.filter((u) => unitSupplyKinds(u, industry).includes(r as SupplyKind));
    const indirect = industry ? INDUSTRY_UNITS_BY_ERA.filter((u) => unitUsesResourceIn(u, r, industry) && !direct.includes(u)) : [];
    const users = direct.length ? [usedBy(direct, r)] : [];
    if (indirect.length) users.push(`Your ${unitNames(indirect)} use ${r === 'Oil' ? 'Machines' : 'Munitions'} made with ${RESOURCE_INFO[r].name}`);
    if (industry && (r === 'Silicon' || r === 'Oil' || r === 'Iron')) {
      users.push(`Your ${unitNames(MICROCHIP_UNITS)} need Microchips`, MICROCHIPS_RULE);
    }
    // Forges use the Iron, so no unit names it: its Steel and Machines do.
    if (industry && r === 'Iron') users.push(
      `Iron makes Steel for your ${unitNames(STEEL_UNITS)}`,
      `Steel also goes into Machines for your ${unitNames(MACHINES_UNITS)}`);
    rows.push(topic(RESOURCE_INFO[r].name, isStrategic(r) ? 'Strategic resource' : 'Resource', 'deposit',
      [...users,
        ...resourceBenefitLines(r, research.known, faction, false, undefined, industry),
        ...(isStrategic(r) && !research.known.includes(resourceRevealedBy(r, industry)!) ? [revealHint(r, resourceRevealedBy(r, industry))] : [])],
      guide('cities', 'Resources: strategic resources begin with Iron')));
  }

  for (const id of treeTechs(industry)) {
    const unlocks = techCardUnlocks(research, id, faction, industry).filter((u) => !u.locked);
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
      const supply = it.kind === 'Unit' ? unitSupplyLine(it.unit, people, industry, { canBuy: !isNoGoldPlayer(view) }) : null;
      rows.push(topic(name, name === standard ? detail : `${detail} · ${FACTION_INFO[people].name}`, own ? `${standard} ${aliases}` : '', [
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
  if (missionsOpen(view)) missionTree(faction)?.missions.forEach((m) => rows.push(
    topic(m.name, 'Mission · ' + ageName(m.age_name), 'deed', [`${m.vp} VP. Its city: ${m.site.join('; ') || 'any city of yours'}`, ...m.deeds,
      ...(m.held ? ['Scores only while you hold the city'] : [])],
      () => openMissions({ slot: { chapter: m.chapter, route: m.route } }))));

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
