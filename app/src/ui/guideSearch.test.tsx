// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { handleOverlayKey } from '../gameplayKeys';
import { namedPieces } from '../historyLookup';
import { Guide } from './Guide';
import { GuideContent } from './GuideContent';
import { GuideDialog, findHeading } from './GuideDialog';
import { guideTopics } from './guideIndex';
import { GUIDE_SECTIONS, isGuideSearchShortcut, type GuideSection } from './guideState';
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
  showPeoplesRules,
  techName,
  treeTechs,
} from '../data';
import { perkName } from '../promotion';
import { RESOURCES, RESOURCE_INFO } from '../resources';
import { useGame } from '../store';
import { FixtureClient, createState, makeStandardSetup } from '../test/fixtureEngine';
import type { Faction, PlayerView, ProductionItem, VeteranPerk } from '../types';
import { WONDERS, WONDER_INFO } from '../wonders';
import { searchDestinations } from './commandDestinations';
import { guideContext } from './guideContext';
import {
  allReferenceEntries,
  buildingReferenceFacts,
  effectiveBuildingCost,
  findReferenceEntry,
  resourceCardSubline,
  resourceReferenceFacts,
  techReferenceFacts,
  techScienceCost,
  unitReferenceFacts,
} from './guideCatalog';
import { buildGuideSearchIndex, searchGuide } from './guideSearch';
import { useGuide } from './guideState';

const initialGame = useGame.getInitialState();
afterEach(() => {
  cleanup();
  showPeoplesRules(false);
  useGame.setState(initialGame);
  useGuide.getState().close();
});

