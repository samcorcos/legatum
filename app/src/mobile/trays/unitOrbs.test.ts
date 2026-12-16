import { describe, expect, it } from 'vitest';
import { MAX_ORBS, pillageGain, shortBlocker, splitOrbs, type Orb } from './unitOrbs';

const orb = (key: string, extra: Partial<Orb> = {}): Orb => ({ key, label: key, icon: 'mark-move', onClick: () => {}, ...extra });

describe('splitOrbs', () => {
  it('keeps four orders for the tray (More takes the fifth place) and hands the rest to the unit page', () => {
    const { shown, rest } = splitOrbs(['upgrade', 'pillage', 'heal', 'rest', 'skip', 'retire'].map((k) => orb(k)));
    expect(shown.map((o) => o.key)).toEqual(['upgrade', 'pillage', 'heal', 'rest']);
    expect(rest.map((o) => o.key)).toEqual(['skip', 'retire']);
    expect(shown.length).toBe(MAX_ORBS - 1);
  });

  it('never pushes a queued order\'s Cancel or a red Disband off the tray, and keeps their place in the order', () => {
    const { shown, rest } = splitOrbs([orb('disband', { danger: true }), 'upgrade', 'pillage', 'heal', 'rest', 'skip'].map((o) => (typeof o === 'string' ? orb(o) : o)).concat(orb('cancel')));
    expect(shown.map((o) => o.key)).toEqual(['disband', 'upgrade', 'pillage', 'cancel']);
    expect(rest.map((o) => o.key)).toEqual(['heal', 'rest', 'skip']);
  });

  it('leaves a short list alone', () => {
    expect(splitOrbs([orb('rest'), orb('skip')])).toEqual({ shown: [expect.objectContaining({ key: 'rest' }), expect.objectContaining({ key: 'skip' })], rest: [] });
  });
});

describe('shortBlocker', () => {
  it('cuts a blocker sentence to the few words that fit under an orb', () => {
    expect(shortBlocker('Needs Gunpowder')).toBe('Needs Gunpowder');
    expect(shortBlocker('Needs 80 Gold (20 on hand)')).toBe('Needs 80 Gold');
    expect(shortBlocker('No Iron to spare after your queued orders.')).toBe('No Iron spare');
    expect(shortBlocker('Units upgrade only in your territory')).toBe('Not in your land');
    expect(shortBlocker('Inca units must stand in an own city to upgrade.')).toBe('Not in a city');
    expect(shortBlocker('Something else entirely.')).toBe('Not now');
  });
});

describe('pillageGain', () => {
  it('says what pillaging pays in the fewest words', () => {
    expect(pillageGain({ hp: 100, pillage: { improvement: 'Farm', gold: 30 } })).toBe('+30 Gold');
    expect(pillageGain({ hp: 100, pillage: { improvement: 'Farm', food: { city: 1, food: 8 } } as never })).toBe('+8 Food');
    expect(pillageGain({ hp: 70, pillage: { improvement: 'Farm', heal: 50 } })).toBe('+30 health');
    expect(pillageGain({ hp: 100, pillage: { improvement: 'Farm', heal: 50 } })).toBeUndefined();
    expect(pillageGain({ hp: 100, pillage: null })).toBeUndefined();
  });
});
