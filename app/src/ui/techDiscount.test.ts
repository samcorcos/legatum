import { expect, it } from 'vitest';
import { TECH_DIFFUSION_EDUCATION } from '../data';
import type { PlayerView, TechId, TechOption } from '../types';
import { techDiscountText } from './techDiscount';

const FACTIONS = ['India', 'Athens', 'Mongols', 'Rome', 'Sparta', 'Germany', 'Inca'];
const view = (known: TechId[] = [], met?: number[]) => ({
  team: 0, research: { known }, diplomacy: { met, relations: [] },
  players: FACTIONS.map((faction, id) => ({ id, team: id, name: faction, faction, alive: true })),
}) as unknown as PlayerView;
const text = (known_by: number, cheaper_from?: number[], known?: TechId[], met?: number[]) =>
  techDiscountText(view(known, met), { tech: 'Writing', known_by, cheaper_from } as unknown as TechOption);

it('says who makes a technology cheaper, and by how much', () => {
  expect(text(1, [1])).toBe('Athens makes this 20% cheaper.');
  expect(text(1, [2])).toBe('The Mongols make this 20% cheaper.');
  expect(text(2, [1, 3])).toBe('Athens and Rome make this 40% cheaper.');
  expect(text(1, [1], ['Education'])).toBe(`Athens makes this ${20 + TECH_DIFFUSION_EDUCATION}% cheaper.`);
});

it('says a trade road would help, without naming who knows it', () => {
  expect(text(1)).toBe('1 other empire knows it. Open a trade road with that empire to make this cheaper.');
  expect(text(3)).toBe('3 other empires know it. Open a trade road with one of them to make this cheaper.');
  expect(text(3, [1])).toBe('Athens makes this 20% cheaper. 2 more empires know it: open a trade road with one of them to save more.');
});

it('says to meet an empire first while one is still unknown', () => {
  expect(text(1, [], [], [1])).toBe('1 other empire knows it. Meet that empire and open a trade road to make this cheaper.');
  expect(text(3, [1], [], [1])).toBe('Athens makes this 20% cheaper. 2 more empires know it: meet one of them and open a trade road to save more.');
  expect(text(3, [1], [], [1, 2, 3, 4, 5, 6])).not.toMatch(/meet/i);
});

it('says nothing when nobody else knows it, and offers no road past the cap', () => {
  expect(text(0)).toBeNull();
  expect(text(6, [1, 2, 3, 4, 5])).toBe('Athens, the Mongols, Rome, Sparta and Germany make this 50% cheaper.');
  expect(text(4, [1, 2, 3])).toBe('Athens, the Mongols and Rome make this 50% cheaper.');
  expect(text(4, [1, 2, 3], ['Education'])).toBe(`Athens, the Mongols and Rome make this ${50 + TECH_DIFFUSION_EDUCATION}% cheaper.`);
});
