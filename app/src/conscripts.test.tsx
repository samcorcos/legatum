// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it, vi } from 'vitest';
import { MeetingTakeover } from './celebrate/MeetingTakeover';
import type { Moment } from './celebrate/moments';
import { TECH_NAME, builtItemName, itemDescription, itemName, itemSummary, specialUnitEdge, specialUnitName } from './data';
import { comparedItems, pieceComparison } from './pieceCompare';
import { historyOf, peopleReading } from './historyLookup';
import { unitInGame } from './unitHistory';
import { itemCosts, unitSupplyLine } from './resources';
import { unitArtSlug, unitCardUrl, unitMidUrl, unitMiniatureUrl, unitPanelUrl, unitThumbUrl } from './unitArt';
import { unitIntroId } from './celebrate/unitIntroModel';
import { filmUrl } from './celebrate/filmManifest';
import { projectedPopulationForRaze } from './razeLosses';
import { useGame } from './store';
import { FactionSheetView } from './ui/FactionPicker';
import type { PlayerView, ProductionItem, ProductionOption } from './types';

// Russia's Conscript (#5308, standard under #5343).
const musketman: ProductionItem = { kind: 'Unit', unit: 'Musketman' }, cavalry: ProductionItem = { kind: 'Unit', unit: 'Cavalry' };

it('names the Conscript for Russia and leaves Cavalry ordinary', () => {
  expect([
    itemName(musketman, 'Russia'),
    itemName(cavalry, 'Russia'),
    specialUnitName('Russia'),
    itemName(musketman, 'Rome'),
    unitArtSlug('Musketman', 'Russia'),
    unitArtSlug('Cavalry', 'Russia'),
  ]).toEqual(['Conscript', 'Cavalry', 'Conscript', 'Musketman', 'conscript', 'cavalry']);
  for (const url of [
    unitThumbUrl('Musketman', 'Russia'),
    unitMidUrl('Musketman', 'Russia'),
    unitMiniatureUrl('Musketman', 'Russia'),
    unitCardUrl('Musketman', 'Russia'),
    unitPanelUrl('Musketman', 'Russia'),
  ]) expect(url, 'conscript art').toBeTruthy();
  expect(unitMiniatureUrl('Musketman', 'Russia')).not.toBe(unitMiniatureUrl('Musketman', 'Rome'));
  expect(unitIntroId('Musketman', 'Russia')).toBe('conscript');
  expect(filmUrl('unit/conscript')).toBeNull();
  expect(filmUrl('unit/musketman')).toBeTruthy();
  expect(builtItemName(musketman, 'Russia')).toBe('2 Conscripts');
  expect(builtItemName(musketman, 'Rome')).toBe('Musketman');
});

it('says what a build gives and takes, and nothing of the Cossack', () => {
  expect(itemSummary(musketman, 'Russia')).toBe('One build or purchase gives two');
  expect(itemSummary(cavalry, 'Russia')).toBe(itemSummary(cavalry, 'Rome'));
  expect(pieceComparison('Russia', cavalry)).toBeNull();
  expect(pieceComparison('Russia', musketman)).toMatchObject({
    name: 'Conscript',
    against: 'Musketman',
    diffs: [{ id: 'cost', now: 52, was: 210, tone: 'good' }],
  });
  expect(comparedItems('Russia')).toContainEqual(musketman);
  expect(specialUnitEdge('Russia')).toContain('gives two, for 2 population');
  expect(itemDescription({ kind: 'Building', building: 'Mill' }, 'Russia')).not.toContain('Cossack');
  expect(unitInGame('Musketman', 'Russia', true)).toContain('Your people train the Conscript instead. One build or purchase gives two');
  expect(peopleReading('Russia').related).toContain('History of the Conscript');
  expect(peopleReading('Russia').related?.join()).not.toContain('Cossack');
  expect(historyOf(musketman, 'Russia')?.title).toBe('History of the Conscript');
});

it('shows the Conscript on Russia’s faction sheet', () => {
  const sheet = renderToStaticMarkup(<FactionSheetView faction="Russia" sheetId="s" />);
  expect(sheet).toContain('Conscript<');
  expect(sheet).toContain('52');
  expect(sheet).not.toContain('Cossack');
  // New games have Industry, where the Musketman comes with Pike and Shot.
  expect(sheet).toContain(`Needs ${TECH_NAME.PikeAndShot}.`);
  expect(sheet).not.toContain('Needs Gunpowder');
});

it('counts two lots of materials, and two people when a razed city buys or finishes them', () => {
  const view = (faction = 'Russia', ruleOff = false) => ({
    me: 0, players: [{ id: 0, faction }], industry: {}, rule_experiments: { industry: true, ...(ruleOff ? { faction_rules_off: ['russia_conscript'] } : {}) },
  }) as unknown as PlayerView;
  const amounts = (v: PlayerView) => itemCosts(v, musketman).map((c) => c.amount);
  const one = amounts(view('Rome'));
  expect(one.length).toBeGreaterThan(0);
  expect(amounts(view('Russia'))).toEqual(one.map((n) => n * 2));
  expect(amounts(view('Russia', true))).toEqual(one);
  // Watching another empire's city, its owner decides, not the viewer.
  expect(itemCosts(view('Rome'), musketman, 'Russia').map((c) => c.amount)).toEqual(one.map((n) => n * 2));
  expect(itemCosts(view('Russia'), musketman, 'Rome').map((c) => c.amount)).toEqual(one);
  const line = (faction: 'Russia' | 'Rome') => unitSupplyLine('Musketman', true, faction, { canBuy: true });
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

it('warns a rival who meets Russia without mentioning Cossacks', () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  const moment = { id: 'm', tier: 'major', meeting: { team: 1, members: [{ id: 1, faction: 'Russia' }], where: null } } as unknown as Moment;
  const player = (id: number, faction: string) => ({ id, team: id, faction, name: faction, alive: true, vp: 0, cities: 1 });
  const view = { turn: 9, me: 0, team: 0, players: [player(0, 'Rome'), player(1, 'Russia')], cities: [], units: [], diplomacy: { met: [1], relations: [] }, rule_experiments: {} } as unknown as PlayerView;
  useGame.setState({ views: [view], seat: 0 });
  const host = document.body.appendChild(document.createElement('div')), root = createRoot(host);
  act(() => root.render(<MeetingTakeover moment={moment} dismiss={() => {}} />));
  const counter = host.querySelector('.mt-counter')!.textContent!;
  act(() => root.unmount());
  host.remove();
  expect(counter).toContain('To face them: Strike frontier cities');
  expect(counter).not.toContain('Cossacks');
});
