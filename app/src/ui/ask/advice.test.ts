// @vitest-environment happy-dom
import { describe, expect, it } from 'vitest';
import { FixtureClient } from '../../test/fixtureEngine';
import { settlementScores, settlementSite } from '../../settlement';
import { advisorWhy, type Suggestion } from '../advisorModel';
import type { Hex } from '../../types';
import { adviceLines, adviceQuestion } from './advice';
import { factsFor, withoutNames } from './askClaude';
import type { AskContext } from './questions';

const card = (about?: Suggestion['about'], why = 'This is a good place for a city.'): Suggestion => ({ id: 'x', title: 'Do this', why, steps: [], current: 0, about });
async function opening() {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('4545', 'Athens', 'India', 'Ada', 'Bo'));
  // A copy, so the engine reads the edited view and not the game it came from.
  const view = structuredClone(client.view(0));
  const settler = view.units.find((u) => u.owner === view.me)!;
  Object.assign(settler, { kind: 'Settler', military: false });
  return { view, settler, city: view.cities.find((c) => c.owner === view.me)!, sites: settlementScores(view, settler, []).filter((s) => s.rank !== null).sort((a, b) => a.rank! - b.rank!) };
}

describe('a city site', () => {
  it('says what the land gives and how the next best spot compares', async () => {
    const { view, settler, sites } = await opening();
    const said = card({ site: { unit: settler.id, pos: sites[0].pos } });
    expect(adviceQuestion(view, said)).toBe('Why settle here?');
    const text = adviceLines(view, [], said).join(' ');
    expect(text).toContain('The next best spot is');
    expect(text).not.toContain('marks another spot');
    expect(text).toContain('can change');
  });
  it('says so when the map marks another spot as best', async () => {
    const { view, settler, sites } = await opening();
    expect(adviceLines(view, [], card({ site: { unit: settler.id, pos: sites[1].pos } })).join(' ')).toContain('The map marks another spot as best');
  });
  it('never calls a place no city can stand a city site', async () => {
    const { view, settler, city } = await opening();
    expect(settlementSite(view, settler, city.pos, [])).toBeNull();
    const said = card({ site: { unit: settler.id, pos: city.pos } }, 'It is safer there.');
    expect(adviceQuestion(view, said)).toBe('Why move there?');
    expect(adviceLines(view, [], said)).toEqual(['It is safer there.']);
  });
  it('is only called a good place on the card when the map says so too', async () => {
    const { view: start, city } = await opening(), view = structuredClone(start), settler = view.units.find((u) => u.kind === 'Settler' && u.owner === view.me)!;
    // Enough of the map explored to hold rich land as well as poor.
    view.tiles.forEach((t, i) => { t.explored = true; t.terrain = i % view.width < view.width / 2 ? (i % 2 ? 'Grassland' : 'Hills') : 'Desert'; if (t.terrain === 'Grassland') t.resource = 'Wheat'; });
    const why = (to: Hex) => advisorWhy({ type: 'MoveUnit', unit: settler.id, to }, view, undefined, settler), seen = new Set<string>();
    for (const { pos, band, rank } of settlementScores(view, settler, [])) {
      const line = rank === 1 ? 'This is the best spot for a city found so far.' : band === 'Poor' || band === 'Fair' ? 'There is room for a city here.' : 'This is a good place for a city.';
      expect(why(pos), `${band} ${rank}`).toBe(line);
      seen.add(line);
    }
    expect([...seen].sort()).toHaveLength(3);
    expect(advisorWhy({ type: 'MoveUnit', unit: settler.id, to: city.pos }, view, undefined, settler)).toBe('No safe city site is in reach right now.');
  });
});

it('names the build and its city, and says what the thing does', async () => {
  const { view, city } = await opening();
  const said = card({ item: { kind: 'Unit', unit: 'Archer' }, city: city.id }, 'You have few units.');
  expect(adviceQuestion(view, said)).toBe(`Why build Archer in ${city.name}?`);
  const text = adviceLines(view, [], said);
  expect(text[0]).toBe('You have few units.');
  expect(text.length).toBeGreaterThan(1);
});

it('gives a building’s yield once', async () => {
  const { view, city } = await opening();
  const text = adviceLines(view, [], card({ item: { kind: 'Building', building: 'Granary' }, city: city.id }, `Granary adds 2 Food in ${city.name}.`)).join(' ');
  expect(text.match(/2 Food/g)).toHaveLength(1);
});

it('offers a tip as a subject, not as a “why”', async () => {
  expect(adviceQuestion((await opening()).view, card())).toBe('Ask about this');
});

it('takes players’ names out of what may be sent, whole names only', async () => {
  const { view } = await opening();
  view.players[0].name = 'Al (x)'; view.players[1].name = 'Bo';
  expect(withoutNames('Bo is near. Bologna is not. Al (x) agrees.', view)).toBe('Player 2 is near. Bologna is not. Player 1 agrees.');
});

it('never sends the Worker more than its 20 facts', async () => {
  const { view, city } = await opening();
  const c: AskContext = { view, orders: [], errors: [], city, advice: card({ item: { kind: 'Unit', unit: 'Archer' }, city: city.id }) };
  const facts = factsFor(c, 'Archer Granary Library Walls Barracks Settler Warrior', [{ question: 'a', answer: 'b', claude: false }]);
  expect(facts.length).toBeLessThanOrEqual(20);
  expect(facts.some((f) => f.id === 'advice')).toBe(false);
  expect(facts.at(-1)!.id).toBe('chat');
});
