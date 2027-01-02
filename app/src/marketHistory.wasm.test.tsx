// @vitest-environment happy-dom
// Price history reconstruction, deltas, sparklines and interactive price chart (#5361).
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { formatMarketDelta, formatMarketPrice, marketMetrics, priceSeries, vsBasePercent } from './marketHistory';
import { MarketPriceChart, MarketSparkline } from './ui/MarketChart';
import { Price } from './ui/WorldMarket';
import { coreFixture } from './test/coreFixture';
import { FixtureClient } from './test/fixtureEngine';
import { marketState } from './test/marketState';
import { useGame } from './store';
import type { MarketView } from './types';

afterEach(cleanup);

describe('marketHistory', () => {
  it('reconstructs exact turn-by-turn prices and buy/sell volumes over 20 turns', () => {
    const row: Pick<MarketView, 'buy_price' | 'news'> = {
      buy_price: 820,
      news: [
        { turn: 119, from: 760, to: 820, trades: [[1, 30], [2, 20]] },
        { turn: 117, from: 720, to: 760, trades: [[1, 30], [0, -10]] },
      ],
    };
    const series = priceSeries(row, 120, 6);
    expect(series.map((p) => [p.turn, p.from, p.price, p.bought, p.sold])).toEqual([
      [114, 720, 720, 0, 0],
      [115, 720, 720, 0, 0],
      [116, 720, 720, 0, 0],
      [117, 720, 760, 30, 10],
      [118, 760, 760, 0, 0],
      [119, 760, 820, 50, 0],
    ]);
  });

  it('handles quiet markets with no news and turn 1', () => {
    const quiet = priceSeries({ buy_price: 690, news: [] }, 120, 5);
    expect(quiet).toHaveLength(5);
    expect(quiet.every((p) => p.price === 690 && p.bought === 0 && p.sold === 0)).toBe(true);

    const t1 = priceSeries({ buy_price: 460, news: [] }, 1, 20);
    expect(t1).toEqual([{ turn: 1, from: 460, price: 460, bought: 0, sold: 0, trades: [] }]);
  });

  it('formats prices and non-zero deltas cleanly without showing +0', () => {
    expect(formatMarketPrice(460)).toBe('4.6');
    expect(formatMarketPrice(12_340)).toBe('123');
    expect(formatMarketDelta(60)).toBe('+0.6');
    expect(formatMarketDelta(-50)).toBe('−0.5');
    expect(formatMarketDelta(47)).toBe('+0.47');
    expect(formatMarketDelta(-25)).toBe('−0.25');
    expect(formatMarketDelta(3)).toBe('+0.03');
    expect(formatMarketDelta(-4)).toBe('−0.04');
    expect(formatMarketDelta(0)).toBe('0');
    expect(vsBasePercent(828, 690)).toBe(20);
    expect(vsBasePercent(552, 690)).toBe(-20);
  });

  it('computes last-turn delta, 5-turn pressure and direction accurately', () => {
    const client = new FixtureClient();
    client.load(coreFixture(marketState()));
    const view = client.view(0);
    const steel = view.market!.find((m) => m.kind === 'Steel')!;
    const rising: MarketView = {
      ...steel,
      q: 120,
      buy_price: 870,
      sell_price: 643,
      news: [
        { turn: view.turn - 1, from: 810, to: 870, trades: [[1, 40]] },
        { turn: view.turn - 3, from: 760, to: 810, trades: [[2, 30], [0, -10]] },
      ],
    };
    const m = marketMetrics(rising, view.turn);
    expect(m.lastDelta).toBe(60);
    expect(m.recentDelta).toBe(110);
    expect(m.recentBought).toBe(70);
    expect(m.recentSold).toBe(10);
    expect(m.baseBuy).toBe(steel.buy_price);
    expect(m.vsBasePct).toBe(Math.round(((870 - steel.buy_price) / steel.buy_price) * 100));
    expect(m.direction).toBe(1);
  });
});

