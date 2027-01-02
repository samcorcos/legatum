import { expect, it } from 'vitest';
import { industryForecast, nestBuildingUpgrades, prefersWaterSite, progressText, queueEditBlocker, siteOption, tileBordersWater, unavailableText, unitLines, withUnavailable } from './productionChoices';
import { itemName } from '../data';
import type { PlayerView, ProductionItem, ProductionOption, UnavailableOption, UnitKind } from '../types';
it('forecasts every worked Farm, and the Steel and road capacity lost to synthetic Niter', () => {
  const works = { item: { kind: 'Building', building: 'FertilizerWorks' }, fertilizer_food: 12,
    fertilizer_farms: Array.from({ length: 6 }, (_, q) => ({ q, r: 0 })) } as ProductionOption;
  expect(industryForecast(works, 1)).toBe('+12 Food from 6 Farms · +2 per working Farm');
  const plant = { item: { kind: 'Building', building: 'HaberBoschPlant' } } as ProductionOption;
  expect(industryForecast(plant, 1, { active_corridors: [{ from: 1, to: 2, production: 7 }] }))
    .toBe('Turns 2 Coal and 1 Iron into 3 Niter a turn · makes no Steel · ends 7 Production by road');
});
const option = (unit: UnitKind) => ({ item: { kind: 'Unit', unit } }) as ProductionOption;
it('folds only available superior successors and keeps every old choice discoverable', () => {
  const choices = ['Scout', 'Spearman', 'Pikeman', 'Musketman', 'Archer', 'Crossbowman', 'Settler'].map((u) => option(u as UnitKind));
  const lines = unitLines(choices, 'Sparta');
  expect(lines.map((l) => l.main.item)).toEqual(['Scout', 'Musketman', 'Crossbowman', 'Settler'].map((u) => option(u as UnitKind).item));
  expect(lines.find((l) => l.main.item.kind === 'Unit' && l.main.item.unit === 'Musketman')!.older.map((o) => o.item)).toEqual([option('Spearman').item, option('Pikeman').item]);
  expect(lines.flatMap((l) => [l.main, ...l.older])).toHaveLength(choices.length);
});
it('lists a unit line\'s older units oldest first, whatever order the core sends them', () => {
  const choices = ['Arquebusier', 'Archer', 'CompositeArcher', 'Crossbowman', 'FieldCannon'].map((u) => option(u as UnitKind));
  const line = unitLines(choices, 'India').find((l) => l.main.item.kind === 'Unit' && l.main.item.unit === 'FieldCannon')!;
  expect(line.older.map((o) => o.item.kind === 'Unit' && o.item.unit)).toEqual(['Archer', 'CompositeArcher', 'Crossbowman', 'Arquebusier']);
});
it('a unit its successor does not fold says what it still does better', () => {
  const lines = unitLines(['CompositeArcher', 'Crossbowman', 'Arquebusier'].map((u) => option(u as UnitKind)), 'Athens');
  expect(lines.map((l) => l.main.item.kind === 'Unit' && l.main.item.unit)).toEqual(['CompositeArcher', 'Arquebusier']);
  expect(lines[0].keeps).toBe('3 moves; the Arquebusier has 2');
  expect(lines[1].keeps).toBeUndefined();
  expect(unitLines([option('CompositeArcher')], 'Athens')[0].keeps).toBeUndefined();
});
it('does not fold a Spearman until a successor is actually available', () => {
  expect(unitLines([option('Spearman'), option('Archer')], 'India')).toHaveLength(2);
});

