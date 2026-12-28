// A missions game (Mission trees, #3430) made from a checked-in late save: the beta switched on, the human's people
// changed, and some missions already begun or done. The game's JSON holds u64 words a JavaScript number would round, so
// its text is edited in place and never re-serialized.
import type { Page } from '@playwright/test';
import { readSaveFile, seedSave } from './autosave';

interface MissionRecord { city: number; city_name: string; started: number; base_population: number; base_gold?: number; active?: true; done?: number; scoring?: true; counts: number[] }
/** `Slot::key`: chapter 1 to 4, route 1 to 3. */
const key = (chapter: number, route: number) => (chapter - 1) * 3 + route;
const active = (city: number, city_name: string, base_population: number, counts: number[]): MissionRecord => ({ city, city_name, started: 195, base_population, active: true, counts });
const done = (city: number, city_name: string, scoring = true): MissionRecord => ({ city, city_name, started: 60, base_population: 2, done: 90, ...(scoring ? { scoring: true as const } : {}), counts: [0, 0, 0] });

/** A late game with missions scored, lost, under way, open and locked at once. */
export const LATE: Record<number, MissionRecord> = {
  [key(1, 1)]: done(14, 'Biel'), [key(2, 1)]: done(28, 'Bern'),
  [key(1, 2)]: done(31, 'Zürich'), [key(2, 2)]: active(35, 'Basel', 2, [0, 0, 1]),
  [key(1, 3)]: done(14, 'Biel'), [key(2, 3)]: done(28, 'Bern'), [key(3, 3)]: done(99, 'Tver', false),
};
/** Germany with a mission that saves Gold, and one with its great deed and a city to grow. */
export const TOTALS: Record<number, MissionRecord> = {
  [key(1, 1)]: done(14, 'Biel'), [key(2, 1)]: done(28, 'Bern'),
  [key(1, 2)]: { ...active(35, 'Basel', 2, [0, 0, 0]), base_gold: 100_000 }, [key(3, 1)]: active(31, 'Zürich', 90, [0, 0, 0]),
};
/** India (an empire the human has met in this save) with two missions of its own. */
export const RIVAL: Record<number, MissionRecord> = { [key(1, 1)]: done(2, 'Delhi'), [key(1, 2)]: active(2, 'Delhi', 3, [0, 0, 0]) };

/** The text of one `{...}` that opens at `from`, by its braces (strings hold none in a save). */
const objectAt = (text: string, from: number) => { let depth = 0, i = from; do { if (text[i] === '{') depth++; else if (text[i] === '}') depth--; i++; } while (depth); return text.slice(from, i); };

export function missionSave({ faction = 'Russia', missions = LATE, rival = RIVAL }: { faction?: string; missions?: Record<number, MissionRecord>; rival?: Record<number, MissionRecord> } = {}): string {
  const file = JSON.parse(readSaveFile('p892-race-panel-t203.current.legatum.gz')) as { game: string };
  let game = file.game;
  const setup = game.indexOf('"setup":{');
  game = `${game.slice(0, setup)}"setup":{"rule_experiments":{"missions":true},${game.slice(setup + 9).replace('"faction":"Switzerland"', `"faction":"${faction}"`)}`;
  // The empires, in seat order: yours is the first, India the third.
  let at = game.indexOf('"players":[{') + '"players":['.length;
  for (let seat = 0; seat < 3; seat++) {
    const player = objectAt(game, at);
    const mine = seat === 0 ? missions : seat === 2 ? rival : null;
    const next = mine ? `{"missions":${JSON.stringify(mine)},${(seat === 0 ? player.replace('"faction":"Switzerland"', `"faction":"${faction}"`) : player).slice(1)}` : player;
    game = game.slice(0, at) + next + game.slice(at + player.length);
    at += next.length + 1;
  }
  return JSON.stringify({ ...file, game });
}

export async function openMissionGame(page: Page, { phone = false, ...save }: { phone?: boolean } & Parameters<typeof missionSave>[0] = {}) {
  await seedSave(page, missionSave(save));
  await page.goto('/?client=wasm');
  const go = page.getByRole('button', { name: /^Continue/ }).first();
  if (phone) await go.tap(); else await go.click();
  await page.waitForFunction(() => !!(window as unknown as { legatum?: { getState(): { views: unknown[] | null } } }).legatum?.getState().views && !document.querySelector('.loading-screen'), undefined, { timeout: 60_000 });
  // The save opens on a unit's promotion: put it off, so the map is free.
  if (!phone) await page.keyboard.press('Escape');
}
