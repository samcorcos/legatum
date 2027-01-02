// @vitest-environment happy-dom
import { beforeEach, expect, it, vi } from 'vitest';
import { registerMapCamera } from '../map/camera';
import { resetPanel, useEmpirePanel } from '../map/empirePanelShown';
import { forgetWholeMap, useWholeMap } from '../map/wholeMap';
import { useGame } from '../store';
import { citiesFixture } from '../test/citiesFixture';
import { viewFromFixture } from '../test/fixtureEngine';
import { destinations, searchDestinations } from './commandDestinations';

beforeEach(() => {
  resetPanel();
  const view = viewFromFixture(citiesFixture(), 0);
  view.diplomacy = { ...view.diplomacy, legacy: false, deals: true, met: [], relations: [] };
  useGame.setState({ ...useGame.getInitialState(), views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
});
const find = (q: string) => searchDestinations(destinations(useGame.getState(), vi.fn(), vi.fn()), q);

const shown = () => useEmpirePanel.getState();

it('opens each section directly, including Trade after viewing an empire', () => {
  for (const [q, section, more] of [['trade', 'Trade', {}], ['buy materials', 'Trade', { side: 'buy' }], ['sell materials', 'Trade', { side: 'sell' }], ['relations', 'Diplomacy', { relations: true }], ['empires', 'Diplomacy', {}], ['army', 'Army', {}], ['cities', 'Cities', {}]] as const) {
    find(q)[0].go();
    expect(shown(), q).toMatchObject({ beside: true, section, ...more });
    expect(useGame.getState()).toMatchObject({ diplomacyOpen: false, citiesOpen: false });
  }
});

it('opens the world market where the game has one', () => {
  find('world market')[0].go();
  expect(shown()).toMatchObject({ beside: true, section: 'Trade' });
  const view = useGame.getState().views![0]!;
  useGame.setState({ views: [{ ...view, market: undefined }] });
  expect(find('world market')[0]?.label).not.toBe('Trade');
  // The Inca use no Gold. They trade in deals.
  useGame.setState({ views: [{ ...view, players: view.players.map((p) => (p.id === view.me ? { ...p, faction: 'Inca' } : p)) }] });
  expect(find('world market')[0]?.label).not.toBe('Trade');
  expect(find('trade')[0].label).toBe('Trade');
});

it('limits names to known cities and met empires and ranks exact names before partial ones', () => {
  const view = useGame.getState().views![0];
  // A Mongol unit to look up is the Guide's, whoever is in this game: it is not a sign of them.
  const places = (q: string) => find(q).filter((r) => !r.topic);
  expect(places('mongols')).toEqual([]);
  expect(places('rome')).toEqual([]);
  view.cities[0].name = 'Róme';
  view.cities[1].name = 'Rome II';
  expect(places(' ROME ').map((r) => r.label)).toEqual(['Róme', 'Rome II']);
  view.diplomacy.met = [1];
  expect(find('mongols')[0].detail).toContain('Empire');
  find('mongols')[0].go();
  expect(useGame.getState()).toMatchObject({ diplomacyTeam: 1 });
  expect(shown()).toMatchObject({ beside: true, section: 'Diplomacy' });
  view.players.find((p) => p.team === 1)!.faction = 'Rome';
  expect(find('rome').slice(0, 2).map((r) => r.detail)).toEqual([expect.stringContaining('city'), 'Empire · Diplomacy']);
});

it('falls back to Diplomacy where nothing can be traded', () => {
  const view = useGame.getState().views![0]!;
  view.diplomacy.deals = false; view.market = undefined;
  expect(find('trade')[0].label).toBe('Diplomacy');
});

it('shows the whole map, then offers the way back, and leaves it to Fit in an AI vs AI match', () => {
  const wholeMap = vi.fn();
  const unregister = registerMapCamera({ viewport: () => ({ x: 0, y: 0, zoom: 1, w: 0, h: 0 }), center: () => {}, wholeMap });
  try {
    find('whole map')[0].go();
    expect(wholeMap).toHaveBeenCalledOnce();
    useWholeMap.setState({ on: true });
    expect(find('whole map').map((r) => r.label)).toContain('Go back on the map');
    useGame.setState({ observer: { ...useGame.getState().observer, active: true } });
    expect(find('whole map').map((r) => r.label)).not.toContain('Go back on the map');
  } finally { unregister(); forgetWholeMap(); }
});
