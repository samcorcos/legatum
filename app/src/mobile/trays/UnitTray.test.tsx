// @vitest-environment happy-dom
import { act } from 'react';
import { cleanup, render } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../../test/fixtureEngine';
import { tileIndex } from '../../hex';
import { useGame } from '../../store';
import type { PlayerView, UnitView } from '../../types';
import { UnitPage } from '../pages/UnitPage';
import { UnitTray } from './UnitTray';

let view: PlayerView;
beforeEach(async () => {
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }));
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('4545', 'Athens', 'India', 'Ada', 'Bo'));
  view = client.view(0);
  act(() => {
    useGame.setState(useGame.getInitialState(), true);
    useGame.setState({ client, views: [view], seat: 0, humans: [view.me], orders: [[]], errors: [[]], ready: [false] });
  });
});
afterEach(() => { cleanup(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });

/** A hurt unit that could pillage and take the siege upgrade: more orders than the tray's four. */
function busy(): { unit: UnitView; v: PlayerView } {
  const original = view.units.find((u) => u.owner === view.me && u.military && u.kind !== 'Scout')!;
  const unit: UnitView = { ...original, hp: 55, promotion_choices: null, pillage: { improvement: 'Farm', heal: 0, gold: 30 },
    siege_offer: { price: { total: 40, lines: [] } as never, blocker: null } };
  const v = { ...view, units: view.units.map((u) => (u.id === unit.id ? unit : u)) };
  act(() => { useGame.setState({ views: [v] }); useGame.getState().select({ kind: 'unit', id: unit.id }); });
  return { unit, v };
}
const orbs = (root: ParentNode) => [...root.querySelectorAll<HTMLElement>('[data-advisor-action]')].map((b) => b.dataset.advisorAction);

it("a busy unit's tray keeps Fortify and Skip turn; a blocked order is no orb on its page, only a sentence", () => {
  const { unit, v } = busy();
  render(<UnitTray unit={unit} view={v} onMore={() => {}} />);
  const tray = orbs(document);
  expect(tray).toEqual(['heal', 'pillage', 'fortify', 'skip', 'more']);
  cleanup();
  render(<UnitPage unit={unit} view={v} onClose={() => {}} />);
  // Move first, then what did not fit; the Siege it cannot take yet is not offered, and the rules text says why.
  expect(orbs(document.querySelector('[data-testid="unit-more-orders"]')!)).toEqual(['move', 'explore']);
  expect(document.querySelector('[data-testid="unit-rules"]')?.textContent).toMatch(/Siege: \w/);
});

it('draws a bonus move in gilt, apart from the ink moves of the allowance', () => {
  const { unit, v } = busy();
  const here = tileIndex(unit.pos, v.width, v.height);
  const tiles = v.tiles.map((t, i) => (i === here ? { ...t, road: 1 } : t));
  render(<UnitTray unit={{ ...unit, max_moves: 2 }} view={{ ...v, tiles }} onMore={() => {}} />);
  expect(document.querySelectorAll('.move-pips i.on')).toHaveLength(2);
  expect(document.querySelectorAll('.move-pips i.bonus')).toHaveLength(1);
});

it("a rival's unit says its class before what it is", () => {
  const foe = view.players.find((p) => p.team !== view.team)!;
  const rival: UnitView = { ...view.units.find((u) => u.owner === view.me && u.military && u.kind !== 'Scout')!, id: 9_999, owner: foe.id };
  const v = { ...view, units: [...view.units, rival] };
  act(() => { useGame.setState({ views: [v] }); });
  render(<UnitTray unit={rival} view={v} onMore={() => {}} />);
  expect(document.querySelector('.m-line')?.textContent).toMatch(/^(Melee line|Ranged|Mounted)\. \w/);
});
