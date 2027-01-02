// The advisor's plan for a human seat makes the treaty offers an AI empire would make from the same position. Only a
// team's first AI seat originates offers (crates/ai `plan_diplomacy`), so planning the seat as a human hid every Peace,
// Alliance and coalition tip in real games (#2131). The other tip tests hand the plan in, so they could not see it.
import { currentGame } from '../test/currentSave.mjs';
import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { Game, advisor_orders, initSync } from '../wasm-pkg/legatum.js';
import type { QueryResult } from '../client';
import { dealPrice, type DealQuoteClient } from '../quickTrade';
import type { DealSuggestion, Order, PlayerView, TreatyKind } from '../types';
import { strategyTip, TIP_COOLDOWN, TIP_GAP } from './advisorTips';

initSync({ module: readFileSync('src/wasm-pkg/legatum_bg.wasm') });

/** A checked-in save `later` turns on, played by `seat`'s human player (flags flipped in place: the text holds u64 words). */
function humanGame(save: string, seat: number, later: number): Game {
  const file = JSON.parse(gunzipSync(readFileSync(`e2e/saves/${save}.current.legatum.gz`)).toString('utf8')) as { game: string };
  let n = 0;
  const game = Game.load(currentGame(file.game).replace(/("is_human":)(?:true|false)/g, (_, key: string) => `${key}${n++ % 8 === seat}`));
  for (let i = 0; i < later; i++) game.end_turn(JSON.stringify({ [seat]: [] }));
  return game;
}

const ALL_CAPS = () => ({ deals: true, gpt: true, trade: true, teammates: true });
const NO_CAPS = () => ({ deals: false, gpt: false, trade: false, teammates: false });
const quoteClient = (dealQuote: DealQuoteClient['dealQuote'], dealQuoteCapabilities = ALL_CAPS): DealQuoteClient => ({
  dealQuote,
  dealQuoteCapabilities,
});

