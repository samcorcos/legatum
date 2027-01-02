import {
  ageName, BUILDING_KINDS, BUILDING_NAME, buildingRequires, FACTIONS, FACTION_INFO, IMPROVEMENT_INFO, IMPROVEMENT_KINDS, siegeRule, TECH_ERA, TERRAIN_NAME,
  RULES, UNIT_KINDS, UNIT_NAME, unitRequires, availableToPlayer, CONSCRIPT_EDGE, defenseBonus, eraName, eraWords, isConscript, isGreatWork, isNoGoldPlayer, itemDescription, itemName, itemSummary, moveCost, pluralUnit, resourceRevealedBy, techName, terrainYieldsFor, treeTechs, viewerMoveCost,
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
import { techInGame } from '../technologyHistory';
import type { State } from '../store';
import type { Faction, PlayerView, ProductionItem, SupplyKind, TechId, Terrain, UnitKind, VeteranPerk } from '../types';
import type { Destination } from './commandDestinations';
import type { GuideRulesContext } from './guideContext';
import { useGuide, type GuideSection } from './guideState';
import { benefitLine, techCardUnlocks } from './techCardUnlocks';
import { YIELD_KEYS, YIELD_LABEL } from './yieldKeys';

/** Their card's second line continues the first, so both are needed. */
const TWO_LINES = new Set<string>(['FertilizerWorks', 'HaberBoschPlant', 'MunitionsWorks', 'ChipFab']);
const sentence = (text: string) => /[.!?]$/.test(text) ? text : text + '.';

export interface RuleTopicsNav {
  guide(section: GuideSection, heading: string): () => void;
  supply?(kind: SupplyKind): () => void;
  tech?(id: TechId): () => void;
  item?(it: ProductionItem, people: Faction | undefined, requires: TechId | null, fallback: () => void): () => void;
}

/**
 * Game-independent rules topics shared by the in-game Command Bar and the Guide's search.
 * Works both with a live `PlayerView` (showing that empire's names, costs and known techs) and outside a game
 * (`ctx.inGame === false`, using default Industry rules and neutral standard names).
 */
export function ruleTopics(ctx: GuideRulesContext, nav: RuleTopicsNav): Destination[] {
  const { view, faction, industry, known, noGold } = ctx;
  const research = view?.research;
  const topic = (label: string, detail: string, aliases: string, text: string[], go: () => void): Destination =>
    ({ label, detail, aliases, text: text.map(sentence), topic: true, go });
  const researched = (id: TechId | null) => !research || (!!id && research.catalog.some((t) => t.tech === id));
  const rows: Destination[] = [];

  /** What a material is for comes before how it is made: that is what players ask. */
  const unitNames = (units: readonly UnitKind[]) => andList(units.map((unit) => ({ kind: 'Unit', unit }) as const)
    .filter((it) => !faction || availableToPlayer(faction, it, industry))
    .map((it) => pluralUnit(itemName(it, faction))));
  const usedBy = (units: readonly UnitKind[], material: SupplyKind) => {
    const amounts = [...new Set(units.map((u) => amountOf(unitCosts(u, industry), material)))].sort((a, b) => a - b);
    return `Each of these costs ${material}: ${amounts.map((n) => `${n} for ${unitNames(units.filter((u) => amountOf(unitCosts(u, industry), material) === n))}`).join('; ')}`;
  };
  const supplyGo = (kind: SupplyKind, fallbackSection: GuideSection, fallbackHeading: string) =>
    nav.supply?.(kind) ?? nav.guide(fallbackSection, fallbackHeading);

  if (industry) rows.push(
    topic('Steel', 'Industry good', 'forge foundry factory', [usedBy(STEEL_UNITS, 'Steel'), STEEL_RULE], supplyGo('Steel', 'cities', 'Steel, Munitions, Machines and Microchips')),
    topic('Munitions', 'Industry good', 'munitions works powder', [usedBy(MUNITIONS_UNITS, 'Munitions'), MUNITIONS_RULE], supplyGo('Munitions', 'cities', 'Steel, Munitions, Machines and Microchips')),
    topic('Machines', 'Industry good', 'machine factory', [usedBy(MACHINES_UNITS, 'Machines'), MACHINES_RULE], supplyGo('Machines', 'cities', 'Steel, Munitions, Machines and Microchips')),
    topic('Microchips', 'Industry good', 'chips microchip chip fab semiconductor', [usedBy(MICROCHIP_UNITS, 'Microchips'), MICROCHIPS_RULE], supplyGo('Microchips', 'cities', 'Steel, Munitions, Machines and Microchips')));

  for (const r of RESOURCES) {
    const direct = UNIT_KINDS.filter((u) => amountOf(unitCosts(u, industry), r as SupplyKind) > 0);
    const users = direct.length ? [usedBy(direct, r as SupplyKind)] : [];
    if (industry) users.push(...BUILDING_KINDS.filter((b) => amountOf(buildingIndustryCosts(b), r as SupplyKind) > 0)
      .map((b) => `A ${itemName({ kind: 'Building', building: b }, faction)} costs ${amountOf(buildingIndustryCosts(b), r as SupplyKind)} ${r}, once`));
    const revTech = resourceRevealedBy(r, industry);
    rows.push(topic(RESOURCE_INFO[r].name, isStrategic(r) ? 'Strategic resource' : 'Resource', 'deposit',
      [...users,
        ...resourceBenefitLines(r, known, faction, false, industry),
        ...(isStrategic(r) && !known.includes(revTech!) ? [revealHint(r, revTech)] : [])],
      isStrategic(r) ? supplyGo(r as SupplyKind, 'cities', 'Resources: strategic resources begin with Iron') : nav.guide('cities', 'Resources: strategic resources begin with Iron')));
  }

  for (const id of treeTechs(industry)) {
    const techLines = research && faction
      ? (() => {
          const unlocks = techCardUnlocks(research, id, faction, industry);
          const things = unlocks.filter((u) => u.kind !== 'Effect').map((u) => u.label);
          const needs = research.catalog.find((t) => t.tech === id)?.prerequisites ?? [];
          return [
            ...(things.length ? ['Unlocks ' + things.join(', ')] : []),
            ...unlocks.filter((u) => u.kind === 'Effect').map(benefitLine),
            ...(!researched(id) ? ['Your empire has no use for it, so you never research it'] : known.includes(id) ? ['You know it']
              : needs.length ? ['Needs ' + needs.map((t) => techName(t, industry)).join(', ')] : []),
          ];
        })()
      : [techInGame(id, faction, industry)];
    rows.push(topic(techName(id, industry), 'Technology · ' + eraWords(eraName(TECH_ERA[id])), 'tech research',
      techLines,
      nav.tech?.(id) ?? nav.guide('cities', 'Research with a purpose')));
  }

  // Each people's own version is a thing of its own to look up: the Granary, and Egypt's Royal Granary.
  const item = (it: ProductionItem, detail: string, aliases: string, requires: TechId | null, elsewhere: () => void) => {
    const mine = faction && availableToPlayer(faction, it, industry) ? itemName(it, faction) : null;
    const named = new Set<string>();
    const standard = it.kind === 'Unit' ? UNIT_NAME[it.unit] : it.kind === 'Building' ? BUILDING_NAME[it.building] : it.kind === 'Improvement' ? IMPROVEMENT_INFO[it.improvement].name : itemName(it, undefined);
    const peopleList: (Faction | undefined)[] = faction ? [...(mine ? [faction] : []), ...FACTIONS] : [undefined, ...FACTIONS];

    for (const people of peopleList) {
      if (people && !availableToPlayer(people, it, industry)) continue;
      if (!people && !FACTIONS.some((f) => availableToPlayer(f, it, industry) && itemName(it, f) === standard)) continue;
      const name = itemName(it, people);
      if (named.has(name)) continue;
      named.add(name);
      const own = faction ? name === mine : !people;
      const summary = itemSummary(it, people, industry, known);
      const full = itemDescription(it, people, industry);
      const supply = it.kind === 'Unit' ? unitSupplyLine(it.unit, industry, people, { canBuy: !noGold }) : null;
      const unitAliases = it.kind === 'Unit' ? `${standard} ${pluralUnit(name)} ${aliases}`.trim() : own ? `${standard} ${aliases}`.trim() : aliases;
      const go = nav.item ? nav.item(it, people, requires, elsewhere) : elsewhere;
      rows.push(topic(name, name === standard || !people ? detail : `${detail} · ${FACTION_INFO[people].name}`, unitAliases, [
        ...(isConscript(it, people) ? [upperFirst(CONSCRIPT_EDGE)] : []),
        ...(supply ? [supply] : []),
        // An improvement's description leaves out what it gives.
        ...(it.kind === 'Building' && TWO_LINES.has(it.building) ? [summary, full] : it.kind !== 'Improvement' ? [full] : people && improvementUseless(people, it.improvement) ? [`Gives you nothing: you have no ${people === 'Inca' ? 'Gold' : 'Production'}`] : [summary, full]),
        ...(name !== standard && !standard.startsWith('Upgrade') && !full.includes('eplaces') ? ['Replaces the ' + standard] : []),
        ...(faction && !own ? ["Your empire can't build it" + (mine ? `. It has the ${mine} instead` : '')] : researched(requires) && requires && !full.includes('Needs ' + techName(requires, industry)) ? ['Unlocked by ' + techName(requires, industry)] : []),
      ], go));
    }
  };
  for (const unit of UNIT_KINDS) {
    const it = { kind: 'Unit', unit } as const;
    item(it, 'Unit type', pluralUnit(itemName(it, faction)), unitRequires(unit, industry), nav.guide('combat', 'Three classes, one triangle'));
  }
  for (const building of BUILDING_KINDS) item({ kind: 'Building', building }, isGreatWork(building) ? 'World wonder' : 'Building',
    '', buildingRequires(building, industry), nav.guide('cities', 'Growth and production'));
  for (const improvement of IMPROVEMENT_KINDS) item({ kind: 'Improvement', improvement, tile: { q: 0, r: 0 } }, 'Improvement', IMPROVEMENT_INFO[improvement].upgradedName, null,
    nav.guide('cities', 'Improvements: resources and terrain'));
  for (const project of ['Gold', 'Science', 'Food', 'Grow'] as const) item({ kind: 'Project', project }, 'City project', '', null, nav.guide('cities', 'Growth and production'));

  for (const terrain of Object.keys(TERRAIN_NAME) as Terrain[]) {
    const worked = faction ? nileYields(faction, terrainYieldsFor(faction, terrain)) : terrainYieldsFor('India', terrain);
    const yields = YIELD_KEYS.filter((k) => worked[k]).map((k) => `+${worked[k]} ${YIELD_LABEL[k]}`);
    const moves = view ? viewerMoveCost(view, terrain) : moveCost(terrain);
    const defence = defenseBonus(terrain);
    rows.push(topic(TERRAIN_NAME[terrain], 'Terrain', '', [
      yields.length ? 'A worked tile gives ' + yields.join(', ') : 'A worked tile gives nothing by itself',
      ...(moves === null ? [] : [`Costs ${moves} ${moves === 1 ? 'move' : 'moves'} to enter`]),
      ...(defence ? [`A unit defending here gets +${defence} strength`] : []),
    ], nav.guide('combat', 'Sight and terrain')));
  }
  for (const perk of Object.keys(RULES.promotion.perks) as VeteranPerk[]) rows.push(topic(perkName(perk), 'Promotion', 'perk', [perkSummary(perk)], nav.guide('combat', 'Veterans')));
  rows.push(topic('Siege', 'Combat', '', [siegeRule(industry)], nav.guide('combat', 'Walls levels')));
  return rows;
}

/**
 * Every named thing in the rules, with what it is. The words are the ones its card shows, so nothing is written twice.
 * The Guide's own headings and rules are added by `guideIndex.tsx`.
 */
export function topics(s: State): Destination[] {
  const view: PlayerView | undefined = s.views?.[s.seat];
  const faction = view?.players.find((p) => p.id === view.me)?.faction;
  if (!view || !faction) return [];
  const { research } = view;
  const industry = isIndustryMode(view);
  const ctx: GuideRulesContext = {
    inGame: true,
    view,
    industry,
    faction,
    ruleSwitches: view.rule_experiments,
    known: research.known,
    unlocks: research.unlocks,
    noGold: isNoGoldPlayer(view),
  };
  const tech = (id: TechId) => () => s.set({ techOpen: true, techFocus: { tech: id } });
  const researched = (id: TechId | null) => !!id && research.catalog.some((t) => t.tech === id);
  const rows = ruleTopics(ctx, {
    guide: (section, heading) => () => useGuide.getState().show(section, heading),
    tech: (id) => (researched(id) ? tech(id) : () => s.set({ techOpen: true })),
    item: (it, people, requires, fallback) => {
      const own = people === faction && availableToPlayer(faction, it, industry);
      return own && researched(requires) && requires ? tech(requires) : fallback;
    },
  });

  // The tree is hidden until its first Age.
  if (missionsOpen(view)) missionTree(faction)?.missions.forEach((m) => {
    const node = missionNode(view, view.me, m, s.orders[s.seat] ?? []), city = node.view?.city != null ? cityOf(view, node.view) : null;
    rows.push({
      label: m.name,
      detail: 'Mission · ' + ageName(m.age_name),
      aliases: 'deed',
      text: [`${m.vp} VP. Its city: ${city ?? (m.site.join('; ') || 'any city of yours')}`, ...node.words.mine,
        ...(m.held ? [keepWords(m, city, true)] : [])].map(sentence),
      topic: true,
      go: () => openMissions({ slot: { chapter: m.chapter, route: m.route } }),
    });
  });

  return rows;
}