it('finds and explains every named thing in the rules with no game open, with no duplicate labels', () => {
  useGame.setState({ ...initialGame, screen: 'title', views: null });
  const ctx = guideContext();
  expect(ctx.inGame).toBe(false);
  expect(ctx.industry).toBe(true);
  const index = buildGuideSearchIndex(ctx);
  // Every named thing (including unique units, Fighter, Bomber, Combat Drone, peoples) appears once.
  const counts = new Map<string, number>();
  for (const item of index) {
    const key = item.label.toLowerCase().replace(/\s+/g, ' ').trim();
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  const duplicates = [...counts.entries()].filter(([, n]) => n > 1);
  expect(duplicates).toEqual([]);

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

it('searches Guide rules and peoples inside the rendered dialog without breaking command bar rules search', async () => {
  useGame.setState({ ...initialGame, screen: 'title', views: null });
  useGuide.getState().show('history');
  render(<GuideDialog />);
  await act(async () => { await new Promise((r) => setTimeout(r, 10)); });

  const input = screen.getByRole('combobox', { name: 'Search How to Play' });
  for (const [query, expected] of [
    ['Open Borders', 'Open Borders'],
    ['Roads', 'Roads'],
    ['Fortify', 'Fortify'],
    ['Veterans', 'Veterans'],
    ['Switzerland', 'Switzerland'],
  ] as const) {
    fireEvent.change(input, { target: { value: query } });
    const options = screen.getAllByRole('option').map((el) => el.textContent ?? '');
    expect(options.some((t) => t.includes(expected)), `expected ${expected} for "${query}"`).toBe(true);
  }

  // Opening the Guide must never poison the shared `guideTopics()` cache used by the in-game command bar.
  const topics = guideTopics();
  expect(topics.length).toBeGreaterThan(100);
  expect(searchDestinations(topics, 'open borders').some((r) => r.label === 'Open Borders')).toBe(true);
});

it('does not open the Guide on ? when another dialog traps keys', () => {
  useGame.setState({ ...initialGame, screen: 'game', views: [] });
  render(
    <>
      <Guide />
      <dialog open onKeyDown={(e) => e.stopPropagation()}>
        <button type="button">Inside dialog</button>
      </dialog>
    </>,
  );
  const btn = screen.getByRole('button', { name: 'Inside dialog' });
  fireEvent.keyDown(btn, { key: '?' });
  expect(useGuide.getState().open).toBe(false);
});

it('gives every unique unit accurate live copy without contradicting itself or repeating stats', () => {
  const ctx = guideContext();
  const uniqueUnits = namedPieces.filter(
    (p): p is typeof p & { item: { kind: 'Unit'; unit: (typeof UNIT_KINDS)[number] } } => p.item.kind === 'Unit',
  );
  expect(uniqueUnits).toHaveLength(FACTIONS.length);
  for (const piece of uniqueUnits) {
    const facts = unitReferenceFacts(piece.item.unit, piece.people, ctx);
    expect(facts.blurb.length, piece.name).toBeGreaterThan(10);
    expect(facts.factionNote, piece.name).not.toContain('unique unit.');
    expect(facts.blurb, piece.name).not.toMatch(/^\d+ strength/);
  }
  const elephant = unitReferenceFacts('Knight', 'India', ctx);
  expect(elephant.blurb).not.toContain('charging a city');
  expect(elephant.factionNote).toContain('no penalty charging a city');

  const gaesatae = unitReferenceFacts('Phalangite', 'Celts', ctx);
  expect(gaesatae.blurb).toContain('Celtic charge infantry');

  const warakaq = unitReferenceFacts('Archer', 'Inca', ctx);
  expect(warakaq.blurb).toContain('Inca slinger');

  const hoplite = unitReferenceFacts('Spearman', 'Sparta', ctx);
  expect(hoplite.blurb).toContain('+40% strength against mounted units');
  expect(hoplite.blurb).toContain('Agoge');
  expect(hoplite.blurb).not.toContain('20 strength');

  const tagmatic = unitReferenceFacts('Pikeman', 'Byzantium', ctx);
  expect(tagmatic.blurb).toContain('+40% strength against mounted units');
  expect(tagmatic.blurb).toContain('Phalangite upgrade costs');
  expect(tagmatic.blurb).not.toContain('36 strength');

  const legionary = unitReferenceFacts('Phalangite', 'Rome', ctx);
  expect(legionary.factionNote).toContain(': a city it founds');

  const keshig = unitReferenceFacts('Knight', 'Mongols', ctx);
  expect(keshig.factionNote).not.toContain('20 ranged');
  expect(keshig.factionNote).not.toContain('range 2');
  expect(keshig.factionNote).toContain('shoots or charges each turn');
});

it('refreshes live Guide search numbers when researched technologies change while the dialog stays mounted', async () => {
  const baseView = {
    me: 0,
    players: [{ id: 0, faction: 'Rome' }],
    rule_experiments: { industry: true },
    research: { known: [], catalog: [], unlocks: [] },
  } as unknown as PlayerView;
  useGame.setState({ ...initialGame, screen: 'game', seat: 0, views: [baseView] });
  useGuide.getState().show('history');
  render(<GuideDialog />);
  await act(async () => { await new Promise((r) => setTimeout(r, 10)); });

  const input = screen.getByRole('combobox', { name: 'Search How to Play' });
  fireEvent.change(input, { target: { value: 'wheat' } });
  expect(screen.getAllByRole('option')[0]?.textContent).toContain('+2 Food with a Farm');

  // Close the Guide (dialog stays mounted), research Crop Rotation, reopen and search again.
  act(() => { useGuide.getState().close(); });
  act(() => {
    useGame.setState({
      views: [{ ...baseView, research: { known: ['CropRotation'], catalog: [], unlocks: [] } } as unknown as PlayerView],
    });
    useGuide.getState().show('history');
  });
  await act(async () => { await new Promise((r) => setTimeout(r, 10)); });

  fireEvent.change(input, { target: { value: 'wheat' } });
  expect(screen.getAllByRole('option')[0]?.textContent).toContain('+3 Food with a Farm');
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

it('ignores stale views and peoples_test from a left game on the title screen, while using live people in a game', () => {
  const mongolStandard = {
    me: 0,
    players: [{ id: 0, faction: 'Mongols' }],
    rule_experiments: { industry: false, peoples_test: true },
    research: { known: [], catalog: [], unlocks: [] },
  } as unknown as PlayerView;

  // In a game as Mongols (Standard + peoples_test): Combat Drone has 4 moves, Silicon, and Conscript replaces Cossack.
  useGame.setState({ ...initialGame, screen: 'game', seat: 0, views: [mongolStandard] });
  const inGameFacts = unitReferenceFacts('CombatDrone', undefined, guideContext());
  expect(inGameFacts.moves).toBe(4);
  expect(inGameFacts.materials.map((m) => `${m.amount} ${m.kind}`)).toEqual(['10 Silicon']);
  expect(allReferenceEntries(guideContext()).some((e) => e.name === 'Cossack')).toBe(false);
  // Conscript search resolves to the Musketman unit page rather than a generic chapter.
  const conscriptHit = searchGuide(buildGuideSearchIndex(guideContext()), 'Conscript')[0];
  expect(conscriptHit?.target).toEqual({ section: 'history', heading: 'History of the Musketman' });

  // Leave the game (views still cached for Resume, screen back to title): reverts to Industry defaults, 3 moves, and all 13 unique units including Cossack.
  useGame.setState({ screen: 'title' });
  const titleCtx = guideContext();
  expect(titleCtx.inGame).toBe(false);
  expect(titleCtx.industry).toBe(true);
  expect(titleCtx.faction).toBeUndefined();
  expect(allReferenceEntries(titleCtx).filter((e) => e.kind === 'unit' && e.people)).toHaveLength(FACTIONS.length);
  expect(allReferenceEntries(titleCtx).some((e) => e.name === 'Cossack')).toBe(true);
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

it('shows live technology Science costs for Industry and Standard rules', () => {
  expect(techScienceCost('Currency', true)).toBe(28);
  expect(techScienceCost('Currency', false)).toBe(32);
  expect(techScienceCost('GuidedMissiles', true)).toBe(880);
  expect(techScienceCost('GuidedMissiles', false)).toBe(1010);

  // Verify the rendered Technologies tab reflects Industry (28 Science) on the title screen
  // and Standard (32 Science) inside a Standard-mode game.
  useGame.setState({ ...initialGame, screen: 'title', views: null });
  useGuide.getState().show('history');
  useGuide.getState().setCategory('technologies');
  render(<GuideDialog />);
  expect(screen.getByRole('button', { name: /Currency/ }).textContent).toContain('28 Science');

  cleanup();
  const standardView = {
    me: 0,
    players: [{ id: 0, faction: 'Rome' }],
    rule_experiments: { industry: false },
    research: { known: [], catalog: [], unlocks: [] },
  } as unknown as PlayerView;
  useGame.setState({ ...initialGame, screen: 'game', seat: 0, views: [standardView] });
  render(<GuideDialog />);
  expect(screen.getByRole('button', { name: /Currency/ }).textContent).toContain('32 Science');
});

it('builds accurate live facts and bidirectional links for technologies, buildings, wonders and resources', () => {
  useGame.setState({ ...initialGame, screen: 'title', views: null });
  const ctx = guideContext();

  // Technology: Autonomous Systems (Industry) links prerequisites, unlocks (Combat Drone + Autonomous Armour), and live cost.
  const auto = techReferenceFacts('AutonomousSystems', ctx);
  expect(auto.cost).toBe(1350);
  expect(auto.prerequisites.length).toBeGreaterThan(0);
  expect(auto.unlocks.map((u) => u.label)).toContain('Combat Drone');
  expect(auto.unlocks.map((u) => u.label)).toContain('Autonomous Armour');
  // Every technology in the active tree builds facts cleanly with a positive Science cost.
  for (const tech of treeTechs(true)) {
    const f = techReferenceFacts(tech, ctx);
    expect(f.cost, tech).toBeGreaterThan(0);
  }
  // Mining reveals Iron and leads to later technologies.
  const mining = techReferenceFacts('Mining', ctx);
  expect(mining.reveals.map((r) => r.label)).toEqual(['Iron']);
  expect(mining.leadsTo.length).toBeGreaterThan(0);

  // Building: Factory (Industry) has cost, materials, yields, minPopulation, Industry recipe, upgrade chain, and tech link.
  const factory = buildingReferenceFacts('Factory', undefined, ctx);
  expect(factory.cost).toBe(440);
  expect(factory.costUnit).toBe('Production');
  expect(factory.materials.map((m) => `${m.amount} ${m.kind}`)).toEqual(['50 Steel', '50 Coal']);
  expect(factory.yields).toEqual([{ key: 'production', label: 'Production', amount: 5 }]);
  expect(factory.minPopulation).toBe(6);
  expect(factory.requiresTech?.label).toBe('Industrialization');
  expect(factory.upgradesFrom?.label).toBe('Forge');
  expect(factory.recipe?.makes.label).toBe('3 Machines');
  expect(factory.recipe?.uses.length).toBeGreaterThan(0);

  // Unique building: Ruhr Foundry (Germany) shows 180 Production in Industry (320 in Standard) and links to Forge + Germany.
  const ruhr = buildingReferenceFacts('Forge', 'Germany', ctx);
  expect(ruhr.cost).toBe(180);
  expect(ruhr.yields).toEqual([{ key: 'production', label: 'Production', amount: 6 }]);
  expect(ruhr.replaces?.label).toBe('Forge');
  expect(ruhr.peopleLink?.label).toBe('Germany');
  expect(ruhr.recipe?.makes.label).toBe('3 Steel');
  expect(buildingReferenceFacts('Forge', 'Germany', { ...ctx, industry: false }).cost).toBe(320);

  // Sparta pays +50% on non-military buildings (Library 80 -> 120), not on war buildings (Walls 100).
  const spartaCtx = { ...ctx, faction: 'Sparta' as const };
  expect(buildingReferenceFacts('Library', undefined, spartaCtx).cost).toBe(120);
  expect(buildingReferenceFacts('Walls', undefined, spartaCtx).cost).toBe(100);

  // Standard Library lists Athens's Lyceum as a unique building replacement.
  const lib = buildingReferenceFacts('Library', undefined, ctx);
  expect(lib.replacements.map((r) => r.label)).toContain('Lyceum');
  expect(lib.upgradesTo?.label).toBe('University');

  // World wonder: Bletchley Park links Electronics; Great Library & Suez Canal show city-scoped prerequisites and Byzantium-safe placement text.
  const bletchley = buildingReferenceFacts('BletchleyPark', undefined, ctx);
  expect(bletchley.isWonder).toBe(true);
  expect(bletchley.requiresTech?.label).toBe('Electronics');
  expect(bletchley.yields).toEqual([{ key: 'science', label: 'Science', amount: 3 }]);
  expect(bletchley.blurb).toContain('on a tile its city can work');
  const greatLib = buildingReferenceFacts('GreatLibrary', undefined, ctx);
  expect(greatLib.requiresBuilding).toMatchObject({ label: 'Library', sublabel: 'In the same city' });
  const suez = buildingReferenceFacts('SuezCanal', undefined, ctx);
  expect(suez.requiresBuilding).toMatchObject({ label: 'Bank', sublabel: 'In 2 cities, this one included' });

  // Haber-Bosch Plant links Factory prerequisite and does not repeat its Steel-diversion rule.
  const haber = buildingReferenceFacts('HaberBoschPlant', undefined, ctx);
  expect(haber.requiresBuilding?.label).toBe('Factory');
  expect(haber.recipe?.note).toBeUndefined();
  expect(haber.blurb).toContain('makes no Steel');

  // Resource eras follow their revealing tech or producing building (never contradicting their own links).
  const chips = resourceReferenceFacts('Microchips', ctx);
  expect(chips.isRaw).toBe(false);
  expect(chips.outputPerTurn).toBe(3);
  expect(chips.producedBy?.label).toBe('Chip Fab');
  expect(chips.recipeUses.map((r) => r.label)).toEqual(['2 Silicon', '1 Machines']);
  expect(chips.usedByUnits.map((u) => u.label)).toContain('Combat Drone');
  expect(resourceReferenceFacts('Machines', ctx).usedToMake.map((g) => g.label)).toContain('Microchips');
  expect(resourceReferenceFacts('Machines', ctx).lead).toBe(
    'Made by a Factory. Tanks, Mechanised Infantry, Biplanes, Fighters, Bombers, Hunter-Killers and Chip Fabs cost Machines.',
  );
  expect(chips.lead).toBe(
    'Made by a Chip Fab. Rocket Artillery, jets, stealth aircraft, Combat Drones and Autonomous Armour cost Microchips.',
  );
  expect(resourceReferenceFacts('Munitions', ctx).lead).toContain('Gunpowder units, artillery and bombers');
  expect(resourceReferenceFacts('Iron', ctx).eraLabel).toBe('Ancient era');
  expect(resourceReferenceFacts('Coal', ctx).eraLabel).toBe('Classical era');
  expect(resourceReferenceFacts('Steel', ctx).eraLabel).toBe('Classical era');
  expect(resourceReferenceFacts('Machines', ctx).eraLabel).toBe('Industrial era');
  expect(resourceReferenceFacts('Silicon', { ...ctx, industry: false }).eraLabel).toBe('Future era');

  // Standard-mode technologies without a history article (Military Engineering, Rocketry, Composite Armour) still show as plain requirements.
  const stdCtx = { ...ctx, industry: false };
  expect(buildingReferenceFacts('VenetianArsenal', undefined, stdCtx).requiresTech).toMatchObject({
    label: 'Military Engineering',
    heading: undefined,
  });
  expect(unitReferenceFacts('Artillery', undefined, stdCtx).requiresTech).toMatchObject({
    label: 'Heavy Ordnance',
    heading: undefined,
  });
  expect(techReferenceFacts('AutonomousSystems', stdCtx).prerequisites.map((p) => p.label)).toContain('Composite Armour');

  // Strategic resource: Iron (Industry) links Mining, Steel & Munitions recipes, and Forge/Munitions Works building users.
  const iron = resourceReferenceFacts('Iron', ctx);
  expect(iron.isRaw).toBe(true);
  expect(iron.extractionPerTurn).toBe(1);
  expect(iron.improvementName).toBe('Mine');
  expect(iron.revealedBy?.label).toBe('Mining');
  expect(iron.usedToMake.map((g) => g.label)).toContain('Steel');
  expect(iron.usedByBuildings.map((b) => b.label)).toContain('Forge');

  // In-game Germany doubles Iron deposit yield and pays 1 Food for every Production building (Workshop, Ruhr Foundry, Factory).
  const germanyView = {
    me: 0,
    players: [{ id: 0, faction: 'Germany' }],
    rule_experiments: { industry: true },
    research: { known: [], catalog: [], unlocks: [] },
  } as unknown as PlayerView;
  useGame.setState({ ...initialGame, screen: 'game', seat: 0, views: [germanyView] });
  expect(resourceReferenceFacts('Iron', guideContext()).extractionPerTurn).toBe(2);
  expect(buildingReferenceFacts('Workshop', undefined, guideContext()).blurb).toContain('costs 1 Food');

  // In-game Egypt in Industry: Workshop/Forge/Factory yield 0 Production, but still cost Food and materials!
  const egyptView = {
    me: 0,
    players: [{ id: 0, faction: 'Egypt' }],
    rule_experiments: { industry: true },
    research: { known: [], catalog: [], unlocks: [] },
  } as unknown as PlayerView;
  useGame.setState({ ...initialGame, screen: 'game', seat: 0, views: [egyptView] });
  const egyptForge = buildingReferenceFacts('Forge', undefined, guideContext());
  expect(egyptForge.cost).toBe(180);
  expect(egyptForge.costUnit).toBe('Food');
  expect(egyptForge.yields).toEqual([]);
  expect(egyptForge.materials.map((m) => `${m.amount} ${m.kind}`)).toEqual(['40 Iron', '20 Coal']);
  expect(egyptForge.blurb).toContain('Gives Egypt no Production');
  expect(resourceReferenceFacts('Iron', guideContext()).usedByBuildings.map((b) => b.label)).toContain('Forge');
  const egyptGranary = buildingReferenceFacts('Granary', 'Egypt', guideContext());
  expect(egyptGranary.costUnit).toBe('Food');

  // In-game Inca has no Banks, so Steam Power must not list Suez Canal as an unlock.
  const incaView = {
    me: 0,
    players: [{ id: 0, faction: 'Inca' }],
    rule_experiments: { industry: true },
    research: { known: [], catalog: [], unlocks: [] },
  } as unknown as PlayerView;
  useGame.setState({ ...initialGame, screen: 'game', seat: 0, views: [incaView] });
  expect(techReferenceFacts('SteamPower', guideContext()).unlocks.map((u) => u.label)).not.toContain('Suez Canal');
});

it('matches core WASM building costs across Industry, Standard, Sparta and Egypt', () => {
  for (const faction of ['Rome', 'Sparta', 'Egypt'] as Faction[]) {
    for (const industry of [true, false]) {
      const setup = makeStandardSetup('4201', faction, 'Mongols', 'Ada', 'Rival');
      setup.rule_experiments = { ...setup.rule_experiments, industry };
      const state = createState(setup);
      // Enter Classical era so Iron Working (Forge) is in the live research unlocks list.
      state.players[0]!.techs = ['Irrigation', 'BronzeWorking', 'Masonry', 'Mining'];
      const client = new FixtureClient();
      client.load(JSON.stringify(state));
      const view = client.view(0);
      const checked: string[] = [];
      for (const unlock of view.research.unlocks) {
        if (unlock.item.kind !== 'Building' || unlock.item.building === 'UpgradeWalls') continue;
        const expected = effectiveBuildingCost(unlock.item.building, faction, industry).cost;
        expect(expected, `${faction} industry=${industry} ${unlock.item.building}`).toBe(unlock.cost);
        checked.push(unlock.item.building);
      }
      if (industry || faction !== 'Egypt') expect(checked).toContain('Forge');
      expect(checked).toContain('Library');
      expect(checked).toContain('Walls');
    }
  }
});

it('filters Technologies by era and Buildings by type in the Reference directory', () => {
  useGame.setState({ ...initialGame, screen: 'title', views: null });
  useGuide.getState().show('history');
  useGuide.getState().setCategory('technologies', '8');
  render(<GuideDialog />);
  expect(screen.getByRole('button', { name: /Autonomous Systems/ })).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Mining\b/ })).toBeNull();

  cleanup();
  useGuide.getState().setCategory('buildings', 'Industry');
  render(<GuideDialog />);
  expect(screen.getByRole('button', { name: /^Chip Fab\b/ })).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Library\b/ })).toBeNull();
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

it.each([
  { industry: true, peoplesTest: false },
  { industry: false, peoplesTest: false },
  { industry: true, peoplesTest: true },
])('every inline chapter link points to a valid Reference entry or heading (industry=$industry, peoplesTest=$peoplesTest)', ({ industry, peoplesTest }) => {
  const view = {
    me: 0,
    players: [{ id: 0, faction: 'Rome' }],
    rule_experiments: { industry, peoples_test: peoplesTest },
    research: { known: [], catalog: [], unlocks: [] },
  } as unknown as PlayerView;
  useGame.setState({ ...initialGame, screen: 'game', seat: 0, views: [view] });
  const ctx = guideContext();

  const rendered = new Map<GuideSection, HTMLElement>();
  const proseSections = GUIDE_SECTIONS.filter((s) => s.id !== 'history' && s.id !== 'credits').map((s) => s.id);
  for (const sec of proseSections) {
    const { container, unmount } = render(<GuideContent section={sec} />);
    const clone = container.cloneNode(true) as HTMLElement;
    unmount();
    rendered.set(sec, clone);
  }

  let totalLinks = 0;
  const labels = new Set<string>();
  for (const [sec, el] of rendered) {
    const links = el.querySelectorAll<HTMLElement>('[data-guide-section][data-guide-heading]');
    for (const link of links) {
      totalLinks++;
      const targetSection = link.getAttribute('data-guide-section') as GuideSection;
      const targetHeading = link.getAttribute('data-guide-heading')!;
      labels.add(link.textContent?.trim() ?? '');
      if (targetSection === 'history') {
        expect(findReferenceEntry(targetHeading, ctx), `${sec}: dead Reference link "${targetHeading}"`).toBeTruthy();
      } else {
        const targetEl = rendered.get(targetSection);
        expect(targetEl, `${sec}: unknown section "${targetSection}"`).toBeTruthy();
        expect(findHeading(targetEl!, targetHeading), `${sec}: dead heading "${targetHeading}" in ${targetSection}`).toBeTruthy();
      }
    }
  }
  expect(totalLinks).toBeGreaterThan(60);
  expect(labels.has('Combat Drone')).toBe(true);
  expect(labels.has('Iron')).toBe(true);
  expect(labels.has('Fab 18')).toBe(true);
  if (industry) {
    expect(labels.has('Chip Fab')).toBe(true);
    expect(labels.has('Mining')).toBe(true);
  }
});

it('navigates from an inline chapter link to Reference and back, and renders On this page jumps on long chapters only', () => {
  useGame.setState({ ...initialGame, screen: 'title', views: null });
  useGuide.getState().show('combat');
  render(<GuideDialog />);

  const jumps = screen.getByTestId('guide-jumps');
  expect(jumps.textContent).toContain('Three classes, one triangle');
  expect(jumps.textContent).toContain('Aircraft (Machine Age on)');
  expect(jumps.textContent).toContain('Walls levels');

  fireEvent.click(screen.getByRole('link', { name: 'Combat Drone' }));
  expect(screen.getByRole('heading', { name: 'Combat Drone', level: 2 })).toBeTruthy();
  expect(screen.getByText('560 Production')).toBeTruthy();

  fireEvent.click(screen.getByRole('button', { name: 'Back' }));
  expect(screen.getByRole('heading', { name: 'Simultaneous combat', level: 2 })).toBeTruthy();
  expect(screen.getByTestId('guide-jumps')).toBeTruthy();

  fireEvent.click(screen.getByRole('button', { name: /Begin your campaign/ }));
  expect(screen.queryByTestId('guide-jumps')).toBeNull();

  // Heading elements win over earlier bold paragraph leads of the same name (e.g. "World wonders" in The victory race).
  const sample = document.createElement('div');
  sample.innerHTML = '<p><b>World wonders.</b> Mission note.</p><h3>World wonders</h3>';
  expect(findHeading(sample, 'World wonders')?.tagName).toBe('H3');
});

it('shows deposit Gold per turn (scaled with tech) instead of 0 extraction for Mali in Reference', () => {
  const baseMali = { ...guideContext(), faction: 'Mali' as const, industry: true, known: [] };
  expect(resourceCardSubline('Iron', baseMali)).toBe('Strategic · 4 Gold / turn');
  expect(resourceCardSubline('Coal', baseMali)).toBe('Strategic · 6 Gold / turn');
  expect(resourceCardSubline('Oil', baseMali)).toBe('Strategic · 8 Gold / turn');
  expect(resourceCardSubline('Silicon', baseMali)).toBe('Strategic · 10 Gold / turn');

  const steamMali = { ...baseMali, known: ['SteamPower' as const] };
  expect(resourceCardSubline('Iron', steamMali)).toBe('Strategic · 8 Gold / turn');
  expect(resourceCardSubline('Coal', steamMali)).toBe('Strategic · 12 Gold / turn');
  expect(resourceCardSubline('Oil', steamMali)).toBe('Strategic · 8 Gold / turn');

  const elecMali = { ...baseMali, known: ['SteamPower' as const, 'Electricity' as const] };
  expect(resourceCardSubline('Iron', elecMali)).toBe('Strategic · 12 Gold / turn');
  expect(resourceCardSubline('Oil', elecMali)).toBe('Strategic · 16 Gold / turn');

  const ironFacts = resourceReferenceFacts('Iron', steamMali);
  expect(ironFacts.depositGoldPerTurn).toBe(8);
  expect(ironFacts.lead).toContain('pay Gold instead of Iron');

  const maliView = {
    me: 0,
    players: [{ id: 0, faction: 'Mali' }],
    rule_experiments: { industry: true },
    research: { known: ['SteamPower'], catalog: [], unlocks: [] },
  } as unknown as PlayerView;
  useGame.setState({ ...initialGame, screen: 'game', seat: 0, views: [maliView] });
  useGuide.getState().show('history');
  useGuide.getState().setCategory('resources');
  render(<GuideDialog />);
  expect(screen.getByRole('button', { name: /Iron/ }).textContent).toContain('8 Gold / turn');
  fireEvent.click(screen.getByRole('button', { name: /Iron/ }));
  expect(screen.getByLabelText('Iron stats').textContent).toContain('8 Gold / turn (no Iron)');
  expect(screen.getByLabelText('Iron stats').textContent).not.toContain('0 Iron / turn');
});
