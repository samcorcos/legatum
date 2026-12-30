// @vitest-environment happy-dom
import { describe, expect, it, vi } from 'vitest';
import { itemSummary } from '../../data';
import { FixtureClient } from '../../test/fixtureEngine';
import { settlementScores, settlementSite } from '../../settlement';
import { advisorSuggestion, advisorWhy, type Suggestion } from '../advisorModel';
import { tileIndex } from '../../hex';
import { advisor_orders } from '../../wasm-pkg/legatum.js';
import type { Hex, Order } from '../../types';
import { adviceLines, adviceQuestion, framing, saysMore, settlerErrand } from './advice';
import { factsFor, requestFor, withoutNames } from './askClaude';
import { QUESTIONS, type AskContext } from './questions';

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
    expect(text).toMatch(/^This is the best spot for a city found so far.*\. The map rates it [a-z]+: /);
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
    expect(adviceLines(view, [], said)).toEqual([`Bring your Settler back to ${city.name}.`, 'A Settler can’t defend itself, so it is safer away from other units.']);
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
    expect(advisorWhy({ type: 'MoveUnit', unit: settler.id, to: city.pos }, view, undefined, settler)).toBe(`Bring your Settler back to ${city.name}.`);
  });
  it('is never claimed for a Settler sent to a ruin, or away from other units', async () => {
    const { view, settler, sites } = await opening(), ranked = new Set(sites.map((s) => JSON.stringify(s.pos)));
    const to = settlementScores(view, settler, []).find((s) => !ranked.has(JSON.stringify(s.pos)))!.pos;
    const why = (at: Hex) => advisorWhy({ type: 'MoveUnit', unit: settler.id, to: at }, view, undefined, settler);
    expect(why(to)).toMatch(/place for a city|room for a city/);
    const rival = { ...structuredClone(settler), id: 9999, owner: view.players.find((p) => p.team !== view.team)!.id, kind: 'Archer' as const, military: true };
    view.units.push(rival);
    expect(why(to)).toBe('A foreign military unit is near your Settler.');
    view.tiles[tileIndex(to, view.width, view.height)].ruin = true;
    expect(why(to)).toBe('Your Settler is heading to a ruin.');
  });
  it('asks about a retreat as a move, even onto one of the map’s top three', async () => {
    const { view, settler, city } = await opening();
    Object.assign(settler, { pos: { q: 14, r: 24 }, moves_left: 2, max_moves: 2, strength: 0, range: 0, ranged: 0 });
    const guard = { ...structuredClone(settler), id: 9999, owner: 255, kind: 'Spearman' as const, military: true, strength: 20, pos: { q: 14, r: 25 } };
    view.units = [settler, guard];
    const plan = JSON.parse(advisor_orders(JSON.stringify(view))) as Order[], move = plan.find((o) => 'unit' in o && o.unit === settler.id)!;
    expect(move.type).toMatch(/^MoveUnit/);
    // Past the alarm for Athens, which comes first.
    const skipped: string[] = [], next = () => advisorSuggestion({ view, orders: [], selection: { kind: 'unit', id: settler.id }, plan, humans: 1, touch: false }, ['welcome', 'report', 'howToWin'], skipped)!;
    while (next().id !== `unit:${settler.id}`) skipped.push(next().id);
    const said = next();
    expect(said.why).toBe('A foreign military unit is near your Settler.');
    expect(adviceQuestion(view, said)).toBe('Why move there?');
    expect(adviceLines(view, [], said)).toEqual(['A foreign military unit is near your Settler.', 'A Settler can’t defend itself, so it is safer away from other units.']);
    // Show me leads to where he is sent, not to the city sites.
    const answer = QUESTIONS.find((q) => q.id === 'advice')!.answer({ view, orders: [], errors: [], advice: said });
    expect(answer.show).toMatchObject({ label: 'Show me', ring: { kind: 'tile', hex: said.about && 'site' in said.about && said.about.site.pos } });
    expect(city.pos).toEqual({ q: 14, r: 26 });
  });
  it('is settled where it stands, whoever is close', async () => {
    const { view, settler } = await opening();
    view.units.push({ ...structuredClone(settler), id: 9999, owner: 255, kind: 'Spearman' as const, military: true });
    expect(settlerErrand(view, settler, settler.pos)).toBeNull();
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

it('judges a site as the map does when another Settler is bound for the best one', async () => {
  const { view, settler, sites } = await opening(), to = sites[1].pos;
  view.units.push({ ...structuredClone(settler), id: 9998, goto: sites[0].pos });
  const why = advisorWhy({ type: 'MoveUnit', unit: settler.id, to }, view, undefined, settler, undefined, []);
  const text = adviceLines(view, [], card({ site: { unit: settler.id, pos: to } })).join(' ');
  expect(why.includes('best spot')).toBe(!text.includes('marks another spot'));
});

it('keeps its question after the city is lost', async () => {
  const { view, city } = await opening(), said = card({ item: { kind: 'Unit', unit: 'Archer' }, city: city.id });
  const was = adviceQuestion(view, said);
  view.cities = [];
  expect(adviceQuestion(view, said)).toBe(was);
});

it('words Walls work as an upgrade or a repair', async () => {
  const { view, city } = await opening(), item = { kind: 'Building', building: 'UpgradeWalls' } as const;
  expect(adviceQuestion(view, card({ item, city: city.id }))).toBe(`Why upgrade Walls in ${city.name}?`);
  expect(adviceQuestion(view, card({ item, city: city.id, repair: true }))).toBe(`Why repair Walls in ${city.name}?`);
});

it('words a repair and growth as the card does, and outlasts the city', async () => {
  const { view, city } = await opening();
  const item = { kind: 'Improvement', improvement: 'Mine' } as never;
  expect(adviceQuestion(view, card({ item, city: city.id, repair: true }))).toBe(`Why repair Mine in ${city.name}?`);
  expect(adviceQuestion(view, card({ item: { kind: 'Project', project: 'Grow' }, city: city.id }))).toBe(`Why grow ${city.name}?`);
  expect(adviceQuestion(view, card({ item, city: 999 }))).toBe('Ask about this');
});

it('says each thing once, and keeps proper names', async () => {
  const { view, city } = await opening(), units = ['Archer', 'Infantry'] as const;
  for (const unit of units) {
    const item = { kind: 'Unit', unit } as const, why = `You have few units. ${unit}: ${itemSummary(item, 'Greece' as never)}`;
    const text = adviceLines(view, [], card({ item, city: city.id }, why)).join(' '), parts = text.split(/(?<=[.!?])\s+/);
    expect(new Set(parts).size, text).toBe(parts.length);
  }
});

it('sends no typed name in a question the bar wrote', async () => {
  const { view, city } = await opening();
  view.players[1].name = 'Zed';
  const c: AskContext = { view, orders: [], errors: [], city, advice: null };
  const sent = requestFor(c, 'why?', [{ question: 'Ally with Zed', answer: 'Zed is strong.', told: 'Player 2 is strong.', claude: false }]);
  expect(sent).toContain('Ally with Player 2');
  expect(sent).not.toContain('Zed');
});

it('takes players’ names out of what may be sent, whole names only', async () => {
  const { view } = await opening();
  view.players[0].name = 'Al (x)'; view.players[1].name = 'Bo';
  view.players[1].name = 'Al (x) Bo';
  expect(withoutNames('Al (x) Bo and Al (x).', view)).toBe('Player 2 and Player 1.');
  view.players[1].name = 'Bo';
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

it('points at the very site it recommends, with the Settle view on', async () => {
  const { view, settler, sites } = await opening(), jumpTo = vi.fn(), select = vi.fn();
  const show = QUESTIONS.find((q) => q.id === 'advice')!.answer({ view, orders: [], errors: [], advice: card({ site: { unit: settler.id, pos: sites[0].pos } }) }).show!;
  expect(show.ring).toEqual({ kind: 'tile', hex: sites[0].pos });
  show.go({ jumpTo, select } as never);
  expect(select).toHaveBeenCalledWith({ kind: 'unit', id: settler.id });
  expect(jumpTo).toHaveBeenCalledWith(sites[0].pos, true);
});
it('has more to say than the card, but for a routine step with one reason', () => {
  expect(saysMore(card())).toBe(false);
  expect(saysMore({ ...card(), detail: 'How it works.' })).toBe(true);
  expect(saysMore({ ...card(), tip: true })).toBe(true);
  expect(saysMore(card({ tech: 'Mathematics' }))).toBe(true);
});
it('aims the map between a city and the army named with it, level with the lowest, so the panel covers neither', () => {
  const at = { q: 5, r: 5 };
  expect(framing(card(), at)).toEqual(at);
  expect(framing({ ...card(), keepClear: [at, { q: 5, r: 7 }, { q: 4, r: 6 }, { q: 5, r: 12 }] }, at)).toEqual({ q: 4, r: 7 });
});
it('opens the place a control is in before pointing at it', async () => {
  const { view, city } = await opening(), set = vi.fn(), select = vi.fn();
  const showOf = (steps: Suggestion['steps'], about: Suggestion['about']) => QUESTIONS.find((q) => q.id === 'advice')!.answer({ view, orders: [], errors: [], advice: { ...card(about), steps, current: 0 } }).show;
  showOf([{ instruction: '', target: { kind: 'control', name: 'tech', value: 'Mathematics' } }], { tech: 'Mathematics' })!.go({ set } as never);
  expect(set).toHaveBeenCalledWith({ techOpen: true });
  showOf([{ instruction: '', target: { kind: 'control', name: 'build', value: 'x' } }], { item: { kind: 'Unit', unit: 'Archer' }, city: city.id })!.go({ select } as never);
  expect(select).toHaveBeenCalledWith({ kind: 'city', id: city.id }, true);
  expect(showOf([{ instruction: '', target: { kind: 'control', name: 'closeResearch' } }], undefined)).toBeUndefined();
});
