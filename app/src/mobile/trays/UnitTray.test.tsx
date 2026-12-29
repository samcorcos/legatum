// @vitest-environment happy-dom
import { act } from 'react';
import { cleanup, fireEvent, render } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../../test/fixtureEngine';
import { HORSE_MOUNTED, NO_CLASS_BONUS, UNIT_STATS } from '../../data';
import { Game } from '../../engineGame';
import { tileIndex } from '../../hex';
import { useGame } from '../../store';
import type { PlayerView, UnitKind, UnitView } from '../../types';
import { classRule } from '../../unitNotes';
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

it("the page names Siege once in the reason it can't be added", () => {
  const { unit, v } = busy();
  const none = { resource: 'Iron', revealed: true, revealed_by: null, supplied: { total: 0, parts: [] }, used: { total: 0, parts: [] }, idle: [], held: [], spare: 0 };
  const used = { ...none, supplied: { total: 2, parts: [['Iron near Bern', 2]] }, used: { total: 2, parts: [['Pikeman ×2', 2]] } };
  const lines = [
    ['Siege: needs 1 Iron: you have none yet. Bring an Iron deposit inside your borders.', 'Siege needs 1 Iron. You have no Iron: bring an Iron deposit inside your borders.', none],
    ['Siege: no Iron to spare: all 2 of your Iron are in use. Bring another Iron deposit inside your borders, or build a Mine on one for +1 Iron.', 'Siege needs 1 Iron. No spare Iron (2 in use): claim another Iron deposit or build a Mine on one (+1 Iron).', used],
    ['Siege is equipped only in your own territory', 'Siege is equipped only in your own territory.', none],
  ] as const;
  for (const [blocker, line, supply] of lines) {
    render(<UnitPage unit={{ ...unit, siege_offer: { ...unit.siege_offer!, blocker } }} view={{ ...v, supply: [supply] } as unknown as PlayerView} onClose={() => {}} />);
    const rules = document.querySelector('[data-testid="unit-rules"]')!.textContent!;
    expect(rules).toContain(line);
    expect(rules).not.toMatch(/Siege: siege/i);
    cleanup();
  }
});

it('one shortage that blocks the upgrade and Siege is said once, with no Mine to build when you have no deposit', () => {
  const { unit, v } = busy();
  const none = { resource: 'Iron', revealed: true, revealed_by: null, supplied: { total: 0, parts: [] }, used: { total: 0, parts: [] }, idle: [], held: [], spare: 0 };
  const why = 'Needs 1 Iron: you have none yet. Bring an Iron deposit inside your borders.';
  const spearman: UnitView = { ...unit, kind: 'Spearman', upgrade_to: 'Phalangite', upgrade_cost: 0, upgrade_need: 'Iron', upgrade_supply_blocker: why };
  const tiles = v.tiles.map((t, i) => (i === tileIndex(unit.pos, v.width, v.height) ? { ...t, owner: v.me } : t));
  const known = [...v.research.known, UNIT_STATS.Phalangite.requires!];
  const at = { ...v, tiles, research: { ...v.research, known }, supply: [none] } as unknown as PlayerView;
  const rules = (siege: string | null) => {
    cleanup();
    render(<UnitPage unit={{ ...spearman, siege_offer: siege ? { ...unit.siege_offer!, blocker: siege } : null }} view={at} onClose={() => {}} />);
    return document.querySelector('[data-testid="unit-rules"]')!.textContent!;
  };
  const both = rules(`Siege: ${why[0]!.toLowerCase()}${why.slice(1)}`);
  expect(both).toContain('Siege and the upgrade to Phalangite each need 1 Iron. You have no Iron: bring an Iron deposit inside your borders.');
  expect(both.match(/Iron deposit/g)).toHaveLength(1);
  expect(both).not.toContain('Mine');
  expect(rules(null)).toContain('The upgrade to Phalangite needs 1 Iron. You have no Iron: bring an Iron deposit inside your borders.');
});

