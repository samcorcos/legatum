// The advisor's plan for a human seat makes the treaty offers an AI empire would make from the same position. Only a
// team's first AI seat originates offers (crates/ai `plan_diplomacy`), so planning the seat as a human hid every Peace,
// Alliance and coalition tip in real games (#2131). The other tip tests hand the plan in, so they could not see it.
import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { Game, advisor_orders, initSync } from '../wasm-pkg/legatum.js';
import { refusesDeal } from '../quickTrade';
import type { DealSuggestion, Order, PlayerView, TreatyKind } from '../types';
import { strategyTip, TIP_COOLDOWN, TIP_GAP } from './advisorTips';

initSync({ module: readFileSync('src/wasm-pkg/legatum_bg.wasm') });

/** A checked-in save `later` turns on, played by `seat`'s human player (flags flipped in place: the text holds u64 words). */
function humanGame(save: string, seat: number, later: number): Game {
  const file = JSON.parse(gunzipSync(readFileSync(`e2e/saves/${save}.current.legatum.gz`)).toString('utf8')) as { game: string };
  let n = 0;
  const game = Game.load(file.game.replace(/("is_human":)(?:true|false)/g, (_, key: string) => `${key}${n++ % 8 === seat}`));
  for (let i = 0; i < later; i++) game.end_turn(JSON.stringify({ [seat]: [] }));
  return game;
}

describe('treaty offers in the advisor’s plan', () => {
  it.each([
    ['Peace', 'peace', 'p892-race-panel-t203', 2, 0, 7, false],
    ['Alliance', 'ally', 'sidebar-mid-t117', 2, 2, 5, false],
    // The plan would still ask, but the deal page says they won't agree at any price: no tip.
    ['Peace', 'peace', 'p892-race-panel-t203', 0, 0, 6, true],
    ['Alliance', 'ally', 'sidebar-mid-t117', 2, 0, 4, true],
  ] as const)('%s: %s tip from %s, seat %i, %i turns on, to team %i, refused: %s', (kind, tip, save, seat, later, to, refused) => {
    const game = humanGame(save, seat, later);
    const view = JSON.parse(game.view(seat)) as PlayerView;
    const plan = JSON.parse(advisor_orders(JSON.stringify(view))) as Order[];
    expect(plan).toContainEqual(expect.objectContaining({ type: 'ProposeTreaty', kind, to }));
    const client = { suggestDealGold: (from: number, other: number, k: TreatyKind, gold = 0) => JSON.parse(game.suggest_deal_gold(from, other, k, gold)) as DealSuggestion };
    // Every other tip shown too lately to come up again.
    const log = Object.fromEntries(Object.keys(TIP_COOLDOWN).filter((k) => k !== tip).map((k) => [k, view.turn - TIP_GAP]));
    const shown = strategyTip(view, log, false, null, [], null, {}, [], plan, false, null, null, (team, k) => refusesDeal(client, view, team, k))?.id;
    if (refused) expect(shown).not.toBe(`tip:${tip}:${to}`);
    else expect(shown).toBe(`tip:${tip}:${to}`);
  });

  it('a rival whose answer is not known at once is never counted as refusing', () => {
    const view = JSON.parse(humanGame('p892-race-panel-t203', 0, 0).view(0)) as PlayerView;
    expect(refusesDeal({}, view, 6, 'Peace')).toBe(false);
    expect(refusesDeal(null, view, 6, 'Peace')).toBe(false);
  });
});
