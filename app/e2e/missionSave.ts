// A missions game (Mission trees, #3430) made from a checked-in late save: the human's people
// changed, and some missions already begun or done. The game's JSON holds u64 words a JavaScript number would round, so
// its text is edited in place and never re-serialized.
import type { Page } from '@playwright/test';
import { readSaveFile, seedSave, type SeedStorageOptions } from './autosave';

export interface MissionTargetRecord { city: number; name: string; owner: number; own?: true; taken?: number; captor?: number; ringed?: true; done?: true }
export interface MissionRecord { city: number; city_name: string; started: number; base_population: number; base_gold?: number; active?: true; auto?: true; done?: number; scoring?: true; counts: number[]; targets?: MissionTargetRecord[] }
/** `Slot::key`: chapter 1 to 8, route 1 or 2. */
export const key = (chapter: number, route: number) => (chapter - 1) * 2 + route;
export const active = (city: number, city_name: string, base_population: number, counts: number[]): MissionRecord => ({ city, city_name, started: 195, base_population, active: true, auto: true, counts });
const done = (city: number, city_name: string, scoring = true): MissionRecord => ({ city, city_name, started: 60, base_population: 2, done: 90, ...(scoring ? { scoring: true as const } : {}), counts: [0, 0, 0] });

/** A late game with missions scored, lost, under way, open and locked at once. */
export const LATE: Record<number, MissionRecord> = {
  [key(1, 1)]: done(14, 'Biel'), [key(1, 2)]: done(31, 'Zürich'), [key(2, 1)]: done(28, 'Bern'),
  [key(2, 2)]: active(35, 'Basel', 2, [0, 0, 1]), [key(3, 1)]: done(28, 'Bern'), [key(4, 1)]: done(99, 'Tver', false),
};
/** India (an empire the human has met in this save) with two missions of its own. */
export const RIVAL: Record<number, MissionRecord> = { [key(1, 1)]: done(2, 'Delhi'), [key(2, 1)]: active(2, 'Delhi', 3, [0, 0, 0]) };

/** The save's text with these missions given to `seat`, and the World Age that opens them. */
export function withMissions(game: string, seat: number, missions: Record<number, MissionRecord>, worldAge: number): string {
  // The setup lists the players too, and comes first in some saves.
  const setup = game.indexOf('"setup":{'), end = setup + 8 + objectAt(game, setup + 8).length, first = game.indexOf('"players":[{');
  let at = (first > setup && first < end ? game.indexOf('"players":[{', end) : first) + '"players":['.length;
  for (let i = 0; i < seat; i++) at += objectAt(game, at).length + 1;
  return `${game.slice(0, at)}{"missions":${JSON.stringify(missions)},${game.slice(at + 1)}`.replace(/"world_age":\d+/, `"world_age":${worldAge}`);
}

/** The text of one `{...}` that opens at `from`, by its braces (strings hold none in a save). */
export const objectAt = (text: string, from: number) => { let depth = 0, i = from; do { if (text[i] === '{') depth++; else if (text[i] === '}') depth--; i++; } while (depth); return text.slice(from, i); };

/** The text of `"name":[...]` in `text`, with its items changed. They hold no u64 word. */
const editList = (text: string, name: string, edit: (items: (Record<string, unknown> | null)[]) => void): string => {
  const from = text.indexOf(`"${name}":[`) + name.length + 3;
  let depth = 0, i = from;
  do { if (text[i] === '[') depth++; else if (text[i] === ']') depth--; i++; } while (depth);
  const items = JSON.parse(text.slice(from, i)) as (Record<string, unknown> | null)[];
  edit(items);
  return text.slice(0, from) + JSON.stringify(items) + text.slice(i);
};
/** The Mongols' deposits: a Coal and an Iron tile. */
const MONGOL_DEPOSITS = [830, 1116];

export function missionSave({ faction = 'Russia', deals = false, missions = LATE, rival = RIVAL, stock = true }: { stock?: boolean; faction?: string; deals?: boolean; missions?: Record<number, MissionRecord>; rival?: Record<number, MissionRecord> } = {}): string {
  const file = JSON.parse(readSaveFile('p892-race-panel-t203.current.legatum.gz')) as { game: string };
  let game = file.game;
  const setup = game.indexOf('"setup":{');
  game = `${game.slice(0, setup)}"setup":{"deals":${deals},${game.slice(setup + 9).replace('"faction":"Switzerland"', `"faction":"${faction}"`)}`;
  // The only road goes to the Mongols. Put them at Peace so Trade is available in the deals fixture.
  if (deals) {
    const start = game.indexOf('{"a":0,"b":6,');
    if (start < 0) throw new Error('Expected the Mongol relation in the late save');
    const relation = objectAt(game, start);
    game = game.replace(relation, JSON.stringify({ ...JSON.parse(relation), state: 'Peace', declarers: [], war_id: null }));
  }
  if (!stock) game = editList(game, 'tiles', (tiles) => { for (const n of MONGOL_DEPOSITS) tiles[n]!.improved = true; });
  // The empires, in seat order: yours is the first, India the third.
  let at = game.indexOf('"players":[{') + '"players":['.length;
  for (let seat = 0; seat < 3; seat++) {
    const text = objectAt(game, at);
    // Without stock you lack a resource, and have seen a rival's Mines that could pay it.
    const player = seat === 0 && !stock ? editList(text.replace(/"stock":\{[^}]*\}/, '"stock":{}'), 'tile_memory', (tiles) => { for (const n of MONGOL_DEPOSITS) tiles[n] = { ...tiles[n], improved: true }; }) : text;
    const mine = seat === 0 ? missions : seat === 2 ? rival : null;
    const next = mine ? `{"missions":${JSON.stringify(mine)},${(seat === 0 ? player.replace('"faction":"Switzerland"', `"faction":"${faction}"`) : player).slice(1)}` : player;
    game = game.slice(0, at) + next + game.slice(at + text.length);
    at += next.length + 1;
  }
  return JSON.stringify({ ...file, game });
}

export async function openMissionGame(page: Page, save: Parameters<typeof missionSave>[0] = {}, url = '/?client=wasm', options?: SeedStorageOptions) {
  await seedSave(page, missionSave(save), options);
  await page.goto(url);
  const go = page.getByRole('button', { name: /^Continue/ }).first();
  await go.click();
  await page.waitForFunction(() => !!(window as unknown as { legatum?: { getState(): { views: unknown[] | null } } }).legatum?.getState().views && !document.querySelector('.loading-screen'), undefined, { timeout: 60_000 });
  // The save opens on a unit's promotion: put it off, so the map is free.
  await page.keyboard.press('Escape');
}
