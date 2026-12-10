import { describe, expect, it } from 'vitest';
import type { Faction, UnitKind } from './types';
import { selectAnimCell, syncedAttackElapsedMs, unitAnimMeta, unitSpriteIdleEnabled, unitSpriteMode, type UnitAnimMeta } from './unitAnim';

const SAMPLE_META: UnitAnimMeta = {
  slug: 'spearman',
  mode: 'painterly',
  stoneBase: false,
  cell: [128, 128],
  pivot: [64, 114],
  facings: ['se', 'sw'],
  frames: 8,
  cycles: {
    idle: { fps: { se: 6, sw: 6 }, loop: true, sheet: 'spearman-idle-sheet.webp' },
    move: { fps: { se: 10, sw: 10 }, loop: true, sheet: 'spearman-move-sheet.webp' },
    attack: { fps: { se: 10, sw: 10 }, loop: false, sheet: 'spearman-attack-sheet.webp', contactFrame: 3 },
  },
};

describe('unitAnim', () => {
  it('defaults to painterly with idle enabled while allowing explicit off opt-out', () => {
    expect(unitSpriteMode()).toBe('painterly');
    expect(unitSpriteIdleEnabled()).toBe(true);
    expect(unitAnimMeta('Spearman', undefined, 'off')).toBeNull();
  });

  it('wraps looping move frames and selects row by facing', () => {
    expect(selectAnimCell(SAMPLE_META, 'move', 'se', 0)).toEqual({ col: 0, row: 0 });
    expect(selectAnimCell(SAMPLE_META, 'move', 'sw', 250)).toEqual({ col: 2, row: 1 });
    expect(selectAnimCell(SAMPLE_META, 'move', 'se', 850)).toEqual({ col: 0, row: 0 });
  });

  it('clamps non-looping attack frames at the final recovery frame', () => {
    expect(selectAnimCell(SAMPLE_META, 'attack', 'se', 0)).toEqual({ col: 0, row: 0 });
    expect(selectAnimCell(SAMPLE_META, 'attack', 'se', 9999)).toEqual({ col: 7, row: 0 });
  });

  it('synchronizes attack contactFrame to dt = 0', () => {
    const atContact = syncedAttackElapsedMs(SAMPLE_META, 'se', 0);
    expect(atContact).not.toBeNull();
    expect(selectAnimCell(SAMPLE_META, 'attack', 'se', atContact!)).toEqual({ col: 3, row: 0 });
    expect(syncedAttackElapsedMs(SAMPLE_META, 'se', -1000)).toBeNull();
    expect(syncedAttackElapsedMs(SAMPLE_META, 'se', 1000)).toBeNull();
  });

  it('resolves bundled painterly atlases for Spearman, Mongols Keshig, and Field Cannon', () => {
    expect(unitAnimMeta('Spearman', undefined, 'painterly')?.slug).toBe('spearman');
    expect(unitAnimMeta('Cataphract', 'Mongols', 'painterly')).toMatchObject({
      slug: 'keshig',
      stoneBase: false,
      cycles: { attack: { contactFrame: 3, attackKind: 'ranged' } },
    });
    expect(unitAnimMeta('FieldCannon', undefined, 'painterly')).toMatchObject({
      slug: 'field-cannon',
      stoneBase: false,
      cycles: { attack: { contactFrame: 1, attackKind: 'ranged' } },
    });
    expect(unitAnimMeta('Cataphract', 'Mongols', 'off')).toBeNull();
    expect(unitAnimMeta('FieldCannon', undefined, 'off')).toBeNull();
  });

  it('resolves bundled painterly atlases for all 10 Batch 1 Ancient/Classical/Medieval units', () => {
    const combatCases: Array<[UnitKind, string, 'melee' | 'ranged', number]> = [
      ['Scout', 'scout', 'melee', 3],
      ['Archer', 'archer', 'ranged', 4],
      ['Horseman', 'horseman', 'melee', 4],
      ['Phalangite', 'phalangite', 'melee', 4],
      ['CompositeArcher', 'composite-archer', 'ranged', 1],
      ['Cataphract', 'cataphract', 'melee', 4],
      ['Pikeman', 'pikeman', 'melee', 3],
      ['Crossbowman', 'crossbowman', 'ranged', 4],
      ['Knight', 'knight', 'melee', 4],
    ];
    for (const [kind, slug, attackKind, contactFrame] of combatCases) {
      expect(unitAnimMeta(kind, undefined, 'painterly')).toMatchObject({
        slug,
        mode: 'painterly',
        stoneBase: false,
        cycles: {
          idle: { loop: true },
          move: { loop: true },
          attack: { loop: false, attackKind, contactFrame },
        },
      });
      expect(unitAnimMeta(kind, undefined, 'off')).toBeNull();
    }
    const settler = unitAnimMeta('Settler', undefined, 'painterly');
    expect(settler).toMatchObject({
      slug: 'settler',
      mode: 'painterly',
      stoneBase: false,
      cycles: {
        idle: { loop: true },
        move: { loop: true },
      },
    });
    expect(settler?.cycles.attack).toBeUndefined();
    expect(unitAnimMeta('Settler', undefined, 'off')).toBeNull();
  });

  it('resolves bundled painterly atlases for all 11 Batch 2 Renaissance/Industrial/Machine/Modern units', () => {
    const cases: Array<[UnitKind, string, 'melee' | 'ranged', number]> = [
      ['Musketman', 'musketman', 'melee', 3],
      ['Arquebusier', 'arquebusier', 'ranged', 3],
      ['Cuirassier', 'cuirassier', 'melee', 3],
      ['Rifleman', 'rifleman', 'melee', 1],
      ['Cavalry', 'cavalry', 'melee', 2],
      ['TrenchInfantry', 'trench-infantry', 'melee', 3],
      ['Howitzer', 'howitzer', 'ranged', 1],
      ['EarlyTank', 'landship', 'melee', 1],
      ['Infantry', 'infantry', 'melee', 3],
      ['Artillery', 'artillery', 'ranged', 1],
      ['Tank', 'tank', 'melee', 1],
    ];
    for (const [kind, slug, attackKind, contactFrame] of cases) {
      expect(unitAnimMeta(kind, undefined, 'painterly')).toMatchObject({
        slug,
        mode: 'painterly',
        stoneBase: false,
        cycles: {
          idle: { loop: true },
          move: { loop: true },
          attack: { loop: false, attackKind, contactFrame },
        },
      });
      expect(unitAnimMeta(kind, undefined, 'off')).toBeNull();
    }
  });

  it('resolves bundled painterly atlases for all 16 Batch 3 & 4 Contemporary/Future core + Faction Unique units', () => {
    const cases: Array<[UnitKind, Faction | undefined, string, 'melee' | 'ranged', number]> = [
      ['MechanisedInfantry', undefined, 'mechanised-infantry', 'melee', 2],
      ['RocketArtillery', undefined, 'rocket-artillery', 'ranged', 4],
      ['MainBattleTank', undefined, 'main-battle-tank', 'melee', 1],
      ['HunterKiller', undefined, 'hunter-killer', 'melee', 2],
      ['CombatDrone', undefined, 'drone-swarm', 'ranged', 3],
      ['AutonomousArmour', undefined, 'autonomous-armour', 'melee', 1],
      ['Spearman', 'Sparta', 'spartan-hoplite', 'melee', 4],
      ['Spearman', 'Aztecs', 'eagle-warrior', 'melee', 2],
      ['Archer', 'Egypt', 'chariot-archer', 'ranged', 4],
      ['Phalangite', 'Rome', 'legionary', 'melee', 4],
      ['Phalangite', 'Celts', 'gaesatae', 'melee', 3],
      ['CompositeArcher', 'Athens', 'peltast', 'ranged', 3],
      ['Pikeman', 'Switzerland', 'reislaufer', 'melee', 3],
      ['Pikeman', 'Byzantium', 'tagmatic-soldier', 'melee', 3],
      ['Knight', 'India', 'war-elephant', 'melee', 3],
      ['Tank', 'Germany', 'panzer', 'melee', 1],
      ['Cavalry', 'Russia', 'cossack', 'melee', 4],
      ['Archer', 'Inca', 'warakaq', 'ranged', 3],
    ];
    for (const [kind, faction, slug, attackKind, contactFrame] of cases) {
      expect(unitAnimMeta(kind, faction, 'painterly')).toMatchObject({
        slug,
        mode: 'painterly',
        stoneBase: false,
        cycles: {
          idle: { loop: true },
          move: { loop: true },
          attack: { loop: false, attackKind, contactFrame },
        },
      });
      expect(unitAnimMeta(kind, faction, 'off')).toBeNull();
    }
  });

  it('resolves bundled painterly atlases for all 15 Batch 5 Barbarian raiders and falls back cleanly', () => {
    const cases: Array<[UnitKind, string, 'melee' | 'ranged', number]> = [
      ['Scout', 'barbarian-scout', 'melee', 3],
      ['Spearman', 'barbarian-spearman', 'melee', 3],
      ['Archer', 'barbarian-archer', 'ranged', 3],
      ['Pikeman', 'barbarian-pikeman', 'melee', 3],
      ['Crossbowman', 'barbarian-crossbowman', 'ranged', 3],
      ['Musketman', 'barbarian-musketman', 'melee', 3],
      ['Arquebusier', 'barbarian-arquebusier', 'ranged', 1],
      ['Rifleman', 'barbarian-rifleman', 'melee', 2],
      ['FieldCannon', 'barbarian-field-cannon', 'ranged', 2],
      ['TrenchInfantry', 'barbarian-trench-infantry', 'melee', 3],
      ['Howitzer', 'barbarian-howitzer', 'ranged', 1],
      ['Infantry', 'barbarian-infantry', 'melee', 2],
      ['Artillery', 'barbarian-artillery', 'ranged', 1],
      ['MechanisedInfantry', 'barbarian-mechanised-infantry', 'melee', 3],
      ['RocketArtillery', 'barbarian-rocket-artillery', 'ranged', 2],
    ];
    for (const [kind, slug, attackKind, contactFrame] of cases) {
      expect(unitAnimMeta(kind, undefined, 'painterly', true)).toMatchObject({
        slug,
        mode: 'painterly',
        stoneBase: false,
        cycles: {
          idle: { loop: true },
          move: { loop: true },
          attack: { loop: false, attackKind, contactFrame },
        },
      });
      expect(unitAnimMeta(kind, undefined, 'off', true)).toBeNull();
    }
    // A barbarian unit kind without a dedicated raider painting falls back to its standard animated sheet.
    expect(unitAnimMeta('Horseman', undefined, 'painterly', true)?.slug).toBe('horseman');
  });
});
