// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { handleOverlayKey } from '../gameplayKeys';
import { GuideDialog } from './GuideDialog';
import { isGuideSearchShortcut } from './guideState';
import {
  BUILDING_KINDS,
  FACTIONS,
  FACTION_INFO,
  IMPROVEMENT_KINDS,
  RULES,
  TERRAIN_NAME,
  UNIT_KINDS,
  availableToPlayer,
  itemName,
  techName,
  treeTechs,
} from '../data';
import { perkName } from '../promotion';
import { RESOURCES, RESOURCE_INFO } from '../resources';
import { useGame } from '../store';
import type { PlayerView, ProductionItem, VeteranPerk } from '../types';
import { WONDERS, WONDER_INFO } from '../wonders';
import { guideContext } from './guideContext';
import { findReferenceEntry, unitReferenceFacts } from './guideCatalog';
import { buildGuideSearchIndex, searchGuide } from './guideSearch';
import { useGuide } from './guideState';

const initialGame = useGame.getInitialState();
afterEach(() => {
  cleanup();
  useGame.setState(initialGame);
  useGuide.getState().close();
});

it('finds and explains every named thing in the rules with no game open', () => {
  useGame.setState({ ...initialGame, screen: 'title', views: null });
  const ctx = guideContext();
  expect(ctx.inGame).toBe(false);
  expect(ctx.industry).toBe(true);
  const index = buildGuideSearchIndex(ctx);
  const items: ProductionItem[] = [
    ...UNIT_KINDS.map((unit) => ({ kind: 'Unit', unit }) as const),
    ...BUILDING_KINDS.map((building) => ({ kind: 'Building', building }) as const),
    ...IMPROVEMENT_KINDS.map((improvement) => ({ kind: 'Improvement', improvement, tile: { q: 0, r: 0 } }) as const),
  ];
  const names = [
    ...treeTechs(true).map((t) => techName(t, true)),
    ...RESOURCES.map((r) => RESOURCE_INFO[r].name),
    'Steel', 'Munitions', 'Machines', 'Microchips',
    ...Object.values(TERRAIN_NAME),
    ...FACTIONS.flatMap((f) => items.filter((it) => availableToPlayer(f, it, true)).map((it) => itemName(it, f))),
    ...FACTIONS.map((f) => FACTION_INFO[f].name),
    ...WONDERS.map((w) => WONDER_INFO[w].name),
    ...(Object.keys(RULES.promotion.perks) as VeteranPerk[]).map(perkName),
    'Siege',
  ];
  const missing = names.filter((name) => {
    const hits = searchGuide(index, name);
    return !hits.some((r) => r.label.toLowerCase() === name.toLowerCase() && r.text?.some((line) => line.length > 6));
  });
  expect(missing).toEqual([]);
});

it('finds Combat Drones once with no duplicate History row and opens its Reference entry', () => {
  useGame.setState({ ...initialGame, screen: 'title', views: null });
  const navigated: { section: string; heading: string | null }[] = [];
  const index = buildGuideSearchIndex(guideContext(), (t) => navigated.push(t));
  const hits = searchGuide(index, 'combat drones');
  expect(hits[0]?.label).toBe('Combat Drone');
  expect(hits.filter((h) => h.target.heading === 'History of the Combat Drone')).toHaveLength(1);
  hits[0]!.go();
  expect(navigated).toEqual([{ section: 'history', heading: 'History of the Combat Drone' }]);
});

it('ignores stale views from a left game on the title screen, while using live people in a game', () => {
  const mongolStandard = {
    me: 0,
    players: [{ id: 0, faction: 'Mongols' }],
    rule_experiments: { industry: false },
    research: { known: [], catalog: [], unlocks: [] },
  } as unknown as PlayerView;

  // In a game as Mongols (Standard): Combat Drone has 4 moves and needs Silicon, not Microchips.
  useGame.setState({ ...initialGame, screen: 'game', seat: 0, views: [mongolStandard] });
  const inGameFacts = unitReferenceFacts('CombatDrone', undefined, guideContext());
  expect(inGameFacts.moves).toBe(4);
  expect(inGameFacts.materials.map((m) => `${m.amount} ${m.kind}`)).toEqual(['10 Silicon']);

  // Leave the game (views still cached for Resume, screen back to title): reverts to Industry defaults & 3 moves.
  useGame.setState({ screen: 'title' });
  const titleCtx = guideContext();
  expect(titleCtx.inGame).toBe(false);
  expect(titleCtx.industry).toBe(true);
  expect(titleCtx.faction).toBeUndefined();
  const titleFacts = unitReferenceFacts('CombatDrone', undefined, titleCtx);
  expect(titleFacts.cost).toBe(560);
  expect(titleFacts.costUnit).toBe('Production');
  expect(titleFacts.moves).toBe(3);
  expect(titleFacts.materials.map((m) => `${m.amount} ${m.kind}`)).toEqual(['30 Microchips']);
  expect(titleFacts.requiresTech?.label).toBe('Autonomous Systems');
  expect(titleFacts.upgradesFrom.map((u) => u.label)).toEqual(['Rocket Artillery']);
});

