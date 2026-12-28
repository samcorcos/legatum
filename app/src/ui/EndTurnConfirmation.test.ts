import { describe, expect, it } from 'vitest';
import { endTurnPrimaryLabel } from './EndTurnConfirmation';

describe('endTurnPrimaryLabel', () => {
  it('names every pending decision kind without falling through to research', () => {
    expect(endTurnPrimaryLabel({ kind: 'diplomacy', id: 1, team: 2, label: 'Peace offer' }, [])).toBe('Answer offer');
    expect(endTurnPrimaryLabel({ kind: 'diplomacy', id: 1, team: 2, call: true, label: 'Call to arms' }, [])).toBe('Answer call to arms');
    expect(endTurnPrimaryLabel({ kind: 'siege', id: 1, label: 'Bern is under attack' }, [])).toBe('Go to the city');
    expect(endTurnPrimaryLabel({ kind: 'goal', action: 'Swarm', title: 'Kindle the New Fire', line: '+3 VP, kept for good', label: 'Kindle the New Fire: +3 VP, kept for good' }, [])).toBe('Kindle the New Fire');
    expect(endTurnPrimaryLabel({ kind: 'goal', action: 'Colonia', title: 'Veteran ready: Colonia Victrix', act: 'Select the veteran', line: 'Level 3 melee veteran · +3 VP while you hold it', label: 'Veteran ready: Colonia Victrix' }, [])).toBe('Select the veteran');
    expect(endTurnPrimaryLabel({ kind: 'freeTechs', label: 'Choose 2 free technologies' }, [])).toBe('Choose 2 free technologies');
    expect(endTurnPrimaryLabel({ kind: 'promotion', id: 4, label: 'Promote Crossbowman: choose a veteran specialization' }, [])).toBe('Promote the Crossbowman');
    expect(endTurnPrimaryLabel({ kind: 'promotion', id: 5, label: 'Promote Fighter: choose an air specialization' }, [])).toBe('Promote the Fighter');
    expect(endTurnPrimaryLabel({ kind: 'treasury', target: null, label: 'Treasury -5 next turn' }, [])).toBe('Fix the treasury');
    expect(endTurnPrimaryLabel({ kind: 'unit', id: 7, label: 'Scout #7: needs orders' }, [])).toBe('Give the Scout orders');
    expect(endTurnPrimaryLabel({ kind: 'air', id: 9, city: 1, label: 'Fighter in Bern: needs orders' }, [])).toBe('Review the aircraft');
    expect(endTurnPrimaryLabel({ kind: 'city', id: 1, label: 'Choose what Bern builds' }, [])).toBe('Choose production');
    expect(endTurnPrimaryLabel({ kind: 'city', id: 1, label: 'Choose the wonder in Bern' }, [])).toBe('Choose the wonder');
    expect(endTurnPrimaryLabel({ kind: 'research', label: 'Choose research: the queue is empty' }, [])).toBe('Choose research');
  });

  it('handles away players and empty decision lists', () => {
    expect(endTurnPrimaryLabel(null, [])).toBe('Keep planning');
    expect(endTurnPrimaryLabel(null, [{ name: 'Alice' }])).toBe('Wait for Alice');
    expect(endTurnPrimaryLabel(null, [{ name: 'Alice' }, { name: 'Bob' }])).toBe('Wait for them');
  });
});