it("a rider's page explains Harrying once", () => {
  const { unit, v } = busy();
  for (const kind of HORSE_MOUNTED) {
    cleanup();
    render(<UnitPage unit={{ ...unit, kind }} view={v} onClose={() => {}} />);
    expect(document.querySelector('[data-testid="unit-rules"]')!.textContent!.match(/Harrying/g), kind).toHaveLength(1);
  }
});

it('Rome: a Colonia veteran is told once to heal, then that no site is known', () => {
  const { unit: base, v } = busy();
  const page = (hp: number, sites: { colonia: boolean }[]) => {
    const unit: UnitView = { ...base, kind: 'Spearman', level: 3, hp, siege_offer: null };
    vi.spyOn(Game, 'settlement_sites').mockReturnValue(JSON.stringify(sites));
    const at = { ...v, units: v.units.map((u) => (u.id === unit.id ? unit : u)),
      players: v.players.map((p) => (p.id === v.me ? { ...p, faction: 'Rome' as const } : p)),
      actions: { ...v.actions, colonia: { level: 3, best: 3, founders: [unit.id] } } } as PlayerView;
    render(<UnitPage unit={unit} view={at} onClose={() => {}} />);
    const text = document.querySelector('[data-testid="unit-rules"]')!.textContent!;
    cleanup();
    return text;
  };
  const wounded = page(55, []);
  expect(wounded).toContain('Can found your Colonia Victrix once at full health.');
  expect(wounded.match(/full health/g)).toHaveLength(1);
  expect(page(100, [])).toContain("Colonia Victrix. No site known yet: it must be within 2 tiles of a rival's land.");
  expect(page(100, [{ colonia: true }])).toContain('Colonia Victrix: the Settle lens rings the sites.');
});

it('draws a bonus move in gilt, apart from the ink moves of the allowance', () => {
  const { unit, v } = busy();
  const here = tileIndex(unit.pos, v.width, v.height);
  const tiles = v.tiles.map((t, i) => (i === here ? { ...t, road: 1 } : t));
  render(<UnitTray unit={{ ...unit, max_moves: 2 }} view={{ ...v, tiles }} onMore={() => {}} />);
  expect(document.querySelectorAll('.move-pips i.on')).toHaveLength(2);
  expect(document.querySelectorAll('.move-pips i.bonus')).toHaveLength(1);
});

it("a rival's unit names its class, with the class rule behind a tap", () => {
  const foe = view.players.find((p) => p.team !== view.team)!;
  const own = view.units.find((u) => u.owner === view.me && u.military && u.kind !== 'Scout')!;
  const line = (kind: UnitKind, military = true) => {
    cleanup();
    const rival: UnitView = { ...own, id: 9_999, owner: foe.id, kind, military };
    const v = { ...view, units: [...view.units, rival] };
    act(() => { useGame.setState({ views: [v] }); });
    render(<UnitTray unit={rival} view={v} onMore={() => {}} />);
    return document.querySelector('.m-line')!;
  };
  expect(line('Spearman').textContent).toBe(`Melee line · ${UNIT_STATS.Spearman.blurb}`);
  // Every World War class says the same rule, a ranged unit's included.
  for (const kind of ['Infantry', 'Tank', 'Artillery'] as const) {
    expect(line(kind).textContent).toBe(`${classRule(kind)!.name} · ${UNIT_STATS[kind].blurb}`);
    const tag = document.querySelector('.m-line .tip-trigger')!;
    fireEvent.click(tag);
    expect(document.getElementById(tag.getAttribute('aria-describedby')!)?.textContent).toContain(NO_CLASS_BONUS);
  }
  expect(line('Settler', false).textContent).toBe(UNIT_STATS.Settler.blurb);
});

it('keeps the Cancel order orb visible on a busy unit with a queued order', () => {
  const { unit, v } = busy();
  act(() => {
    useGame.setState({ orders: [[{ type: 'SkipUnit', unit: unit.id }]] });
  });
  render(<UnitTray unit={unit} view={v} onMore={() => {}} />);
  const shown = orbs(document);
  expect(shown).toContain('cancel');
  expect(shown.at(-1)).toBe('more');
  expect(shown.length).toBeLessThanOrEqual(5);
});
