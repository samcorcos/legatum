// @vitest-environment happy-dom
import { WONDERS, WONDER_INFO } from '../wonders';
import { perkName } from '../promotion';
import { beforeEach, expect, it } from 'vitest';
import { BUILDING_KINDS, FACTIONS, FACTION_INFO, RULES, IMPROVEMENT_KINDS, TECHS, TECH_NAME, TERRAIN_NAME, UNIT_KINDS, availableToPlayer, itemName } from '../data';
import { RESOURCES, RESOURCE_INFO } from '../resources';
import { useGame } from '../store';
import { citiesFixture } from '../test/citiesFixture';
import { viewFromFixture } from '../test/fixtureEngine';
import type { Faction, ProductionItem, VeteranPerk } from '../types';
import { destinations, searchDestinations, type Destination } from './commandDestinations';
import { GUIDE_ALIASES, guideTopics } from './guideIndex';
import { useGuide } from './guideState';

let rows: Destination[] = [];
const load = (industry = false, faction?: Faction, off: string[] = []) => {
  const seen = viewFromFixture(citiesFixture(), 0);
  const view = !faction ? seen : { ...seen, players: seen.players.map((p) => p.id === seen.me ? { ...p, faction } : p),
    rule_experiments: { ...seen.rule_experiments, faction_rules_off: off } } as typeof seen;
  useGame.setState({ ...useGame.getInitialState(), views: [industry ? { ...view, industry: {} as never } : view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
  rows = [...destinations(useGame.getState(), () => {}, () => {}), ...guideTopics()];
};
beforeEach(() => load());
const find = (query: string) => searchDestinations(rows, query);
/** The named thing is a row of its own, with an explanation. */
const explained = (name: string) => find(name).some((r) => r.label.toLowerCase() === name.toLowerCase() && r.text?.some((line) => line.length > 6));

it('finds and explains every named thing in the rules', () => {
  const items: ProductionItem[] = [
    ...UNIT_KINDS.map((unit) => ({ kind: 'Unit', unit }) as const),
    ...BUILDING_KINDS.map((building) => ({ kind: 'Building', building }) as const),
    ...IMPROVEMENT_KINDS.map((improvement) => ({ kind: 'Improvement', improvement, tile: { q: 0, r: 0 } }) as const),
  ];
  const names = [
    ...TECHS.map((t) => TECH_NAME[t]), ...RESOURCES.map((r) => RESOURCE_INFO[r].name), ...Object.values(TERRAIN_NAME),
    // Every people's own versions too, not only the viewer's.
    ...FACTIONS.flatMap((f) => items.filter((it) => availableToPlayer(f, it, false)).map((it) => itemName(it, f))),
    ...FACTIONS.map((f) => FACTION_INFO[f].name), ...WONDERS.map((w) => WONDER_INFO[w].name),
    ...(Object.keys(RULES.promotion.perks) as VeteranPerk[]).map(perkName),
  ];
  expect(names.filter((name) => !explained(name))).toEqual([]);
});

it('explains Steel: the technology, and with Industry the supply first', () => {
  expect(find('steel')[0]).toMatchObject({ label: 'Steel', detail: expect.stringContaining('Technology') });
  load(true);
  expect(find('steel')[0]).toMatchObject({ label: 'Steel', detail: 'Industry supply' });
  expect(find('steel')[0]!.text!.join(' ')).toContain('Factory');
});

it('opens Research at the technology', () => {
  find('steel')[0]!.go();
  expect(useGame.getState()).toMatchObject({ techOpen: true, techFocus: { tech: 'Steel' } });
});

it('finds a rule by a word in its text, and opens the Guide there', () => {
  const [hit] = find('helot');
  expect(hit!.text!.join(' ')).toMatch(/helot/);
  hit!.go();
  expect(useGuide.getState()).toMatchObject({ open: true, heading: hit!.label });
});

it('keeps things to look up out of the list until the player types', () => {
  expect(find('').some((r) => r.topic)).toBe(false);
});

it('answers a name typed as a question, and a word from the start only', () => {
  expect(find('What is steel?')[0]).toMatchObject({ label: 'Steel' });
  expect(find('how do I win')[0]!.label).toMatch(/^Winning/);
  expect(find('orders').some((r) => r.label === 'Borders')).toBe(false);
});

it('names Guide headings that exist', () => {
  const labels = new Set(guideTopics().map((r) => r.label));
  expect(Object.keys(GUIDE_ALIASES).filter((name) => !labels.has(name))).toEqual([]);
});

it('finds every Guide name typed as it is shown', () => {
  const shown = guideTopics();
  expect(shown.length).toBeGreaterThan(150);
  expect(shown.filter((r) => /[\p{L}\p{N}]/u.test(r.label) && !find(r.label).some((hit) => hit.label === r.label && hit.text?.[0])).map((r) => r.label)).toEqual([]);
  expect(find('Ctrl+K')[0]!.label).toContain('Ctrl+K');
});

it('goes to a place of that name first, as before', () => {
  const places = rows.filter((r) => !r.topic);
  for (const place of places) for (const query of [place.name ?? place.label, ...place.aliases.split(' ').filter(Boolean)])
    expect(find(query)[0]!.label, query).toBe(searchDestinations(places, query)[0]!.label);
});

it('gives terrain as the player’s own people work and cross it', () => {
  const hills = () => find('hills').find((r) => r.detail === 'Terrain')!.text!.join(' ');
  load(false, 'Egypt');
  expect(hills()).not.toContain('Production');
  load(false, 'Inca');
  expect(hills()).toContain('Costs 1 move ');
  load(false, 'Inca', ['inca_terrain_mobility']);
  expect(hills()).toContain('Costs 2 moves ');
});

it('explains another people’s own building, and says you can’t build it', () => {
  load(false, 'Switzerland');
  for (const [name, own] of [['Royal Granary', 'Granary'], ['Castrum', 'Alpine Redoubt'], ['Ruhr Foundry', 'Forge']] as const) {
    const [hit] = find(name);
    expect(hit).toMatchObject({ label: name, detail: expect.stringContaining('Building · ') });
    expect(hit!.text!.at(-1)).toBe(`Your empire can't build it. It has the ${own} instead.`);
  }
});
