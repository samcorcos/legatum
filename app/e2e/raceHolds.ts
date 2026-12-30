// The turn-203 save (lateRaceSave.ts) with rivals at or near 10 VP, staged as a game could have got there: every mission
// this World Age (6) opens, done in a city its empire held then, at most two at a time and each after one of the Age
// before, with the buildings, wonders and great deeds they leave behind. The engine scores it, coalition pact included.
// `src/missions/raceHolds.wasm.test.ts` checks the history against the engine.
import type { Page } from '@playwright/test';
import { openSave, readSaveFile } from './autosave';
import { key, objectAt, withMissions, type MissionRecord } from './missionSave';

/** Seats in this save: the Celts are at Peace with the player and not met, the Mongols and Sparta are at War with them. */
export const RACERS = { celts: 5, mongols: 6, sparta: 7 } as const;
export const TURN = 203;

/** `end` 0: done on the turn the hold began. `counts`: each deed's count that day, 0 for one the map itself shows, and
 *  `taken`: cities captured for it. The engine clears both when a mission is done, so only the test uses them. */
type Done = [chapter: number, route: number, city: number, name: string, started: number, end: number, counts: number[], taken?: number[]];
export const HISTORY: Record<number, readonly Done[]> = {
  [RACERS.celts]: [
    [1, 1, 5, 'Tara', 60, 75, [1, 3]], [1, 2, 11, 'Emain Macha', 60, 78, [0, 140, 2]],
    [2, 1, 11, 'Emain Macha', 80, 95, [1, 7]], [2, 2, 19, 'Alesia', 80, 100, [0, 7, 2]],
    [3, 1, 5, 'Tara', 101, 120, [0, 3]], [3, 2, 26, 'Bibracte', 101, 125, [0, 0, 2]],
    [4, 1, 11, 'Emain Macha', 126, 150, [0, 2]], [4, 2, 26, 'Bibracte', 126, 150, [0, 420]],
    [5, 1, 19, 'Alesia', 180, 194, [0, 3, 7]], [5, 2, 5, 'Tara', 180, 0, [3, 2]],
  ],
  [RACERS.mongols]: [
    [1, 1, 16, 'Khanbaliq', 60, 72, [5, 2]], [1, 2, 6, 'Sarai', 60, 75, [0, 80, 2]],
    [2, 1, 16, 'Khanbaliq', 80, 92, [0, 0, 6]], [2, 2, 6, 'Sarai', 80, 152, [1, 7], [24]],
    [3, 1, 17, 'Shangdu', 121, 150, [0, 0]], [3, 2, 16, 'Khanbaliq', 93, 120, [0, 0, 350]],
    [4, 1, 20, 'Almaliq', 153, 168, [0, 0, 2]], [4, 2, 32, 'Bukhara', 153, 175, [0, 8]],
    [5, 1, 24, 'Aarau', 180, 194, [0, 630, 2]], [5, 2, 17, 'Shangdu', 180, 0, [2, 3, 3]],
  ],
  [RACERS.sparta]: [
    [1, 1, 13, 'Pylos', 60, 135, [2, 2]], [1, 2, 10, 'Fribourg', 60, 75, [10, 2]],
    [2, 1, 22, 'Sparta', 136, 145, [0, 0, 3]], [2, 2, 10, 'Fribourg', 100, 131, [1, 0], [23]],
    [3, 1, 10, 'Fribourg', 132, 145, [4, 3]], [3, 2, 13, 'Pylos', 146, 158, [350, 7]],
    [4, 1, 13, 'Pylos', 161, 179, [0, 0]], [4, 2, 22, 'Sparta', 146, 160, [0, 3, 7]],
    [5, 1, 10, 'Fribourg', 180, 194, [0, 6]], [5, 2, 23, 'Essen', 180, 0, [0, 0, 4]],
  ],
};
interface City { buildings: string[]; walls_level?: number; walls_upgrades?: number }
/** What those missions left standing, prizes included. An upgrade takes the place of the building it improves. */
const build = (...added: (string | [building: string, instead: string])[]) => (c: City) => {
  for (const one of added) { const [building, instead] = [one].flat(); c.buildings = [...c.buildings.filter((b) => b !== instead), building!]; }
};
const BUILT: Record<number, Record<number, (c: City) => void>> = {
  [RACERS.celts]: { 19: build(['University', 'Laboratory'], ['StockExchange', 'Market']), 26: build(['Bank', 'Market'], ['Factory', 'Workshop']) },
  [RACERS.mongols]: { 6: build(['Forge', 'Workshop']), 16: build(['Bank', 'Market']), 17: build('GrandCanal'), 20: build('University'), 24: build(['StockExchange', 'Market']), 32: build('YamRelayStation') },
  [RACERS.sparta]: { 10: build('Roadworks', ['Mill', 'Granary']), 13: build(['Bank', 'Market']), 22: build('Agoge', ['Factory', 'Workshop']), 23: (c) => { c.walls_level = 1; c.walls_upgrades = 2; } },
};
/** The Mongols' two monuments, each on its city's own land. */
const MONUMENTS = [{ building: 'GrandCanal', city: 17, q: -4, r: 19 }, { building: 'YamRelayStation', city: 32, q: 7, r: 13 }];
/** Only Sparta's is a deed done once and for all; the others are read from the map and the last call. */
const GREAT_DEEDS: Record<number, Record<string, unknown>> = {
  [RACERS.celts]: { faction_goal_done: false, wild_called_turn: 149 },
  [RACERS.mongols]: { faction_goal_done: false, great_work_completed: 'GrandCanal', great_work_holder: RACERS.mongols, hall_city: 32 },
  [RACERS.sparta]: { faction_goal_done: true, veterans_retired: 3 },
};

