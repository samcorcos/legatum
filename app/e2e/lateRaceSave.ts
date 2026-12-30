// The user's turn-203 save (8.9.2, 2026-10-17: "This view is too scrunched at this point... I can't scroll or see anything"):
// Modern era scored, Sparta's side leading, 8 empires, a city under siege. A gzipped copy of the save in
// ~/LegatumRuns/bug-saves is committed beside this file; specs load it as the autosave, so nothing here writes a save.
import type { Page } from '@playwright/test';
import { openSave, openSaveFile, readSaveFile } from './autosave';
import { done, key, withMissions } from './missionSave';

/** Continue from the late-game save (turn 203). */
export async function openLateRace(page: Page) {
  await openSaveFile(page, 'p892-race-panel-t203.current.legatum.gz', { waitTurn: 203, timeout: 90_000 });
  await page.mouse.move(4, 300);
  await page.waitForTimeout(600);
}

/** Missions done in these cities, by chapter and route, each city one the engine accepts for that mission in this save. */
const held = (cities: [chapter: number, route: number, city: number, name: string][]) => Object.fromEntries(cities.map(([chapter, route, city, name]) => [key(chapter, route), done(city, name)]));
const CELTS = held([[1, 1, 5, 'Tara'], [1, 2, 11, 'Emain Macha'], [2, 1, 11, 'Emain Macha'], [2, 2, 19, 'Alesia'], [3, 1, 5, 'Tara'], [3, 2, 26, 'Bibracte'],
  [4, 1, 11, 'Emain Macha'], [4, 2, 26, 'Bibracte'], [5, 1, 19, 'Alesia'], [5, 2, 5, 'Tara']]);
const SPARTA = held([[1, 1, 22, 'Sparta'], [1, 2, 10, 'Fribourg'], [2, 1, 22, 'Sparta'], [2, 2, 10, 'Fribourg'], [3, 1, 23, 'Essen'], [3, 2, 13, 'Pylos'],
  [4, 1, 13, 'Pylos'], [4, 2, 30, 'Berlin'], [5, 1, 10, 'Fribourg'], [5, 2, 23, 'Essen']]);
const MONGOLS = held([[1, 1, 16, 'Khanbaliq'], [1, 2, 6, 'Sarai'], [2, 1, 16, 'Khanbaliq'], [2, 2, 6, 'Sarai'], [3, 1, 17, 'Shangdu'], [3, 2, 32, 'Bukhara'],
  [4, 1, 38, 'Karakorum'], [4, 2, 24, 'Aarau'], [5, 1, 32, 'Bukhara'], [5, 2, 16, 'Khanbaliq']]);

/** Seats in this save: the Celts are at Peace with the player and not met, the Mongols and Sparta are at War with them. */
export const RACERS = { celts: 5, mongols: 6, sparta: 7 } as const;
const MISSIONS: Record<number, ReturnType<typeof held>> = { [RACERS.celts]: CELTS, [RACERS.mongols]: MONGOLS, [RACERS.sparta]: SPARTA };

/** The same save with rivals at 10 VP for this many turns, by seat: every mission this World Age (6) opens, the last two
 * Ages' four lost with their cities. 0 turns: two VP short. The engine scores it, coalition pact included. */
export async function openHolds(page: Page, turnsHeld: Record<number, number>) {
  const file = JSON.parse(readSaveFile('p892-race-panel-t203.current.legatum.gz')) as { game: string };
  let game = file.game;
  for (const [seat, turns] of Object.entries(turnsHeld)) {
    const missions = Object.entries(MISSIONS[+seat]!).filter(([slot]) => turns > 0 || +slot < key(5, 1));
    game = withMissions(game, +seat, Object.fromEntries(missions), 6);
  }
  const holds = Object.fromEntries(Object.entries(turnsHeld).filter(([, turns]) => turns > 0));
  if (Object.keys(holds).length) game = `{"vp_holds":${JSON.stringify(holds)},${game.slice(1)}`;
  await openSave(page, JSON.stringify({ ...file, game }), { waitTurn: 203, timeout: 90_000 });
  await page.mouse.move(4, 300);
  await page.waitForTimeout(600);
}
