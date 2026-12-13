import { describe, expect, it } from 'vitest';
import { phoneDecisionLabel } from './EndTurnConfirmation';
import type { PlayerView } from '../types';

const view = {
  me: 0,
  players: [{ id: 0, faction: 'Switzerland' }],
  units: [{ id: 7, owner: 0, kind: 'Scout', pos: { q: 2, r: 0 } }, { id: 8, owner: 0, kind: 'Spearman', pos: { q: 0, r: 0 } }],
  cities: [{ id: 1, owner: 0, name: 'Bern', pos: { q: 0, r: 0 } }, { id: 2, owner: 1, name: 'Roma', pos: { q: 2, r: 1 } }],
} as unknown as PlayerView;

describe('phoneDecisionLabel', () => {
  it('names a unit by its name and your nearest city', () => {
    expect(phoneDecisionLabel(view, { kind: 'unit', id: 7, label: 'Scout #7: needs orders' })).toBe('Scout near Bern');
    expect(phoneDecisionLabel(view, { kind: 'unit', id: 8, label: 'Spearman #8: needs orders' })).toBe('Spearman in Bern');
  });
  it('asks for research plainly', () => {
    expect(phoneDecisionLabel(view, { kind: 'research', label: 'Choose research: the queue is empty' })).toBe('Choose what to research.');
  });
  it('keeps a broken order its own line', () => {
    const label = 'Scout #7: Path blocked. Change or remove its order.';
    expect(phoneDecisionLabel(view, { kind: 'unit', id: 7, label, fix: 'x' })).toBe(label);
  });
});
