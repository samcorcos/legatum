// @vitest-environment happy-dom
import { WONDERS, WONDER_INFO } from '../wonders';
import { perkName } from '../promotion';
import { beforeEach, expect, it } from 'vitest';
import { BUILDING_KINDS, FACTIONS, FACTION_INFO, RULES, IMPROVEMENT_KINDS, TECHS, TECH_NAME, TERRAIN_NAME, UNIT_KINDS, availableToPlayer, itemName } from '../data';
import { RESOURCES, RESOURCE_INFO } from '../resources';
import { useGame } from '../store';
import { citiesFixture } from '../test/citiesFixture';
import { viewFromFixture } from '../test/fixtureEngine';
import type { ProductionItem, VeteranPerk } from '../types';
import { destinations, searchDestinations, type Destination } from './commandDestinations';
import { GUIDE_ALIASES, guideTopics } from './guideIndex';
import { useGuide } from './guideState';

let rows: Destination[] = [];
const load = (industry = false) => {
  const view = viewFromFixture(citiesFixture(), 0);
  useGame.setState({ ...useGame.getInitialState(), views: [industry ? { ...view, industry: {} as never } : view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
  rows = [...destinations(useGame.getState(), () => {}, () => {}), ...guideTopics()];
};
beforeEach(() => load());
const find = (query: string) => searchDestinations(rows, query);
/** The named thing is a row of its own, with an explanation. */
const explained = (name: string) => find(name).some((r) => r.label.toLowerCase() === name.toLowerCase() && r.text?.some((line) => line.length > 6));

it('finds and explains every named thing in the rules', () => {
  const view = useGame.getState().views![0]!;
  const faction = view.players.find((p) => p.id === view.me)!.faction;
  const items: ProductionItem[] = [
    ...UNIT_KINDS.map((unit) => ({ kind: 'Unit', unit }) as const),
    ...BUILDING_KINDS.map((building) => ({ kind: 'Building', building }) as const),
    ...IMPROVEMENT_KINDS.map((improvement) => ({ kind: 'Improvement', improvement, tile: { q: 0, r: 0 } }) as const),
  ];
  const names = [
    ...TECHS.map((t) => TECH_NAME[t]), ...RESOURCES.map((r) => RESOURCE_INFO[r].name), ...Object.values(TERRAIN_NAME),
    ...items.filter((it) => availableToPlayer(faction, it, false)).map((it) => itemName(it, faction)),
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