describe('MarketPriceChart and Price UI', () => {
  it('renders coloured up/down arrows with numeric deltas and interactive turn hover readout', () => {
    const client = new FixtureClient();
    client.load(coreFixture(marketState()));
    const view = client.view(0);
    useGame.setState({ ...useGame.getInitialState(), client, views: [view], seat: 0, humans: [0] });
    const steel = view.market!.find((m) => m.kind === 'Steel')!;
    const row: MarketView = {
      ...steel,
      q: 120,
      buy_price: 870,
      sell_price: 643,
      news: [{ turn: view.turn - 1, from: 810, to: 870, trades: [[1, 40], [0, -10]] }],
    };

    const { container } = render(
      <>
        <Price row={row} turn={view.turn} />
        <MarketSparkline row={row} turn={view.turn} />
        <MarketPriceChart view={view} row={row} />
      </>,
    );

    const arrow = container.querySelector('.market-moved')!;
    expect(arrow.classList.contains('up')).toBe(true);
    expect(arrow.getAttribute('aria-label')).toBe('Rose last turn');
    expect(container.querySelector('.market-price-cell .market-delta.up')!.textContent).toBe('+0.6');
    expect(screen.getByTestId('market-spark-Steel').classList.contains('up')).toBe(true);
    expect(screen.getByTestId('market-vs-base').textContent).toMatch(/^\+\d+% vs normal$/);
    expect(screen.getByTestId('market-move-badge').textContent).toBe('▲ +0.6 last turn');
    expect(screen.getByTestId('market-chart-foot').textContent).toContain('Last 5 turns: 40 bought, 10 sold.');

    // Mouse hover shows that turn's price move and who traded; clicking pins it even after pointer leaves.
    const hits = container.querySelectorAll('.market-hit');
    const lastHit = hits[hits.length - 1]!;
    const svg = container.querySelector('.market-svg')!;
    act(() => { fireEvent.pointerEnter(lastHit, { pointerType: 'mouse' }); });
    expect(screen.getByTestId('market-chart-foot').textContent).toContain('Last turn: 8.7 Gold (+0.6) · Rome bought 40, You sold 10');
    act(() => { fireEvent.click(lastHit); });
    act(() => { fireEvent.pointerLeave(svg, { pointerType: 'mouse' }); });
    expect(screen.getByTestId('market-chart-foot').textContent).toContain('Last turn: 8.7 Gold (+0.6)');
    // Clicking again unpins it back to the summary.
    act(() => { fireEvent.click(lastHit); });
    expect(screen.getByTestId('market-chart-foot').textContent).toContain('Last 5 turns: 40 bought, 10 sold.');

    // Touch tap fires pointerEnter(touch) then click: first tap selects the turn instead of toggling it off.
    act(() => {
      fireEvent.pointerEnter(lastHit, { pointerType: 'touch' });
      fireEvent.click(lastHit);
    });
    expect(screen.getByTestId('market-chart-foot').textContent).toContain('Last turn: 8.7 Gold (+0.6) · Rome bought 40, You sold 10');
    // Tapping the same turn again clears the selection back to the summary.
    act(() => { fireEvent.click(lastHit); });
    expect(screen.getByTestId('market-chart-foot').textContent).toContain('Last 5 turns: 40 bought, 10 sold.');
    expect(screen.getByTestId('market-chart-foot').textContent).toContain('Point at a turn to see its trades.');
    // Arrow keys step through turns on the chart.
    act(() => { fireEvent.keyDown(svg, { key: 'ArrowLeft' }); });
    expect(screen.getByTestId('market-chart-foot').textContent).toContain('Last turn: 8.7 Gold (+0.6)');
  });

  it('keeps green/red for movement only when a material fell recently but stays above normal', () => {
    const client = new FixtureClient();
    client.load(coreFixture(marketState()));
    const view = client.view(0);
    useGame.setState({ ...useGame.getInitialState(), client, views: [view], seat: 0, humans: [0] });
    const steel = view.market!.find((m) => m.kind === 'Steel')!;
    const elevated = Math.round(steel.buy_price * 1.21);
    const higher = elevated + 50;
    const row: MarketView = {
      ...steel,
      q: 120,
      buy_price: elevated,
      sell_price: Math.round(elevated * 0.74),
      news: [{ turn: view.turn - 3, from: higher, to: elevated, trades: [[1, -20]] }],
    };
    const { container } = render(
      <>
        <Price row={row} turn={view.turn} />
        <MarketSparkline row={row} turn={view.turn} />
        <MarketPriceChart view={view} row={row} />
      </>,
    );
    // Sparkline reflects recent downward movement (red); Price shows neutral labelled percentage over normal without a green delta.
    expect(screen.getByTestId('market-spark-Steel').classList.contains('down')).toBe(true);
    expect(container.querySelector('.market-moved')).toBeNull();
    expect(container.querySelector('.market-price-cell .market-delta')).toBeNull();
    const vsNorm = container.querySelector('.market-vs-normal')!;
    expect(vsNorm.textContent).toBe('21% over');
    expect(vsNorm.getAttribute('aria-label')).toBe('21% above normal');
    expect(screen.getByTestId('market-vs-base').classList.contains('flat')).toBe(true);
  });

  it('uses singular turn wording on turn 2 with no trades', () => {
    const client = new FixtureClient();
    client.load(coreFixture(marketState()));
    const view = { ...client.view(0), turn: 2 };
    useGame.setState({ ...useGame.getInitialState(), client, views: [view], seat: 0, humans: [0] });
    const iron = view.market!.find((m) => m.kind === 'Iron')!;
    const row: MarketView = { ...iron, q: 0, news: [] };
    render(<MarketPriceChart view={view} row={row} />);
    expect(screen.getByTestId('market-chart').textContent).toContain('Price history (1 turn)');
    expect(screen.getByTestId('market-chart-foot').textContent).toBe('No trades in the last 1 turn.');
  });

  it('uses plain wording for 5-turn move badges and unmet empires', () => {
    const client = new FixtureClient();
    client.load(coreFixture(marketState()));
    const view = client.view(0);
    useGame.setState({ ...useGame.getInitialState(), client, views: [view], seat: 0, humans: [0] });
    const iron = view.market!.find((m) => m.kind === 'Iron')!;
    const row: MarketView = {
      ...iron,
      buy_price: 510,
      sell_price: 377,
      news: [{ turn: view.turn - 3, from: 460, to: 510, trades: [[null, 20]] }],
    };
    const { container } = render(<MarketPriceChart view={view} row={row} />);
    expect(screen.getByTestId('market-move-badge').textContent).toBe('▲ +0.5 in 5 turns');
    const hits = container.querySelectorAll('.market-hit');
    act(() => { fireEvent.click(hits[hits.length - 3]!); });
    expect(screen.getByTestId('market-chart-foot').textContent).toContain('An empire you have not met bought 20');
  });

  it('shows red falling arrow and delta when price dropped', () => {
    const row: MarketView = {
      kind: 'Coal',
      q: -60,
      buy_price: 615,
      sell_price: 454,
      can_sell: 40,
      news: [{ turn: 119, from: 665, to: 615, trades: [[1, -40]] }],
    };
    const { container } = render(<Price row={row} turn={120} />);
    const arrow = container.querySelector('.market-moved')!;
    expect(arrow.classList.contains('down')).toBe(true);
    expect(arrow.getAttribute('aria-label')).toBe('Fell last turn');
    expect(container.querySelector('.market-delta.down')!.textContent).toBe('−0.5');
  });
});
