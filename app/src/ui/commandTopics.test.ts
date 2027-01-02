// @vitest-environment happy-dom
import { WONDERS, WONDER_INFO } from '../wonders';
import { perkName } from '../promotion';
import { beforeEach, expect, it } from 'vitest';
import { BUILDING_KINDS, FACTIONS, FACTION_INFO, RULES, IMPROVEMENT_KINDS, TECHS, TECH_NAME, TERRAIN_NAME, UNIT_KINDS, availableToPlayer, itemName, treeTechs } from '../data';
import { RESOURCES, RESOURCE_INFO } from '../resources';
import { useGame } from '../store';
import { citiesFixture } from '../test/citiesFixture';
import { viewFromFixture } from '../test/fixtureEngine';
import type { Faction, Order, ProductionItem, VeteranPerk } from '../types';
import { asksWhatIs, destinations, searchDestinations, type Destination } from './commandDestinations';
import { CHAPTERS, ROUTES, missionTree } from '../missions/catalog';
import { useMissionsUi } from '../missions/state';
import { GUIDE_ALIASES, guideTopics } from './guideIndex';
import { useGuide } from './guideState';

let rows: Destination[] = [];
const load = (industry = false, faction?: Faction, off: string[] = []) => {
  const seen = viewFromFixture(citiesFixture(), 0);
  const view = !faction ? seen : { ...seen, players: seen.players.map((p) => p.id === seen.me ? { ...p, faction } : p),
    rule_experiments: { ...seen.rule_experiments, faction_rules_off: off } } as typeof seen;
  useGame.setState({ ...useGame.getInitialState(), screen: 'game', views: [industry ? { ...view, industry: {} as never } : view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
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

it('lists only the technologies of this game’s own tree', () => {
  const listed = () => new Set(rows.filter((r) => r.detail?.startsWith('Technology · ')).map((r) => r.label)).size;
  load();
  expect(listed()).toBe(TECHS.length);
  load(true);
  expect(listed()).toBe(treeTechs(true).length);
});

it('explains Steel: the technology, and with Industry the material first', () => {
  expect(find('steel')[0]).toMatchObject({ label: 'Steel', detail: expect.stringContaining('Technology') });
  load(true);
  expect(find('steel')[0]).toMatchObject({ label: 'Steel', detail: 'Industry good' });
  expect(find('steel')[0]!.text!.join(' ')).toContain('Each turn it turns 2 Iron and 1 Coal into 3 Steel.');
});

it('finds a history article, with what the thing does in the game', () => {
  load(true);
  expect(rows.some((r) => r.label === 'In the game')).toBe(false);
  expect(rows.some((r) => r.label === 'Read more')).toBe(false);
  const steel = rows.find((r) => r.label === 'History of Steel')!;
  expect(steel.body?.join(' ')).toContain('A Forge costs');
  steel.go();
  expect(useGuide.getState()).toMatchObject({ section: 'history', heading: 'History of Steel' });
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

it('answers what a material is for, however it is asked', () => {
  load(true);
  for (const query of ['what are munitions for', 'What are munitions used for?', 'what do munitions do', 'why do I need munitions', 'how do I get munitions', 'what is munitions good for ?']) {
    expect(find(query)[0], query).toMatchObject({ label: 'Munitions', detail: 'Industry good' });
    expect(find(query)[0]!.text![0], query).toMatch(/^Each of these costs Munitions: 10 for Musketmen and Arquebusiers; 20 for Riflemen, .*; 30 for Infantry, .*Stealth Bombers\.$/);
  }
  const works = find('what are munitions works for')[0]!;
  expect(works.label).toBe('Munitions Works');
  expect(works.text!.join(' ')).toMatch(/Turns 2 Niter and 1 Iron into 3 Munitions each turn.*Unlocked by Gunpowder/);
  expect(find('what are riflemen for')[0]!.label).toBe('Rifleman');
  // The thing itself comes before Claude's row, unlike a question that only shares its word.
  expect(asksWhatIs('What are munitions for?', find('munitions')[0])).toBe(true);
  expect(asksWhatIs('how do I get munitions', find('munitions')[0])).toBe(false);
});

it('explains what the unit needs before opening Research', () => {
  const says = (name: string) => find(name)[0]!.text!.join(' ');
  expect(says('Tank')).toContain('Costs 10 Oil');
  expect(says('which units use Oil?')).toContain('Tanks');
  load(true);
  expect(says('Tank')).toMatch(/Costs 30 Machines · 10 Oil.*working Factory/);
  expect(says('Bomber')).toMatch(/30 Machines · 30 Munitions · 10 Oil.*working Factory/);
  expect(says('what units need Munitions?')).toMatch(/Bombers.*Jet Bombers.*Stealth Bombers/);
  expect(says('Rifleman')).toMatch(/Costs 20 Munitions\./);
  expect(says('Stealth Fighter')).toMatch(/Costs 30 Microchips · 10 Oil\./);
  expect(says('Rocket Artillery')).toMatch(/Costs 30 Microchips · 30 Munitions/);
  expect(says('what units need Microchips?')).toMatch(/Rocket Artillery.*Jet Fighters.*Stealth Bombers/);
  expect(says('what units need chips?')).toBe(says('what units need Microchips?'));
  expect(says('Chip Fab')).toContain('Turns 2 Silicon and 1 Machines into 3 Microchips each turn');
  expect(says('Spearman')).not.toContain('Costs 10');
  expect(says('which units use Oil?')).toMatch(/Each of these costs Oil: 10 for Tanks/);
  expect(says('what units need Niter?')).toContain('A Munitions Works costs 40 Niter, once.');
  load(true, 'Germany');
  expect(says('Knight')).toMatch(/Costs 10 Steel\./);
  expect(says('which units need Iron?')).toContain('A Ruhr Foundry costs 40 Iron, once.');
  load(true, 'Inca');
  expect(says('Tank')).toContain('Build in a city with a working Factory');
  load(true, 'Inca', ['inca_mita']);
  expect(says('Tank')).toContain('Build or buy in a city with a working Factory');
});

it('matches a question about users only to the named supply', () => {
  load(true);
  for (const q of ['what units need munitions', 'Which units use Munitions?', 'what units require munitions?', 'what units need munitions.', 'which units use the munitions?']) {
    expect(find(q)[0]?.label).toBe('Munitions');
    expect(asksWhatIs(q, find(q)[0])).toBe(true);
  }
  expect(asksWhatIs('what units need Munitions Works?', find('Munitions Works')[0])).toBe(false);
  expect(asksWhatIs('what units need Steel?', find('Steel')[0])).toBe(true);
  load();
  expect(asksWhatIs('what units need Steel?', find('Steel')[0])).toBe(false);
});

it('names Guide headings that exist', () => {
  const labels = new Set(guideTopics().map((r) => r.label));
  expect(Object.keys(GUIDE_ALIASES).filter((name) => !labels.has(name))).toEqual([]);
});

it('finds every Guide name typed as it is shown', () => {
  const shown = guideTopics();
  expect(shown.length).toBeGreaterThan(150);
  expect(shown.filter((r) => !find(r.label).some((hit) => hit.label === r.label && hit.text?.[0])).map((r) => r.label)).toEqual([]);
  expect(find('?')[0]!.label).toBe('?');
  expect(find('Ctrl+K')[0]!.label).toContain('Ctrl+K');
});

it('goes to a place of that name first, as before', () => {
  const places = rows.filter((r) => !r.topic);
  const names = places.flatMap((place) => [place.name ?? place.label, ...place.aliases.split(' ').filter(Boolean)]);
  for (const query of names) expect(find(query)[0], query).toBe(searchDestinations(places, query)[0]);
  // Typed part way, a place still leads unless what is typed is something's whole name.
  for (const query of names.flatMap((name) => [3, 4, 5, 6].filter((n) => n < name.length).map((n) => name.slice(0, n)))) {
    const [hit] = find(query), [place] = searchDestinations(places, query);
    if (hit !== place) expect(hit!.label.toLowerCase(), query).toMatch(new RegExp(`(^|\\W)${query.trim().toLowerCase().replace(/[^a-z ]/g, '.')}`));
  }
  expect(find('scou')[0]!.topic).toBeFalsy();
});

it('gives terrain as the player’s own people work and cross it', () => {
  const hills = () => find('hills').find((r) => r.detail === 'Terrain')!.text!.join(' ');
  load(false, 'Egypt');
  expect(hills()).not.toContain('Production');
  for (const name of ['Quarry', 'Lumber Mill']) expect(find(name)[0]!.text!.join(' ')).toContain('you have no Production');
  expect(find('Mine').find((r) => r.label === 'Mine')!.text!.join(' ')).toContain('Gold on Copper');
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

it('finds each of your missions once the Classical Age opens them, and opens it', () => {
  const view = useGame.getState().views![0]!;
  const enter = (era: number) => {
    useGame.setState({ views: [{ ...view, world_age: era }] });
    rows = [...destinations(useGame.getState(), () => {}, () => {}), ...guideTopics()];
  };
  enter(1);
  expect(rows.filter((r) => r.detail.startsWith('Mission · '))).toEqual([]);
  enter(2);
  const missions = missionTree(view.players.find((p) => p.id === view.me)!.faction)!.missions;
  expect(missions.length).toBe(CHAPTERS.length * ROUTES.length);
  for (const m of missions) {
    const hit = find(m.name).find((r) => r.detail.startsWith('Mission'))!;
    expect(hit.text!.join(' '), m.name).toContain(m.deeds[0]);
    expect(hit.text!.join(' ').includes('Scores only while you hold the city.'), m.name).toBe(m.held);
    hit.go();
    expect(useMissionsUi.getState().slot).toEqual({ chapter: m.chapter, route: m.route });
  }
});

it('names the city of a mission under way, and the new one once you order a move', () => {
  const seen = useGame.getState().views![0]!, faction = seen.players.find((p) => p.id === seen.me)!.faction;
  const m = missionTree(faction)!.missions.find((x) => x.held && x.deeds.some((d) => /\bthe city\b/.test(d)))!;
  const text = (status: string, orders: Order[] = []) => {
    const at = status === 'active' ? { city: 999, city_name: 'Maragheh' } : {};
    useGame.setState({ orders: [orders], views: [{ ...seen, world_age: 8, missions: [{ player: seen.me, chapter: m.chapter, route: m.route, status, deeds: [], cities: [], ...at }] } as never] });
    rows = destinations(useGame.getState(), () => {}, () => {});
    return find(m.name).find((r) => r.detail.startsWith('Mission'))!.text!.join(' ');
  };
  expect(text('available')).toContain('Scores only while you hold the city.');
  expect(text('active')).toContain('Scores only while you hold Maragheh.');
  expect(text('active')).not.toMatch(/\bthe city\b/);
  const home = seen.cities.find((c) => c.owner === seen.me)!;
  const moved = text('active', [{ type: 'PursueMission', chapter: m.chapter, route: m.route, city: home.id }]);
  expect(moved).toContain(`Scores only while you hold ${home.name}.`);
  expect(moved).not.toContain('Maragheh');
});

it('answers the words players bring from other games', () => {
  for (const [word, label] of [['religion', 'Coming from other 4X games'], ['Happiness', 'Coming from other 4X games'], ['spies', 'Coming from other 4X games'],
    ['district', 'Coming from other 4X games'], ['plane', 'Aircraft (Machine Age on)'], ['debt', 'Bankruptcy'], ['bankruptcy', 'Bankruptcy'], ['difficulty', 'AI level']] as const) {
    expect(find(word)[0]?.label, word).toBe(label);
  }
  // What is shown answers the question, not only the heading.
  for (const word of ['debt', 'deficit', 'bankrupt', 'bankruptcy']) expect(find(word)[0]!.text!.join(' '), word).toContain('military unit disbands');
  expect(find('difficulty')[0]!.text!.join(' ')).toContain('AI and barbarian units lose');
  expect(find('religion')[0]!.text!.join(' ')).toContain('no religion');
  find('bankruptcy')[0]!.go();
  expect(useGuide.getState()).toMatchObject({ section: 'cities', heading: 'Bankruptcy' });
});

it('says all of what an Industry building does, and what aircraft need', () => {
  load(true);
  expect(find('Fertilizer Works')[0]!.text!.join(' ')).toMatch(/\+2 Food per working Farm/);
  for (const name of ['Haber–Bosch Plant', 'Haber Bosch', 'Bosch']) expect(find(name)[0], name).toMatchObject({ label: 'Haber–Bosch Plant' });
  expect(find('Bosch')[0]!.text!.join(' ')).toMatch(/Turns 2 Coal and 1 Iron into 3 Niter each turn\. The city makes no Steel.*sends no Production by road/);
  for (const industry of [false, true]) {
    load(industry);
    const stealth = rows.flatMap((r) => r.body ?? []).find((p) => p.includes('Jet Bombers to Stealth Bombers'))!;
    expect(stealth).toContain(industry ? 'Neither upgrade costs more resources than you have already paid' : '10 Silicon instead of Oil');
  }
});

it('never shows an empty explanation', () => {
  for (const industry of [false, true]) {
    load(industry);
    for (const r of rows) if (r.topic) expect(r.text?.join(' '), r.label).toMatch(/\p{L}{2}/u);
  }
});

it('says what uses each resource in this game, Industry or not', () => {
  const told = (query: string) => find(query).flatMap((r) => r.text ?? []).join(' ');
  expect(told('niter banks')).toContain('Cuirassiers and Banks');
  expect(told('oil howitzers')).toContain('Machine Age · Oil · Trench Infantry, Howitzers');
  load(true);
  expect(told('niter banks')).not.toContain('Cuirassiers and Banks');
  expect(told('munitions')).toContain('Munitions Works');
  expect(told('steam power')).toContain('Iron and Coal Mines give 1 more a turn');
  const fusion = () => find('fusion power')[0]!.text!.join(' ');
  expect(fusion()).not.toMatch(/Coal|Oil|Stock Exchanges|Labs/);
  load();
  expect(fusion()).toContain('Factories, Stock Exchanges and Labs need no Coal or Oil');
});

it('finds the Keshig by name even when playing a different people', () => {
  load(true, 'Germany');
  const article = find('Keshig').find((row) => row.label === 'History of the Keshig');
  expect(article).toBeDefined();
  article!.go();
  expect(useGuide.getState()).toMatchObject({ section: 'history', heading: 'History of the Keshig' });
});
