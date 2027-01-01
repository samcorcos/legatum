// @vitest-environment happy-dom
// The Settle hover in plain words (user, 2026-10-17: "I don't understand what this settler view is trying to tell me").
// A sentence first, the key numbers, then the relative line; the arithmetic is behind a Details toggle.
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import type { SettlementSite } from '../types';
import { auditBlocks } from '../test/textArtifacts';
import { SettlementCard, SettlementDetails } from './SettlementCard';

afterEach(() => { document.body.innerHTML = ''; vi.unstubAllGlobals(); });

function mount(node: React.ReactNode) {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.body.appendChild(document.createElement('div'));
  const root = createRoot(host);
  act(() => root.render(node));
  return { host, unmount: () => act(() => root.unmount()) };
}

const site = {
  pos: { q: 2, r: 2 }, score: 212, quality: 214, band: 'Great', rank: 1, travel_turns: 3, threats: 0,
  potential_yields: { food: 23, production: 36, gold: 0, science: 0 }, center_yields: { food: 2, production: 1, gold: 0, science: 0 }, terrain_bonus: {}, ring_one: [],
  resources: [{ resource: 'Wheat', distance: 3 }], wonders: [], foreign_tiles: 0, own_border_tiles: 0, nearest_city: 5, defense_bonus: 3, unknown_tiles: 0, border_risk: false,
  breakdown: [{ label: 'Travel', value: -2 }],
} as unknown as SettlementSite;

it('leads with one plain sentence, then the key numbers, then the route', () => {
  const { host, unmount } = mount(<SettlementCard site={site} anchor={{ x: 0, y: 0 } as never} />);
  const text = host.querySelector('.settlement-card')!.textContent!;
  expect(host.querySelector('[data-settle-band]')!.textContent).toBe('Great spot for a city: plenty of Food and Production nearby, Wheat 3 tiles away and the terrain gives units here +3 defence.');
  expect(host.querySelector('[data-settle-line="land"]')!.textContent).toMatch(/^Nearby land: \+23 .*Food.*\+36 .*Production/s);
  expect(host.querySelector('[data-settle-route]')!.textContent).toBe('Best spot · 3 turns away');
  // Order on the card: sentence, numbers, route.
  const order = ['spot for a city', 'Nearby land', 'Best spot'].map((w) => text.indexOf(w));
  expect([...order].sort((a, b) => a - b)).toEqual(order);
  expect(host.querySelector('.settlement-math, .settlement-breakdown')).toBeNull();
  expect(text).not.toMatch(/points|outer ring|×|quality|\bhex/i);
  expect(auditBlocks('settle hover', [text])).toEqual([]);
  unmount();
});

it('keeps every weight and point behind a closed Details toggle', () => {
  const { host, unmount } = mount(<SettlementDetails site={site} />);
  const details = host.querySelector<HTMLDetailsElement>('.settlement-breakdown')!;
  expect(details.open).toBe(false);
  expect(details.querySelector('summary')!.textContent).toBe('Details');
  expect(details.textContent).toContain('outer ring at half');
  expect(details.textContent).toContain('Site quality: 214 (Great');
  // Outside the toggle the card is as plain as the hover.
  const outside = [...host.children].flatMap((el) => el.matches('.settlement-breakdown') ? [] : [el.textContent ?? '']).join(' ');
  expect(outside).not.toMatch(/outer ring|×|points/);
  unmount();
});

it('measures in tiles in Details too, and counts one turn as one', () => {
  const near = mount(<SettlementDetails site={{ ...site, travel_turns: 1 } as SettlementSite} />);
  const text = near.host.querySelector('.settlement-breakdown')!.textContent!;
  expect(text).toContain('5 tiles to your nearest city · 1 travel turn');
  expect(text).not.toMatch(/\bhex|1 travel turns/i);
  near.unmount();
});

it('counts one enemy unit and one tile as one', () => {
  const one = { ...site, threats: 1, unknown_tiles: 1, foreign_tiles: 1, ring_one: [{ pos: { q: 3, r: 2 }, terrain: 'Plains', yields: { food: 1, production: 1, gold: 0, science: 0 } }] } as unknown as SettlementSite;
  const { host, unmount } = mount(<SettlementDetails site={one} />);
  const text = host.querySelector('.settlement-breakdown')!.textContent!;
  expect(text).toContain('1 known enemy unit can attack here next turn.');
  expect(text).toContain('1 unknown tile within 3.');
  expect(text).toContain('1 foreign tile.');
  expect(text).toContain('1 tile worked from turn one');
  unmount();
});

it('keeps unseen-city risk in the hover and click-through heading', () => {
  const risky = { ...site, border_risk: true } as SettlementSite;
  const hover = mount(<SettlementCard site={risky} anchor={{ x: 0, y: 0 } as never} />);
  expect(hover.host.querySelector('[data-settle-band]')?.textContent).toMatch(/^Great spot for a city \(unconfirmed\):/);
  hover.unmount();
  const clickThrough = mount(<SettlementDetails site={risky} />);
  expect(clickThrough.host.querySelector('[data-settle-band]')?.textContent).toMatch(/^Great spot for a city \(unconfirmed\):/);
  clickThrough.unmount();
});

it('shows what a wonder adds to a city that owns it from the start, and the percentage for one it must grow to', () => {
  const near = { ...site, wonders: [{ wonder: 'VictoriaFalls', distance: 1, value: 9 }, { wonder: 'Uluru', distance: 3, value: 3 }], founding: { wonders: [['VictoriaFalls', { food: 2, production: 0, gold: 0, science: 0 }]] } } as unknown as SettlementSite;
  const { host, unmount } = mount(<SettlementDetails site={near} />);
  const rows = [...host.querySelectorAll('[data-testid="settle-wonders"] li')].map((li) => li.textContent!.trim());
  expect(rows[0]).toBe('Victoria Falls 1 tile away: +25% Food (+2 at first)');
  expect(rows[1]).toBe('Uluru 3 tiles away: the owning city gets +25% Gold');
  unmount();
});

it('says a known zero, never calls Egypt’s Food Production, and says when a wonder is useless to a people', () => {
  const rows = (faction: string, wonder: string, yields: object | null) => {
    const near = { ...site, wonders: [{ wonder, distance: 1, value: 9 }], founding: yields && { wonders: [[wonder, { food: 0, production: 0, gold: 0, science: 0, ...yields }]] } } as unknown as SettlementSite;
    const { host, unmount } = mount(<SettlementDetails site={near} faction={faction} />);
    const text = host.querySelector('[data-testid="settle-wonders"] li')!.textContent!.trim();
    unmount();
    return text.replace(/^.*? away: /, '');
  };
  expect(rows('Athens', 'MountFuji', {})).toBe('+25% Science (no extra Science at first)');
  expect(rows('Egypt', 'VictoriaFalls', { food: 6 })).toBe('+25% Food (+6 Food or build progress at first)');
  expect(rows('Egypt', 'GiantsCauseway', {})).toBe('your cities make no Production, so it adds nothing');
  expect(rows('Inca', 'Uluru', null)).toBe('your cities make no Gold, so it adds nothing');
});
