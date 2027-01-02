// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, expect, it, vi } from 'vitest';
import { MeetingTakeover } from './celebrate/MeetingTakeover';
import type { Moment } from './celebrate/moments';
import { TECH_NAME, builtItemName, itemDescription, itemName, itemSummary, showPeoplesRules, specialUnitEdge, specialUnitName } from './data';
import { comparedItems, pieceComparison } from './pieceCompare';
import { historyOf, peopleReading } from './historyLookup';
import { UNIT_HISTORY, unitInGame } from './unitHistory';
import { itemCosts, unitSupplyLine } from './resources';
import { unitArtSlug } from './unitArt';
import { projectedPopulationForRaze } from './razeLosses';
import { useGame } from './store';
import { FactionSheetView } from './ui/FactionPicker';
import type { PlayerView, ProductionItem, ProductionOption } from './types';

// Russia's Conscript (#5308), only under "New rules for peoples".
const musketman: ProductionItem = { kind: 'Unit', unit: 'Musketman' }, cavalry: ProductionItem = { kind: 'Unit', unit: 'Cavalry' };
afterEach(() => showPeoplesRules(false));

it('names the Conscript for Russia only while the rules are on', () => {
  const names = () => [itemName(musketman, 'Russia'), itemName(cavalry, 'Russia'), specialUnitName('Russia'), itemName(musketman, 'Rome'), unitArtSlug('Musketman', 'Russia'), unitArtSlug('Cavalry', 'Russia')];
  const off = ['Musketman', 'Cossack', 'Cossack', 'Musketman', 'musketman', 'cossack'];
  expect(names()).toEqual(off);
  showPeoplesRules(true);
  expect(names()).toEqual(['Conscript', 'Cavalry', 'Conscript', 'Musketman', 'musketman', 'cavalry']);
  expect(builtItemName(musketman, 'Russia')).toBe('2 Conscripts');
  expect(builtItemName(musketman, 'Rome')).toBe('Musketman');
  showPeoplesRules(false);
  expect(names()).toEqual(off);
  expect(builtItemName(musketman, 'Russia')).toBe('Musketman');
});

it('says what a build gives and takes, and nothing of the Cossack', () => {
  expect(pieceComparison('Russia', cavalry)?.name).toBe('Cossack');
  expect(pieceComparison('Russia', musketman)).toBeNull();
  expect(peopleReading('Russia').related).toContain('History of the Cossack');
  const standard = itemSummary(cavalry, 'Russia');
  showPeoplesRules(true);
  expect(itemSummary(musketman, 'Russia')).toBe('One build or purchase gives two');
  expect(itemSummary(cavalry, 'Russia')).not.toBe(standard);
  expect(pieceComparison('Russia', cavalry)).toBeNull();
  expect(pieceComparison('Russia', musketman)).toMatchObject({ name: 'Conscript', against: 'Musketman', diffs: [] });
  expect(comparedItems('Russia')).toContainEqual(musketman);
  expect(specialUnitEdge('Russia')).toContain('gives two, for 2 population');
  expect(itemDescription({ kind: 'Building', building: 'Mill' }, 'Russia')).not.toContain('Cossack');
  expect(unitInGame('Musketman', 'Russia', true)).toContain('Your people train the Conscript instead. One build or purchase gives two');
  expect(peopleReading('Russia').related?.join()).not.toContain('Cossack');
  // No article of its own yet: the Musketman's.
  expect(historyOf(musketman, 'Russia')).toBe(UNIT_HISTORY.Musketman);
});

it('shows the Conscript on the faction sheet of a game with the rules on', () => {
  const sheet = (on: boolean) => renderToStaticMarkup(<FactionSheetView faction="Russia" sheetId="s" peoplesTest={on} />);
  expect(sheet(false)).toContain('Cossack');
  expect(sheet(false)).not.toContain('Conscript<');
  expect(sheet(true)).toContain('Conscript<');
  expect(sheet(true)).not.toContain('Cossack');
  // New games have Industry, where the Musketman comes with Pike and Shot.
  expect(sheet(true)).toContain(`Needs ${TECH_NAME.PikeAndShot}.`);
  expect(sheet(true)).not.toContain('Needs Gunpowder');
});