it('resolves every Reference entry by both its History title and plain name', () => {
  const ctx = guideContext();
  expect(findReferenceEntry('History of the Combat Drone', ctx)?.name).toBe('Combat Drone');
  expect(findReferenceEntry('Combat Drone', ctx)?.id).toBe('History of the Combat Drone');
  expect(findReferenceEntry('History of Autonomous Systems', ctx)?.name).toBe('Autonomous Systems');
  expect(findReferenceEntry('History of Karakorum', ctx)?.name).toBe('Karakorum');
});

it('pushes Back steps on links and clears them on sidebar navigation or close', () => {
  const guide = useGuide.getState();
  guide.show('history');
  guide.setCategory('units', 'Ranged');
  guide.visit({ section: 'history', heading: 'History of the Combat Drone' }, { scrollTop: 140 });
  guide.visit({ section: 'history', heading: 'History of Autonomous Systems' }, { scrollTop: 32 });
  expect(useGuide.getState().history).toHaveLength(2);

  useGuide.getState().back();
  expect(useGuide.getState()).toMatchObject({
    section: 'history',
    heading: 'History of the Combat Drone',
    restoreScroll: 32,
  });
  expect(useGuide.getState().history).toHaveLength(1);

  useGuide.getState().back();
  expect(useGuide.getState()).toMatchObject({
    section: 'history',
    heading: null,
    category: 'units',
    filter: 'Ranged',
    restoreScroll: 140,
  });
  expect(useGuide.getState().history).toHaveLength(0);

  // Sidebar click clears any remaining steps.
  useGuide.getState().visit({ section: 'history', heading: 'History of the Combat Drone' }, { scrollTop: 20 });
  expect(useGuide.getState().history).toHaveLength(1);
  useGuide.getState().show('combat');
  expect(useGuide.getState().history).toHaveLength(0);
});

it('clears search on the first Escape and closes the Guide on the second, in and out of a game', () => {
  useGame.setState({ ...initialGame, screen: 'game', views: [] });
  useGuide.getState().show('history');
  render(<GuideDialog />);
  const input = screen.getByRole('combobox', { name: 'Search How to Play' });
  fireEvent.change(input, { target: { value: 'combat' } });
  expect(useGuide.getState().open).toBe(true);

  // Simulate the window capture-phase overlay handler used in GameScreen.
  const firstEsc = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
  handleOverlayKey(firstEsc);
  expect(useGuide.getState().open).toBe(true);

  // GuideDialog clears the query on first Escape.
  fireEvent.keyDown(input, { key: 'Escape' });
  expect((input as HTMLInputElement).value).toBe('');
  expect(useGuide.getState().open).toBe(true);

  // Second Escape closes the Guide.
  fireEvent.keyDown(input, { key: 'Escape' });
  expect(useGuide.getState().open).toBe(false);
});

it('allows ⌘K / Ctrl+K from Guide search but not from other inputs', () => {
  const guideInput = document.createElement('input');
  guideInput.setAttribute('data-guide-search', '');
  const otherInput = document.createElement('input');
  document.body.append(guideInput, otherInput);
  try {
    const onGuide = new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true });
    Object.defineProperty(onGuide, 'target', { value: guideInput });
    expect(isGuideSearchShortcut(onGuide)).toBe(true);

    const onOther = new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true });
    Object.defineProperty(onOther, 'target', { value: otherInput });
    expect(isGuideSearchShortcut(onOther)).toBe(false);
  } finally {
    guideInput.remove();
    otherInput.remove();
  }
});
