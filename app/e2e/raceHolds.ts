// The end of one real game: eight Hard empires, `legatum-sim --players 8 --seed 9156 --difficulty hard`, replayed to a
// turn. Rivals hold, or nearly hold, their VP target while other empires' cities are under attack. A save has every
// empire's view, so sitting in another seat gives another relation to the holders. The game was played before saves
// recorded who has fought a rival; `fought` was added from the cities each empire had taken or lost.
// It was also played before Limited wars, when a captured capital scored at once: on turn 289 Karakorum is marked as given
// to Athens in a Peace, so that Athens still has the VP it holds with.
import { expect, type Page } from '@playwright/test';
import { openSave, readSaveFile } from './autosave';
import { objectAt, type MissionRecord } from './missionSave';

/** Byzantium holds from turn 286 and Athens from turn 289. */
export type RaceTurn = 285 | 288 | 289;
/** Each has a city under attack on all three turns, but for the Aztecs on turn 289. */
export const SEAT = { switzerland: 0, aztecs: 3, india: 4 } as const;
/** The player's own people and missions, staged for the layouts of the missions card. */
export interface Own { faction: string; missions: Record<number, MissionRecord>; wildCalled?: number }

export function raceSave(turn: RaceTurn, seat: number, own?: Own): string {
  const file = JSON.parse(readSaveFile(`sim-9156-race-t${turn}.current.legatum.gz`)) as { game: string };
  // The text is edited in place: it holds u64 words a JavaScript number would round.
  let game = file.game;
  const player = (from: number, change: (text: string) => string) => {
    let at = game.indexOf('"players":[{', from) + '"players":['.length;
    for (let i = 0; i < seat; i++) at += objectAt(game, at).length + 1;
    const text = objectAt(game, at);
    game = game.slice(0, at) + change(text) + game.slice(at + text.length);
  };
  const setup = game.indexOf('"setup":{');
  const people = (text: string) => own ? text.replace(/"faction":"\w+"/, `"faction":"${own.faction}"`) : text;
  player(setup, (text) => people(text).replace('"is_human":false,"difficulty":"Hard"', '"is_human":true'));
  // The setup lists the players too, before the empires' own records.
  const empires = game.indexOf('"setup":{') + '"setup":'.length;
  player(empires + objectAt(game, empires).length, (text) => {
    let next = people(text).replace('"is_human":false', '"is_human":true');
    if (own) {
      const at = next.indexOf('"missions":{') + '"missions":'.length;
      next = next.slice(0, at) + JSON.stringify(own.missions) + next.slice(at + objectAt(next, at).length);
      if (own.wildCalled) next = next.replace('"missions":', `"wild_called_turn":${own.wildCalled},"missions":`);
    }
    return next;
  });
  return JSON.stringify({ ...file, game });
}

export async function openRace(page: Page, turn: RaceTurn, seat: number, own?: Own) {
  await openSave(page, raceSave(turn, seat, own), { waitTurn: turn, timeout: 90_000 });
  // On turn 289 the Mongols offer Switzerland Peace, over the whole screen: decide later.
  const talks = page.getByTestId('peace-talks');
  if (turn === 289 && seat === SEAT.switzerland) {
    await expect(talks).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(talks).toHaveCount(0);
  }
  await page.mouse.move(4, 300);
  await page.waitForTimeout(600);
}
