import { describe, expect, it } from 'vitest';
import { siegePropFor } from './siegeProps';
import type { PlayerView, TechId, UnitKind, UnitView } from './types';

const view = (...known: TechId[]) => ({ me: 0, research: { known }, players: [] }) as unknown as PlayerView;
const unit = (kind: UnitKind, siege = true) => ({ owner: 0, kind, military: true, siege }) as unknown as UnitView;
const all: TechId[] = ['Mathematics', 'Machinery', 'Metallurgy'];

describe('siege gear belongs to the unit\'s own era (user, 2026-10-28)', () => {
  it('ancient and medieval units wear the gear of the siege tier', () => {
    expect(siegePropFor(view('Mathematics'), unit('Archer'))).toBe('catapult');
    expect(siegePropFor(view('Mathematics', 'Machinery'), unit('Crossbowman'))).toBe('trebuchet');
    expect(siegePropFor(view(...all), unit('Crossbowman'))).toBe('trebuchet');
    expect(siegePropFor(view('Mathematics'), unit('Crossbowman'))).toBe('catapult');
    expect(siegePropFor(view('Mathematics'), unit('Spearman'))).toBe('ladders');
    expect(siegePropFor(view(...all), unit('Pikeman'))).toBe('siege-tower');
    expect(siegePropFor(view(...all), unit('Pikeman', false))).toBeNull();
  });
  it('the prop is capped by the unit\'s own era, whatever the tier (designer, 2026-10-28)', () => {
    for (const kind of ['Archer', 'CompositeArcher'] as const) {
      for (const known of [['Mathematics'], ['Mathematics', 'Machinery'], all] as TechId[][]) expect(siegePropFor(view(...known), unit(kind)), `${kind} ${known.length}`).toBe('catapult');
    }
    expect(siegePropFor(view(...all), unit('Spearman'))).toBe('siege-tower');
    expect(siegePropFor(view('Mathematics'), unit('Spearman'))).toBe('ladders');
  });
  it('Renaissance units get the bombard or ladders, never a catapult or siege tower', () => {
    expect(siegePropFor(view('Mathematics'), unit('Arquebusier'))).toBe('bombard');
    expect(siegePropFor(view(...all), unit('Arquebusier'))).toBe('bombard');
    expect(siegePropFor(view(...all), unit('Musketman'))).toBe('ladders');
  });
  it('Industrial and later units have Siege built in and wear no gear (designer, 2026-10-28)', () => {
    for (const kind of ['Rifleman', 'FieldCannon', 'Cavalry', 'Infantry', 'Artillery', 'Tank'] as const) {
      expect(siegePropFor(view(...all), unit(kind, false)), kind).toBeNull();
      expect(siegePropFor(view(...all), unit(kind)), kind).toBeNull();
    }
  });
  it('rival Classical units with Siege (e.g. Mongols after Mathematics) show tier I gear', () => {
    const rivalView = {
      me: 0,
      research: { known: [] },
      players: [{ id: 1, faction: 'Mongols', era: 1 }],
    } as unknown as PlayerView;
    const rivalUnit = (kind: UnitKind, siege = true) => ({ owner: 1, kind, military: true, siege }) as unknown as UnitView;
    expect(siegePropFor(rivalView, rivalUnit('Archer'))).toBe('catapult');
    expect(siegePropFor(rivalView, rivalUnit('CompositeArcher'))).toBe('catapult');
    expect(siegePropFor(rivalView, rivalUnit('Phalangite'))).toBe('ladders');
    expect(siegePropFor(rivalView, rivalUnit('Spearman'))).toBe('ladders');
    expect(siegePropFor(rivalView, rivalUnit('Archer', false))).toBeNull();
  });
});
