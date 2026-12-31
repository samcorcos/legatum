// The end of one real game: eight Normal empires, `legatum-sim --players 8 --seed 9233 --difficulty normal`, replayed to a
// turn. Rivals hold, or nearly hold, their VP target while other empires' cities are under attack. A save has every
// empire's view, so sitting in another seat gives another relation to the holders. The saves are the engine's own text, but for
// `conquests`: played before #4660, their points were put on its scale (1 is 400, 2 is 800), each at 100% weight.
// #4689 then renumbered `mission_edition`, here as in the other saves.
import { expect, type Page } from '@playwright/test';
import { openSave, readSaveFile } from './autosave';
import { objectAt, type MissionRecord } from './missionSave';

/** Byzantium holds from turn 280 and the Mongols from turn 284. On turn 276 Sparta is one VP short. */
export type RaceTurn = 276 | 283 | 285;
/** The seats with a city under attack: the Celts on turn 276, the Mongols and India on 283, Sparta on 285, Athens on both. */
export const SEAT = { sparta: 1, mongols: 2, celts: 4, athens: 6, india: 7 } as const;
/** The player's own people and missions, staged for the layouts of the missions card. The empire that had this people takes the player's. */
export interface Own { faction: string; missions: Record<number, MissionRecord>; wildCalled?: number }

export function raceSave(turn: RaceTurn, seat: number, own?: Own): string {
  const file = JSON.parse(readSaveFile(`sim-9233-race-t${turn}.current.legatum.gz`)) as { game: string };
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
  // No people plays twice: the staged one's own seat, if any, takes the player's.
  if (own) {
    const factions = [...game.slice(setup).matchAll(/"faction":"(\w+)"/g)].slice(0, 8).map((m) => m[1]!);
    const mine = factions[seat]!, twin = factions.indexOf(own.faction);
    if (twin >= 0 && twin !== seat) game = game.replaceAll(`"faction":"${own.faction}"`, `"faction":"${mine}"`);
  }
  player(setup, (text) => people(text).replace('"is_human":false,"difficulty":"Hard"', '"is_human":true'));
  // The setup lists the players too, before the empires' own records.
  const empires = game.indexOf('"setup":{') + '"setup":'.length;
  player(empires + objectAt(game, empires).length, (text) => {
    let next = people(text).replace('"is_human":false', '"is_human":true');
    if (own) {
      const at = next.indexOf('"missions":{') + '"missions":'.length;
      next = next.slice(0, at) + JSON.stringify(own.missions) + next.slice(at + objectAt(next, at).length);
      // The deed these missions ask for is still to do.
      next = next.replace('"faction_goal_done":true', '"faction_goal_done":false');
      if (own.wildCalled) next = next.replace('"missions":', `"wild_called_turn":${own.wildCalled},"missions":`);
    }
    return next;
  });
  return JSON.stringify({ ...file, game });
}

export async function openRace(page: Page, turn: RaceTurn, seat: number, own?: Own) {
  await openSave(page, raceSave(turn, seat, own), { waitTurn: turn, timeout: 90_000 });
  await page.mouse.move(4, 300);
  await page.waitForTimeout(600);
  // Some seats open on an offer of Peace, over the whole screen: decide later.
  const talks = page.getByTestId('peace-talks');
  if (await talks.isVisible()) await page.keyboard.press('Escape');
  await expect(talks).toHaveCount(0);
}