describe('treaty offers in the advisor’s plan', () => {
  it.each([
    // The Mongols are in danger from Sparta, whose army is twice theirs, so Peace is right by a wide margin.
    ['Peace', 'peace', 'p895-athens-bomber-1916', 3, 0, 4, false],
    ['Alliance', 'ally', 'sidebar-mid-t119', 2, 0, 5, false],
    // The plan would still ask, but the deal page says they won't agree at any price: no tip.
    ['Peace', 'peace', 'sidebar-mid-t117', 0, 0, 6, true],
    ['Alliance', 'ally', 'sidebar-mid-t119', 0, 1, 2, true],
  ] as const)('%s: %s tip from %s, seat %i, %i turns on, to team %i, refused: %s', (kind, tip, save, seat, later, to, refused) => {
    const game = humanGame(save, seat, later);
    const view = JSON.parse(game.view(seat)) as PlayerView;
    const plan = JSON.parse(advisor_orders(JSON.stringify(view))) as Order[];
    expect(plan).toContainEqual(expect.objectContaining({ type: 'ProposeTreaty', kind, to }));
    const client = quoteClient((from, other, k, gold = 0) => ({ status: 'done', value: JSON.parse(game.suggest_deal_gold(from, other, k, gold)) as DealSuggestion }));
    // Every other tip shown too lately to come up again.
    const log = Object.fromEntries(Object.keys(TIP_COOLDOWN).filter((k) => k !== tip).map((k) => [k, view.turn - TIP_GAP]));
    const shown = (price?: (team: number, k: TreatyKind) => ReturnType<typeof dealPrice>) => strategyTip(view, log, false, null, [], null, {}, [], plan, price)?.id;
    // With no price known the tip shows, so in a refused case only the refusal hides it.
    expect(shown()).toBe(`tip:${tip}:${to}`);
    const priced = shown((team, k) => dealPrice(client, view, [], team, k));
    if (refused) expect(priced).not.toBe(`tip:${tip}:${to}`);
    else expect(priced).toBe(`tip:${tip}:${to}`);
  });

  it('with deals on, names what they ask and the button that fills it in', () => {
    const game = humanGame('p892-race-panel-t203', 2, 0);
    const base = JSON.parse(game.view(2)) as PlayerView;
    const plan: Order[] = [{ type: 'ProposeTreaty', to: 7, kind: 'Peace' }];
    const log = Object.fromEntries(Object.keys(TIP_COOLDOWN).filter((k) => k !== 'peace').map((k) => [k, base.turn - TIP_GAP]));
    // A fresh view each time: the price is remembered for the view it was asked on.
    const asks = (gold: number, touch = false, view = structuredClone(base)) => strategyTip(view, log, touch, null, [], null, {}, [], plan,
      (team, kind) => dealPrice(quoteClient(() => ({ status: 'done', value: { acceptable: true, gold, affordable: gold <= view.economy.gold } })), view, [], team, kind));
    const desk = asks(10)!;
    expect(desk.id).toBe('tip:peace:7');
    expect(desk.why).toMatch(/ For 10 Gold, they stop attacking and you can rebuild\.$/);
    expect(desk.steps[0].instruction).toBe('Click Sparta in the rivals list, then click Make a deal, then click What would it take?');
    expect(asks(10, true)!.steps[0].instruction).toBe('Tap Sparta in the rivals list, then tap Make a deal, then tap What would it take?');
    // They would pay you: nothing to add.
    expect(asks(-50)!.why).toMatch(/ They can't attack you at Peace, so you can rebuild\.$/);
    // More than your free Gold: a sure refusal.
    expect(asks(base.economy.gold + 1)?.id).not.toBe('tip:peace:7');
  });

  it('only prices the planned online Alliance and checks its road and remaining Gold', () => {
    const view = JSON.parse(humanGame('sidebar-mid-t119', 2, 0).view(2)) as PlayerView;
    const partner = view.players.find((p) => p.team === 5)!.id;
    view.diplomacy.commercial_partners = [partner];
    const plan: Order[] = [{ type: 'ProposeTreaty', to: 5, kind: 'Alliance' }];
    const log = Object.fromEntries(Object.keys(TIP_COOLDOWN).filter((k) => k !== 'ally').map((k) => [k, view.turn - TIP_GAP]));
    const price = { acceptable: true, affordable: true, gold: 10 };
    const tip = (reply: QueryResult<DealSuggestion>, orders: Order[] = []) =>
      strategyTip(view, log, false, null, orders, null, {}, [], plan,
        (team, kind) => dealPrice(quoteClient((_from, to, treaty) => {
          expect([to, treaty]).toEqual([partner, 'Alliance']);
          return reply;
        }), view, orders, team, kind));
    expect(tip({ status: 'asking' })).toBeNull();
    expect(tip({ status: 'done', value: { ...price, acceptable: false } })).toBeNull();
    expect(tip({ status: 'no_reply' })?.id).toBe('tip:ally:5');
    expect(tip({ status: 'done', value: price })?.why).toContain('10 Gold');
    expect(tip({ status: 'done', value: price }, [{ type: 'GiveGold', to: view.players.find((p) => p.team === 4)!.id, amount: view.economy.gold }])).toBeNull();
    view.diplomacy.commercial_partners = [];
    expect(tip({ status: 'done', value: price })).toBeNull();
  });

  it('teaches no Open Borders or Trade offer the plan holds', () => {
    const view = JSON.parse(humanGame('p892-race-panel-t203', 2, 0).view(2)) as PlayerView;
    const log = Object.fromEntries(Object.keys(TIP_COOLDOWN).filter((k) => k !== 'peace' && k !== 'ally').map((k) => [k, view.turn - TIP_GAP]));
    for (const kind of ['OpenBorders', 'Trade'] as const) {
      expect(strategyTip(view, log, false, null, [], null, {}, [], [{ type: 'ProposeTreaty', to: 6, kind }])?.id ?? '').not.toMatch(/^tip:(peace|ally)/);
    }
  });

  it('checks what they ask for an Alliance against the Gold your queued orders leave', () => {
    const base = JSON.parse(humanGame('sidebar-mid-t119', 2, 0).view(2)) as PlayerView;
    const partner = base.players.find((p) => p.team === 5)!.id;
    base.diplomacy.commercial_partners = [partner];
    const have = base.economy.gold;
    expect(have).toBeGreaterThan(40);
    // A fresh view each time: the price is remembered for the view it was asked on.
    const price = (asked: number, orders: Order[] = []) =>
      dealPrice(quoteClient(() => ({ status: 'done', value: { acceptable: true, gold: asked, affordable: asked <= have } })), structuredClone(base), orders, 5, 'Alliance');
    const gift: Order = { type: 'GiveGold', to: base.players.find((p) => p.team === 4)!.id, amount: 30 };
    const cut = structuredClone(base);
    cut.diplomacy.commercial_partners = [];
    expect(dealPrice(quoteClient(() => ({ status: 'done', value: { acceptable: true, gold: 1, affordable: true } })), cut, [], 5, 'Alliance')).toBe('refused');
    expect(price(have)).toBe(have);
    expect(price(have + 1)).toBe('refused');
    expect(price(have - 30, [gift])).toBe(have - 30);
    expect(price(have - 29, [gift])).toBe('refused');
    // They ask for nothing: an Alliance has no price of its own, so spending your Gold never hides the tip.
    expect(price(0, [{ ...gift, amount: have }])).toBe(0);
  });

  it('a rival whose answer is not known at once has no price, and is not counted as refusing', () => {
    const view = JSON.parse(humanGame('p892-race-panel-t203', 0, 0).view(0)) as PlayerView;
    expect(dealPrice(quoteClient(() => ({ status: 'unsupported' }), NO_CAPS), view, [], 6, 'Peace')).toBeNull();
    expect(dealPrice(null, view, [], 6, 'Peace')).toBeNull();
  });
});