it('counts two lots of materials, and two people when a razed city buys or finishes them', () => {
  const view = (on: boolean, faction = 'Russia') => ({
    me: 0, players: [{ id: 0, faction }], industry: {}, rule_experiments: { industry: true, ...(on ? { peoples_test: true } : {}) },
  }) as unknown as PlayerView;
  const amounts = (v: PlayerView) => itemCosts(v, musketman).map((c) => c.amount);
  const one = amounts(view(false));
  expect(one.length).toBeGreaterThan(0);
  expect(amounts(view(true))).toEqual(one.map((n) => n * 2));
  expect(amounts(view(true, 'Rome'))).toEqual(one);
  // Watching another empire's city, its owner decides, not the viewer.
  expect(itemCosts(view(true, 'Rome'), musketman, 'Russia').map((c) => c.amount)).toEqual(one.map((n) => n * 2));
  expect(itemCosts(view(true), musketman, 'Rome').map((c) => c.amount)).toEqual(one);
  const line = (faction: 'Russia' | 'Rome') => unitSupplyLine('Musketman', true, faction, { canBuy: true });
  expect(line('Russia')).toBe(`Costs ${one[0]} Munitions.`);
  showPeoplesRules(true);
  expect(line('Russia')).toBe(`Costs ${one[0]! * 2} Munitions.`);
  expect(line('Rome')).toBe(`Costs ${one[0]} Munitions.`);

  const option = (units?: number) => ({ item: musketman, consumes_population: true, turns: 1, cost: 10, ...(units ? { units } : {}) }) as unknown as ProductionOption;
  const city = (population: number, units?: number, producing: ProductionItem | null = null) =>
    ({ id: 1, population, occupation_lock: null, detail: { options: [option(units)], producing, resistance: 0 } }) as unknown as Parameters<typeof projectedPopulationForRaze>[0];
  const buy = [{ type: 'BuyItem' as const, city: 1, item: musketman }];
  expect(projectedPopulationForRaze(city(3), buy)).toBe(2);
  expect(projectedPopulationForRaze(city(3, 2), buy)).toBe(1);
  expect(projectedPopulationForRaze(city(2, 2), buy)).toBe(2);
  expect(projectedPopulationForRaze(city(3, 2, musketman))).toBe(1);
  expect(projectedPopulationForRaze(city(2, 2, musketman))).toBe(2);
  expect(projectedPopulationForRaze(city(3, undefined, musketman))).toBe(2);
});

it('warns a rival who meets Russia about Cossacks only when Russia has them', () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  const moment = { id: 'm', tier: 'major', meeting: { team: 1, members: [{ id: 1, faction: 'Russia' }], where: null } } as unknown as Moment;
  const text = (on: boolean) => {
    const player = (id: number, faction: string) => ({ id, team: id, faction, name: faction, alive: true, vp: 0, cities: 1 });
    const view = { turn: 9, me: 0, team: 0, players: [player(0, 'Rome'), player(1, 'Russia')], cities: [], units: [], diplomacy: { met: [1], relations: [] }, rule_experiments: on ? { peoples_test: true } : {} } as unknown as PlayerView;
    useGame.setState({ views: [view], seat: 0 });
    const host = document.body.appendChild(document.createElement('div')), root = createRoot(host);
    act(() => root.render(<MeetingTakeover moment={moment} dismiss={() => {}} />));
    const counter = host.querySelector('.mt-counter')!.textContent!;
    act(() => root.unmount());
    host.remove();
    return counter;
  };
  expect(text(false)).toContain('Cossacks');
  expect(text(true)).toContain('To face them: Strike frontier cities');
  expect(text(true)).not.toContain('Cossacks');
});