/** Change one small object of the save in place: the rest of its text keeps its u64 words. */
function edit<T>(game: string, at: number, change: (o: T) => void): string {
  const text = objectAt(game, at);
  if (at < 0 || /\d{16}/.test(text)) throw new Error('Not an object this helper can edit');
  const o = JSON.parse(text) as T;
  change(o);
  return game.slice(0, at) + JSON.stringify(o) + game.slice(at + text.length);
}
/** Where the nth object of a list begins. */
function nth(game: string, list: string, n: number): number {
  let at = game.indexOf(`"${list}":[{`) + list.length + 4;
  for (let i = 0; i < n; i++) at += objectAt(game, at).length + 1;
  return at;
}

export interface HoldOptions {
  /** The save to start from (missionSave.ts); this file's by default. */
  from?: string;
  /** The player has met the Celts. */
  metCelts?: boolean;
  /** The Celts' allies are not the player's too, so War on the Celts can be declared. */
  celtsAlone?: boolean;
}
/** The save's text with these seats holding 10 VP for so many turns. 0 turns: two VP short. */
export function raceSave(turnsHeld: Record<number, number>, { from = readSaveFile('p892-race-panel-t203.current.legatum.gz'), metCelts, celtsAlone }: HoldOptions = {}): string {
  const file = JSON.parse(from) as { game: string };
  let game = file.game;
  for (const [seat, turns] of Object.entries(turnsHeld).map(([s, n]) => [+s, n] as const)) {
    const missions = Object.fromEntries(HISTORY[seat]!.filter(([chapter]) => turns > 0 || chapter < 5).map(([chapter, route, city, city_name, started, end]): [number, MissionRecord] =>
      [key(chapter, route), { city, city_name, started, base_population: 2, done: end || TURN - turns, scoring: true, counts: [] }]));
    for (const [city, change] of Object.entries(BUILT[seat]!)) game = edit(game, game.indexOf(`"${city}":{"bought"`) + city.length + 3, change);
    if (seat === RACERS.mongols) for (const { building, city, q, r } of MONUMENTS) {
      // The save's rows are offset: a tile's column is q + r / 2.
      game = edit<Record<string, unknown>>(game, nth(game, 'tiles', r * 48 + q + Math.floor(r / 2)), (tile) => {
        if (tile.city !== city) throw new Error(`${building}: not on its city's land`);
        for (const gone of ['improved', 'terrain_improvement', 'pillaged']) delete tile[gone];
        tile.landmark = { building, city, of: seat };
      });
    }
    const deeds = JSON.stringify(GREAT_DEEDS[seat]).slice(1, -1), at = nth(game, 'players', seat), player = objectAt(game, at);
    game = game.slice(0, at) + player.replace('"faction_goal_done":false', deeds) + game.slice(at + player.length);
    game = withMissions(game, seat, missions, 6);
  }
  const holds = Object.fromEntries(Object.entries(turnsHeld).filter(([, turns]) => turns > 0));
  if (Object.keys(holds).length) game = `{"vp_holds":${JSON.stringify(holds)},${game.slice(1)}`;
  if (metCelts) game = game.replace('[0,4],[0,6]', '[0,4],[0,5],[0,6]');
  if (celtsAlone) for (const ally of [1, 2]) game = edit<{ state: string; security: unknown }>(game, game.indexOf(`{"a":${ally},"b":5,`), (r) => { r.state = 'Peace'; r.security = null; });
  return JSON.stringify({ ...file, game });
}

export async function openHolds(page: Page, turnsHeld: Record<number, number>, options?: HoldOptions) {
  await openSave(page, raceSave(turnsHeld, options), { waitTurn: TURN, timeout: 90_000 });
  await page.mouse.move(4, 300);
  await page.waitForTimeout(600);
}
