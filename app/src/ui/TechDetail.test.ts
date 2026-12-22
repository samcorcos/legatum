import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { PlayerView, TechUnlock } from '../types';
import { UnlockDetail } from './TechDetail';

const unlock = {
  item: { kind: 'Unit', unit: 'StealthFighter' }, name: 'Stealth Fighter', cost: 600, buy_cost: 1050, upgrade_cost: null, upgrade_from: null, yields: {},
  cities: [{ city: 1, blocker: null, build_turns: 5 }],
} as unknown as TechUnlock;
const view = { me: 0, turn: 100, turn_limit: 300, players: [{ id: 0, faction: 'Rome' }], cities: [{ id: 1, name: 'Roma', owner: 0 }] } as unknown as PlayerView;
const text = (turns: number) => renderToStaticMarkup(createElement(UnlockDetail, { view, unlock, turns })).replace(/<[^>]+>/g, '');

describe('research forecast', () => {
  it('names the turn of the first build, and never one after the last turn', () => {
    expect(text(10)).toContain('First Stealth Fighter ≈ turn 114 in Roma');
    // The last turn itself still counts.
    expect(text(196)).toContain('≈ turn 300 in Roma');
    expect(text(197)).toContain('First Stealth Fighter: after the game ends');
    expect(text(197)).not.toContain('turn 301');
  });
});
