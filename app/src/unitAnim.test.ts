import { describe, expect, it } from 'vitest';
import type { UnitKind } from './types';
import { cycleDurationMs, selectAnimCell, syncedAttackElapsedMs, unitAnimMeta, unitSpriteIdleEnabled, unitSpriteMode, type UnitAnimMeta } from './unitAnim';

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
  it('defaults to off with idle disabled so default playtests are unaffected', () => {
    expect(unitSpriteMode()).toBe('off');
    expect(unitSpriteIdleEnabled()).toBe(false);
  });

  it('wraps looping move frames and selects row by facing', () => {
    expect(selectAnimCell(SAMPLE_META, 'move', 'se', 0)).toEqual({ col: 0, row: 0 });
    expect(selectAnimCell(SAMPLE_META, 'move', 'sw', 250)).toEqual({ col: 2, row: 1 });
    expect(selectAnimCell(SAMPLE_META, 'move', 'se', 850)).toEqual({ col: 0, row: 0 });
  });

  it('clamps non-looping attack frames at the final recovery frame', () => {
    expect(selectAnimCell(SAMPLE_META, 'attack', 'se', 0)).toEqual({ col: 0, row: 0 });
    expect(selectAnimCell(SAMPLE_META, 'attack', 'se', 9999)).toEqual({ col: 7, row: 0 });
    expect(cycleDurationMs(SAMPLE_META, 'attack', 'se')).toBe(800);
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
});
