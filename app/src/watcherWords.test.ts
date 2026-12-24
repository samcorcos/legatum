// @vitest-environment happy-dom
// Someone who only watches owns nothing: the tile card and the phone's city tray name each empire, never "you" or "your".
import { act, createElement, type ReactElement } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { unseated } from './capitalMark';
import { goalCityLine } from './goalCities';
import { CityLookTray } from './mobile/trays/CityLookTray';
import { useGame } from './store';
import type { CityView, PlayerView } from './types';
import { TileCard } from './ui/TileCard';

const YOU = /\byou(r|rs)?\b|teammate|\b(take|grow|clear|move) (it|a|the)\b/i;
const hex = { q: 1, r: 1 };
const city = (extra: Partial<CityView> = {}) => ({
  id: 1, name: 'Bern', owner: 0, founder: 0, pos: hex, visible: true, population: 4, strength: 12, hp: 200, max_hp: 200,
  is_capital: true, original_capital: true, original_capital_of: 0, detail: null, ...extra,
}) as unknown as CityView;
const view = (tile: object, extra: object = {}) => ({
  me: 0, team: 0, width: 4, height: 4, turn: 5,
  tiles: Array.from({ length: 16 }, () => ({ explored: true, visible: true, terrain: 'Hills', ruin: false, owner: null, ...tile })),
  units: [], cities: [], supply: [{ resource: 'Iron', supply: 0, used: 1, lacked: true }],
  players: [{ id: 0, team: 0, faction: 'Celts', name: 'Ada', alive: true, vp: 0 }, { id: 1, team: 0, faction: 'Rome', name: 'Bo', alive: true, vp: 0 }], ...extra,
}) as unknown as PlayerView;

async function text(node: ReactElement): Promise<string> {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  await act(async () => root.render(node));
  // Text nodes are joined with spaces, so a word never runs into the one before it.
  const walk = document.createTreeWalker(host, NodeFilter.SHOW_TEXT);
  const parts: string[] = [];
  while (walk.nextNode()) parts.push(walk.currentNode.textContent!);
  const out = parts.join(' ');
  await act(async () => root.unmount());
  return out;
}
const watch = (active: boolean) => useGame.setState((s) => ({ observer: { ...s.observer, active } }));
afterEach(() => { watch(false); document.body.innerHTML = ''; vi.unstubAllGlobals(); });

describe('words for someone who only watches', () => {
  const tiles: [string, PlayerView][] = [
    ['an unclaimed wonder', view({ wonder: 'Uluru' })],
    ['a wonder in a city', view({ wonder: 'Uluru', owner: 0 }, { cities: [city({ detail: { territory: [hex], yields: { sources: [] } } } as unknown as Partial<CityView>)] })],
    ['an unclaimed deposit', view({ resource: 'Iron' }, { research: { known: [] } })],
    ['a deposit an empire holds', view({ resource: 'Iron', owner: 0 }, { research: { known: [] } })],
    ['a camp', view({}, { barbarian_camps: [{ pos: hex, visible: true }] })],
    ['an original capital', view({ owner: 0 }, { cities: [city()] })],
  ];
  it.each(tiles)('tile card: %s', async (_name, v) => {
    watch(true);
    expect(await text(createElement(TileCard, { view: v, hex }))).not.toMatch(YOU);
  });

  it('phone city tray: the empire and the capital, for a city and for its ally\'s', async () => {
    for (const owner of [0, 1]) {
      const c = city({ owner, original_capital_of: owner });
      const v = view({ owner }, { cities: [c] });
      watch(true);
      const seen = await text(createElement(CityLookTray, { city: c, view: v }));
      expect(seen).toContain(owner ? 'Rome' : 'Celts');
      expect(seen).toContain('Original capital: 1 VP to a rival who holds it');
      expect(seen).not.toMatch(YOU);
      watch(false);
      expect(await text(createElement(CityLookTray, { city: c, view: v }))).toMatch(YOU);
    }
  });

  it('a goal city names its holder', () => {
    const g = { kind: 'colonia' as const, of: 1, holder: 0, city: 1, name: 'Ostia', at: hex };
    expect(goalCityLine(unseated(view({})), g as never)).toBe("Rome's Colonia Victrix: the Celts score 2 VP while holding it.");
  });
});