const settler: UnavailableOption = { item: { kind: 'Unit', unit: 'Settler' }, cost: 78, reason: 'Settler needs population 2 (currently 1)', production_banked: 0 };
it('puts greyed-out items in their usual place without reordering the choosable ones', () => {
  const rows = (['Scout', 'Spearman', 'Archer'] as UnitKind[]).map((u) => option(u));
  const merged = withUnavailable(rows, (o) => o.item, [settler]);
  expect(merged.map((r) => (r.row ? r.row.item : r.unavailable!.item) as ProductionItem)).toEqual(
    (['Scout', 'Settler', 'Spearman', 'Archer'] as UnitKind[]).map((u) => ({ kind: 'Unit', unit: u })));
  expect(withUnavailable([], (o: ProductionOption) => o.item, [settler])).toEqual([{ unavailable: settler }]);
});
it('nests missing building prerequisites into a full upgrade chain', () => {
  const granary: ProductionItem = { kind: 'Building', building: 'Granary' };
  const hydro: UnavailableOption = { item: { kind: 'Building', building: 'Mill' }, cost: 180, reason: 'Requires Granary', prerequisite_building: 'Granary', production_banked: 0 };
  const machine: UnavailableOption = { item: { kind: 'Building', building: 'Forge' }, cost: 260, reason: 'Requires Workshop', prerequisite_building: 'Workshop', production_banked: 0 };
  const factory: UnavailableOption = { item: { kind: 'Building', building: 'Factory' }, cost: 420, reason: 'Requires Machine Shop', prerequisite_building: 'Forge', production_banked: 0 };
  const rows = nestBuildingUpgrades([
    { row: { item: granary } as ProductionOption },
    { unavailable: hydro },
    { row: { item: { kind: 'Building', building: 'Workshop' } } as ProductionOption },
    { unavailable: machine }, { unavailable: factory },
  ]);
  expect(rows.map((n) => n.entry.row?.item ?? n.entry.unavailable?.item)).toEqual([
    granary, { kind: 'Building', building: 'Workshop' },
  ]);
  expect(rows[0].upgrades[0].entry.unavailable?.item).toEqual(hydro.item);
  expect(rows[1].upgrades[0].upgrades[0].entry.unavailable?.item).toEqual(factory.item);
});
it('leaves upgrade rows open when the prerequisite is already built or the blocker is technology', () => {
  const university: ProductionOption = { item: { kind: 'Building', building: 'University' } } as ProductionOption;
  const workshop: UnavailableOption = { item: { kind: 'Building', building: 'Forge' }, cost: 250, reason: 'Requires Fabrication', production_banked: 0 };
  const roots = nestBuildingUpgrades([{ row: university }, { unavailable: workshop }]);
  expect(roots).toHaveLength(2);
  expect(roots.every((node) => node.upgrades.length === 0)).toBe(true);
  expect(roots[0].entry.row?.item).toEqual(university.item);
});
it('explains a population gate with the growth forecast, or what to do when not growing', () => {
  expect(unavailableText(settler, 'First Signal', 1, { state: 'growing', turns: 4 }, 'Settler').line).toBe('Needs 2 population · First Signal grows to 2 in 4 turns');
  expect(unavailableText(settler, 'First Signal', 1, { state: 'growing', turns: 1 }, 'Settler').growth).toBe('First Signal grows to 2 in 1 turn');
  expect(unavailableText(settler, 'First Signal', 1, { state: 'stagnant', turns: null }, 'Settler').line).toBe('Needs 2 population · First Signal is not growing: work more Food or build something else first');
  expect(unavailableText(settler, 'First Signal', 1, { state: 'growing', turns: 4 }, 'Settler').full).toContain('A Settler takes 1 population with it');
  const college: UnavailableOption = { item: { kind: 'Building', building: 'University' }, cost: 120, reason: 'Requires population 5 (currently 2)', production_banked: 0 };
  expect(unavailableText(college, 'Hymnal', 2, { state: 'growing', turns: 3 }, 'University').line).toBe('Needs 5 population · Hymnal has 2; next growth in 3 turns');
  const hydro: UnavailableOption = { item: { kind: 'Building', building: 'Mill' }, cost: 100, reason: 'Requires Granary', production_banked: 0 };
  expect(unavailableText(hydro, 'Hymnal', 2, null, 'Mill')).toMatchObject({ line: 'Build Granary here first', growth: null });
  const lab: UnavailableOption = { item: { kind: 'Building', building: 'ResearchLab' }, cost: 360, reason: 'Requires University', production_banked: 0 };
  // A core reason that is a whole sentence keeps one full stop and lowercases after the colon.
  expect(unavailableText({ ...lab, reason: 'Needs Walls to upgrade.' }, 'Hymnal', 8, null, 'Research Lab').full).toBe("Research Lab can't be built in Hymnal now: needs Walls to upgrade.");
  const upgradeWalls: UnavailableOption = { item: { kind: 'Building', building: 'UpgradeWalls' }, cost: 240, reason: 'Build Walls first.', prerequisite_building: 'Walls', production_banked: 0 };
  expect(unavailableText(upgradeWalls, 'Hymnal', 4, null, 'Upgrade Walls').full).toBe("Upgrade Walls can't be built in Hymnal now: build Walls first.");
  expect(unavailableText({ ...upgradeWalls, reason: 'Walls are at maximum fortification (+50%).' }, 'Hymnal', 4, null, 'Upgrade Walls').full)
    .toBe("Upgrade Walls can't be built in Hymnal now: Walls are at maximum fortification (+50%).");
  expect(unavailableText({ ...upgradeWalls, reason: "Only in Byzantium's first capital" }, 'Hymnal', 4, null, 'Walls of Constantinople').full)
    .toBe("Walls of Constantinople can't be built in Hymnal now: only in Byzantium's first capital.");
  expect(unavailableText({ ...upgradeWalls, reason: 'The Walls of Constantinople keep these Walls' }, 'Hymnal', 4, null, 'Upgrade Walls').full)
    .toBe("Upgrade Walls can't be built in Hymnal now: the Walls of Constantinople keep these Walls.");
  // Unit names, wonders, resources, yields and acronyms keep their own casing after the colon.
  const conscriptSpear: UnavailableOption = { item: { kind: 'Unit', unit: 'Spearman' }, cost: 20, reason: 'Spearman needs population 2 (Mass Conscription; currently 1).', production_banked: 0 };
  expect(unavailableText(conscriptSpear, 'Astra', 1, null, 'Spearman').full)
    .toBe("Spearman can't be built in Astra now: Spearman needs population 2 (Mass Conscription; currently 1).");
  for (const preserved of ['Royal Tomb is under way.', 'Iron is needed here.', 'Food is short here.', 'XP threshold not met.', 'VP limit reached.']) {
    expect(unavailableText({ ...lab, reason: preserved }, 'Astra', 4, null, 'Research Lab').full)
      .toBe(`Research Lab can't be built in Astra now: ${preserved}`);
  }
  expect(unavailableText(lab, 'Hymnal', 8, null, 'Research Lab').full).toBe("Research Lab can't be built in Hymnal now: build a University here first.");
});
it('labels progress by whose it is', () => {
  expect(progressText(15, 0, 78, true)).toBe('15/78 so far');
  expect(progressText(38, 38, 75, false)).toBe('38/75 kept');
  expect(progressText(0, 0, 75, false)).toBeNull();
});
it('leads a unit line with the newest unit the city can start, the one short of Iron under it', () => {
  const blocked = (unit: UnitKind) => ({ ...option(unit), resource_blocker: 'Needs 1 Iron: you have none yet.', supply_need: 'Iron' }) as ProductionOption;
  const choices = [option('Spearman'), blocked('Phalangite'), blocked('Pikeman'), option('Archer'), blocked('CompositeArcher')];
  const lines = unitLines(choices, 'India');
  const spear = lines.find((l) => l.main.item.kind === 'Unit' && l.main.item.unit === 'Spearman')!;
  expect(spear.better?.item).toEqual(option('Pikeman').item);
  expect(spear.older.map((o) => o.item)).toEqual([option('Phalangite').item]);
  expect(lines.find((l) => l.main.item.kind === 'Unit' && l.main.item.unit === 'Archer')!.better?.item).toEqual(option('CompositeArcher').item);
  expect(lines.flatMap((l) => [l.main, ...(l.better ? [l.better] : []), ...l.older])).toHaveLength(choices.length);
  // With nothing startable in the line, the newest unit still leads, with its reason on the card.
  expect(unitLines([blocked('Phalangite')], 'India')[0]).toMatchObject({ main: { item: option('Phalangite').item }, better: undefined });
  // A supplied line is unchanged.
  expect(unitLines([option('Spearman'), option('Phalangite')], 'India')[0]).toMatchObject({ main: { item: option('Phalangite').item }, better: undefined });
});

