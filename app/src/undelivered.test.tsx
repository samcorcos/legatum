// @vitest-environment happy-dom
// Trade that doesn't arrive (#3695): its card, its pill and its words, and nothing about what blocks the road.
import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, expect, it } from 'vitest';
import { TradeAlertPill, TradeAlerts } from './ui/TradeAlerts';
import { useGame } from './store';
import type { PlayerView } from './types';
import { activeFoodLines } from './deals';
import { undeliveredLines, undeliveredTitle, undeliveredTrades, undeliveredWhy } from './undelivered';

const view = (over: object = {}, undelivered: object[] = [{ from: 1, amount: 4, road_blocked: true }]): PlayerView => ({
  me: 0, team: 0,
  players: [{ id: 0, team: 0, faction: 'Germany', alive: true }, { id: 1, team: 1, faction: 'Byzantium', alive: true }, { id: 2, team: 2, faction: 'Mongols', alive: true }],
  supply: [{ resource: 'Coal', undelivered }],
  diplomacy: { met: [1, 2], relations: [], blocked_partners: [1], ...over },
} as unknown as PlayerView);

beforeEach(() => useGame.setState({ diplomacyOpen: false, diplomacyTeam: null }));

it('names the goods, the partner and the cut, and leads to the deal', () => {
  const v = view({ gpt_deals: [{ from: 0, to: 1, gold_per_turn: 6, turns_left: 9 }] });
  render(<TradeAlerts view={v} />);
  expect(screen.getByRole('heading').textContent).toBe('4 Coal not arriving');
  expect(screen.getByTestId('trade-alerts').textContent).toContain('The road to Byzantium is blocked. Neither side gets its shipment.');
  fireEvent.click(screen.getByRole('button', { name: 'See the deal' }));
  expect(useGame.getState()).toMatchObject({ diplomacyOpen: true, diplomacyTeam: 1 });
});

it('says what a one-way deal costs you', () => {
  const v = view();
  expect(undeliveredWhy(v, undeliveredTrades(v)[0]!)).toBe("The road to Byzantium is blocked, so you can't use this shipment.");
});

it('says so when the seller, not the road, is the cause', () => {
  const v = view({ blocked_partners: undefined }, [{ from: 2, amount: 2 }]);
  const [t] = undeliveredTrades(v);
  expect(undeliveredTitle(t)).toBe('2 Coal not arriving');
  expect(undeliveredWhy(v, t)).toBe("Your deal with the Mongols is still on, but they can't supply it now, so you don't have it.");
  expect(undeliveredLines(v, v.supply![0])).toEqual(["2 Coal from the Mongols isn't arriving: they can't supply it now."]);
});

it('counts Gold and Food a cut road stops, and ends with the deal', () => {
  const deals = (turns_left: number) => ({ gpt_deals: [{ from: 1, to: 0, gold_per_turn: 6, turns_left }], food_deals: [{ from: 1, to: 0, food_per_turn: 3, turns_left }] });
  expect(undeliveredTrades(view(deals(3))).map(undeliveredTitle)).toEqual(['4 Coal, 6 Gold a turn and 3 Food a turn not arriving']);
  expect(undeliveredTrades(view(deals(0), []))).toEqual([]);
});

it('shows nothing while trade flows', () => {
  const v = view({ blocked_partners: undefined }, []);
  const { container } = render(<><TradeAlerts view={v} /><TradeAlertPill view={v} /></>);
  expect(container.innerHTML).toBe('');
});

it('says nothing is missing when this turn\'s Food is what was agreed, either way', () => {
  // The core's tests hold it to these figures when a road is cut out of sight or a memory is out of date.
  for (const [from, to, moved] of [[0, 1, -1], [1, 0, 1]]) {
    const deal = { food_deals: [{ from, to, food_per_turn: 1, turns_left: 9 }], blocked_partners: undefined };
    const lines = (delta: number[][]) => activeFoodLines(view({ ...deal, effective_food_transfers: delta }, []), 1);
    expect(lines([[1, moved]]).some((l) => l.startsWith('This turn'))).toBe(false);
    expect(lines([])).toContain('This turn: 0 Food.');
  }
});
