// @vitest-environment happy-dom
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it } from 'vitest';
import { cityReach, supplyText } from './capitalSupply';
import { sheetPairs } from './factionSheets';
import { Settings } from './screens/lobby/Settings';
import { FactionSheetView } from './ui/FactionPicker';
import type { Lobby } from './lobby';
import { tileIndex } from './hex';
import { unworkedClaimIndexes } from './map/unworkedClaims';
import type { CityDetail, CityView, PlayerView } from './types';

const city = (id: number, name: string, capital_supply?: CityDetail['capital_supply']) =>
  ({ id, name, detail: { capital_supply } }) as CityView;

it('says what a city sends, and what the capital receives from each', () => {
  const nicaea = city(2, 'Nicaea', { to: { city: 1, food: 3, production: 7, road: true }, road_food: 0 });
  const capital = city(1, 'Constantinople', {
    from: [{ city: 2, food: 3, production: 7, road: true }, { city: 3, food: 0, production: 4 }], road_food: 1,
  });
  const view = { cities: [capital, nicaea, city(3, 'Trebizond')] };
  expect(supplyText(view, nicaea)?.line).toBe('Sends 7 Production and 3 Food to Constantinople each turn.');
  expect(supplyText(view, capital)).toEqual({
    line: 'Receives 11 Production and 4 Food from 2 cities each turn.',
    rows: ['Nicaea sends 7 Production and 3 Food.', 'Trebizond sends 4 Production and 0 Food (no road).', 'Roads add 1 Food.'],
  });
  expect(supplyText(view, city(4, 'Athens'))).toBeNull();
});

it('marks a tile five away as worked for Byzantium’s capital, unless the rule is off', () => {
  const near = { q: 9, r: 5 }, far = { q: 10, r: 5 }, beyond = { q: 11, r: 5 };
  const view = (ruleOff = false, is_capital = true, faction = 'Byzantium') => ({
    me: 0, players: [{ id: 0, faction }], rule_experiments: ruleOff ? { faction_rules_off: ['byzantium_capital_supply'] } : {},
    cities: [{ id: 1, owner: 0, is_capital, pos: { q: 5, r: 5 }, detail: { territory: [near, far, beyond] } }],
  }) as unknown as PlayerView;
  const striped = (v: PlayerView) => [near, far, beyond].map((h) => unworkedClaimIndexes(v, 40, 26).has(tileIndex(h, 40, 26)));
  expect(striped(view(false))).toEqual([false, false, true]);
  for (const v of [view(true), view(false, false), view(false, true, 'Rome')]) {
    expect(cityReach(v, v.cities[0]!)).toBe(3);
    expect(striped(v)).toEqual([true, true, true]);
  }
});

it('puts the standard Byzantium, Russia and Celts rules on their faction sheets', () => {
  const sheet = renderToStaticMarkup(<FactionSheetView faction="Byzantium" sheetId="s" />);
  expect(sheet).toContain('half the Production');
  expect(sheet).toContain('5 tiles away');
  const russia = sheetPairs('Russia').flatMap((p) => [p.strength, p.price]).join(' ');
  expect(russia).toMatch(/cost 75% less.*−20% combat/);
  expect(russia).not.toMatch(/half as much|−10%/);
  const celts = sheetPairs('Celts').flatMap((p) => [p.strength, p.price]).join(' ');
  expect(celts).toMatch(/Hire soldiers with Gold.*can’t train or buy soldiers/);
  expect(celts).not.toContain('6 Gold a turn');
});

it('does not offer a separate peoples toggle in the setup', () => {
  const lobby = { mode: 'host', slots: [], mapSize: 'Standard', seed: '42', difficulty: 'Hard' } as unknown as Lobby;
  const html = (l: Lobby, host = true) => renderToStaticMarkup(<Settings lobby={l} onChange={host ? () => {} : undefined} />);
  expect(html(lobby)).not.toContain('beta-toggle-peoples');
  expect(html(lobby, false)).not.toContain('beta-toggle-peoples');
});