it('names what takes the Food instead of telling a city to work more of it', () => {
  expect(unavailableText(settler, 'Thebes', 1, { state: 'stagnant', turns: null }, 'Settler', 'the Royal Tomb takes its Food').line)
    .toBe('Needs 2 population · Thebes is not growing: the Royal Tomb takes its Food');
});

it('blocks queue moves and removes that strand dependent buildings while preserving legal edits', () => {
  const spear: ProductionItem = { kind: 'Unit', unit: 'Spearman' };
  const scout: ProductionItem = { kind: 'Unit', unit: 'Scout' };
  const granary: ProductionItem = { kind: 'Building', building: 'Granary' };
  const mill: ProductionItem = { kind: 'Building', building: 'Mill' };
  const works: ProductionItem = { kind: 'Building', building: 'FertilizerWorks' };
  const walls: ProductionItem = { kind: 'Building', building: 'Walls' };
  const upWalls: ProductionItem = { kind: 'Building', building: 'UpgradeWalls' };
  const musket: ProductionItem = { kind: 'Unit', unit: 'Musketman' };
  const forge: ProductionItem = { kind: 'Building', building: 'Forge' };
  const ctx = {
    producing: null as ProductionItem | null,
    options: [
      { item: spear } as ProductionOption,
      { item: scout } as ProductionOption,
      { item: granary } as ProductionOption,
      { item: mill } as ProductionOption,
      { item: walls } as ProductionOption,
      { item: musket, resource_blocker: 'Needs 10 Niter: you have 4. +2 a turn, ready in 3 turns.', supply_need: 'Niter' } as ProductionOption,
    ],
    unavailable: [
      { item: works, cost: 220, reason: 'Requires Mill', prerequisite_building: 'Mill', production_banked: 0 },
      { item: upWalls, cost: 240, reason: 'Build Walls first.', prerequisite_building: 'Walls', production_banked: 0 },
      settler,
    ] as UnavailableOption[],
    nameOf: (item: ProductionItem) => itemName(item, 'India'),
  };

  // Mill -> Fertilizer Works: moving before or removing Mill is blocked; unrelated reordering stays legal.
  const q1 = [spear, mill, scout, works];
  expect(queueEditBlocker(ctx, q1, [mill, spear, scout, works], { kind: 'move' })).toBeNull();
  expect(queueEditBlocker(ctx, q1, [spear, scout, mill, works], { kind: 'move' })).toBeNull();
  expect(queueEditBlocker(ctx, q1, [spear, mill, works, scout], { kind: 'move' })).toBeNull();
  expect(queueEditBlocker(ctx, q1, [spear, scout, works], { kind: 'remove', index: 1 }))
    .toBe('Fertilizer Works needs Mill. Remove Fertilizer Works first.');
  expect(queueEditBlocker(ctx, q1, [spear, mill, scout], { kind: 'remove', index: 3 })).toBeNull();

  const q2 = [mill, works];
  expect(queueEditBlocker(ctx, q2, [works, mill], { kind: 'move' })).toBe('Fertilizer Works needs Mill first.');
  expect(queueEditBlocker(ctx, q2, [works], { kind: 'remove', index: 0 }))
    .toBe('Fertilizer Works needs Mill. Remove Fertilizer Works first.');

  // 3-tier chain: Granary -> Mill -> Fertilizer Works.
  const chainCtx = {
    ...ctx,
    options: ctx.options.filter((o) => o.item !== mill),
    unavailable: [
      ...ctx.unavailable,
      { item: mill, cost: 180, reason: 'Requires Granary', prerequisite_building: 'Granary' as const, production_banked: 0 },
    ],
  };
  const q3 = [granary, mill, works];
  expect(queueEditBlocker(chainCtx, q3, [mill, granary, works], { kind: 'move' })).toBe('Mill needs Granary first.');
  expect(queueEditBlocker(chainCtx, q3, [granary, works, mill], { kind: 'move' })).toBe('Fertilizer Works needs Mill first.');
  expect(queueEditBlocker(chainCtx, q3, [mill, works], { kind: 'remove', index: 0 })).toBe('Mill needs Granary. Remove Mill first.');
  expect(queueEditBlocker(chainCtx, q3, [granary, works], { kind: 'remove', index: 1 })).toBe('Fertilizer Works needs Mill. Remove Fertilizer Works first.');
  expect(queueEditBlocker(chainCtx, q3, [granary, mill], { kind: 'remove', index: 2 })).toBeNull();

  // Walls -> Upgrade Walls.
  expect(queueEditBlocker(ctx, [walls, upWalls], [upWalls, walls], { kind: 'move' })).toBe('Upgrade Walls needs Walls first.');
  expect(queueEditBlocker(ctx, [walls, upWalls], [upWalls], { kind: 'remove', index: 0 }))
    .toBe('Upgrade Walls needs Walls. Remove Upgrade Walls first.');

  // Supply-blocked unit cannot be moved to or left at the head.
  expect(queueEditBlocker(ctx, [spear, musket], [musket, spear], { kind: 'move' }))
    .toBe('Musketman can’t start yet: needs 10 Niter.');
  expect(queueEditBlocker(ctx, [spear, musket], [musket], { kind: 'remove', index: 0 }))
    .toBe('Musketman can’t start yet: needs 10 Niter. Remove Musketman first.');

  // Continuing building at head cannot move back if it can no longer start fresh.
  const continuingCtx = {
    ...ctx,
    producing: forge,
    unavailable: [...ctx.unavailable, { item: forge, cost: 320, reason: 'Requires population 4 (currently 3)', production_banked: 0 }],
  };
  expect(queueEditBlocker(continuingCtx, [forge, spear], [spear, forge], { kind: 'move' }))
    .toBe('Forge can’t move back: needs 4 population.');
  expect(queueEditBlocker(continuingCtx, [forge, spear], [spear], { kind: 'remove', index: 0 })).toBeNull();

  // Stale item cleanup never deadlocks when two stale items sit in the queue.
  expect(queueEditBlocker(ctx, [spear, settler.item, settler.item], [spear, settler.item], { kind: 'remove', index: 1 })).toBeNull();
  expect(queueEditBlocker(ctx, [spear, settler.item], [settler.item, spear], { kind: 'move' }))
    .toBe('Settler can’t be built here: needs 2 population. Remove Settler first.');

  // Two stale Upgrade Walls with no Walls in the city can both be removed or stopped.
  expect(queueEditBlocker(ctx, [spear, upWalls, upWalls, scout], [spear, upWalls, scout], { kind: 'remove', index: 1 })).toBeNull();
  expect(queueEditBlocker(ctx, [spear, upWalls, upWalls, scout], [spear, upWalls, scout], { kind: 'remove', index: 2 })).toBeNull();
  expect(queueEditBlocker(ctx, [spear, upWalls, scout], [spear, scout], { kind: 'remove', index: 1 })).toBeNull();
  expect(queueEditBlocker(ctx, [spear, upWalls, upWalls, scout], [upWalls, spear, upWalls, scout], { kind: 'move' }))
    .toBe('Upgrade Walls needs Walls first.');
  // Even when Upgrade Walls was the active build before Walls were destroyed, stopping/removing both stays allowed.
  const lostWallsCtx = { ...ctx, producing: upWalls };
  expect(queueEditBlocker(lostWallsCtx, [upWalls, upWalls, scout], [scout, upWalls], { kind: 'remove', index: 0 })).toBeNull();
  expect(queueEditBlocker(lostWallsCtx, [upWalls, upWalls, scout], [upWalls, scout], { kind: 'remove', index: 1 })).toBeNull();

  // Two Tanks needing a working Factory: both no-Factory and built-but-idle Factory stay cleanable.
  const factory: ProductionItem = { kind: 'Building', building: 'Factory' };
  const tank: ProductionItem = { kind: 'Unit', unit: 'Tank' };
  const tankUnavail: UnavailableOption = { item: tank, cost: 514, reason: 'Needs a working Factory', production_banked: 0 };
  const noFactoryCtx = {
    ...ctx,
    buildings: [] as const,
    options: [...ctx.options, { item: factory } as ProductionOption],
    unavailable: [...ctx.unavailable, tankUnavail],
  };
  expect(queueEditBlocker(noFactoryCtx, [factory, tank], [tank, factory], { kind: 'move' }))
    .toBe('Tank needs Factory first.');
  expect(queueEditBlocker(noFactoryCtx, [factory, tank], [tank], { kind: 'remove', index: 0 }))
    .toBe('Tank needs Factory. Remove Tank first.');
  expect(queueEditBlocker(noFactoryCtx, [spear, tank, tank, scout], [spear, tank, scout], { kind: 'remove', index: 1 })).toBeNull();
  expect(queueEditBlocker(noFactoryCtx, [spear, tank, tank, scout], [spear, tank, scout], { kind: 'remove', index: 2 })).toBeNull();
  expect(queueEditBlocker({ ...noFactoryCtx, producing: tank }, [tank, tank, scout], [scout, tank], { kind: 'remove', index: 0 })).toBeNull();

  // When Factory is already built in the city but idle, wording uses the engine's exact reason instead of "needs Factory".
  const idleFactoryCtx = {
    ...ctx,
    buildings: ['Factory'] as const,
    unavailable: [...ctx.unavailable, tankUnavail],
  };
  expect(queueEditBlocker(idleFactoryCtx, [spear, tank, tank, scout], [spear, tank, scout], { kind: 'remove', index: 1 })).toBeNull();
  expect(queueEditBlocker(idleFactoryCtx, [spear, tank, tank, scout], [spear, tank, scout], { kind: 'remove', index: 2 })).toBeNull();
  expect(queueEditBlocker({ ...idleFactoryCtx, producing: tank }, [tank, tank, scout], [scout, tank], { kind: 'remove', index: 0 })).toBeNull();
  expect(queueEditBlocker(idleFactoryCtx, [spear, tank], [tank, spear], { kind: 'move' }))
    .toBe('Tank can’t be built here: needs a working Factory. Remove Tank first.');
});

it('prefers river or coast tiles for Marib Dam and Grand Canal in siteOption without blocking inland sites', () => {
  expect(prefersWaterSite('MaribDam')).toBe(true);
  expect(prefersWaterSite('GrandCanal')).toBe(true);
  expect(prefersWaterSite('GreatLibrary')).toBe(false);

  const tiles = Array.from({ length: 6 * 6 }, () => ({ terrain: 'Plains' as string, river: 0 }));
  // axial {q: 3, r: 2} -> offset (4, 2) -> index 16
  tiles[16]!.river = 1;
  // axial {q: 1, r: 2} -> offset (2, 2) -> index 14; neighbour east is (3, 2) -> index 15
  tiles[15]!.terrain = 'Coast';
  const view = { width: 6, height: 6, tiles } as unknown as PlayerView;

  expect(tileBordersWater(view, { q: 3, r: 2 })).toBe(true);
  expect(tileBordersWater(view, { q: 1, r: 2 })).toBe(true);
  expect(tileBordersWater(view, { q: 0, r: 0 })).toBe(false);

  const mk = (building: 'MaribDam' | 'GrandCanal' | 'GreatLibrary', q: number, r: number, lostFood = 0, banked = 0) => ({
    item: { kind: 'Wonder', building, tile: { q, r } },
    wonder: { tile: { q, r }, lost: { food: lostFood, production: 0, gold: 0, science: 0 } },
    cost: 360, production_stored: banked, production_banked: banked,
  }) as ProductionOption;

  // Water tile beats dry tile when tied on progress; lower yield loss breaks ties among water tiles.
  const picked = siteOption([mk('MaribDam', 0, 0, 0), mk('MaribDam', 3, 2, 3), mk('MaribDam', 1, 2, 1)], () => false, null, view);
  expect(picked?.item).toEqual({ kind: 'Wonder', building: 'MaribDam', tile: { q: 1, r: 2 } });

  // Banked progress on a dry tile still wins.
  const kept = siteOption([mk('GrandCanal', 0, 0, 0, 50), mk('GrandCanal', 3, 2, 0, 0)], () => false, null, view);
  expect(kept?.item).toEqual({ kind: 'Wonder', building: 'GrandCanal', tile: { q: 0, r: 0 } });

  // Non-water wonder keeps the first tile.
  const lib = siteOption([mk('GreatLibrary', 0, 0, 0), mk('GreatLibrary', 3, 2, 0)], () => false, null, view);
  expect(lib?.item).toEqual({ kind: 'Wonder', building: 'GreatLibrary', tile: { q: 0, r: 0 } });
});
