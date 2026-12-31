import { expect, it } from 'vitest';
import { TECH_DIFFUSION_EDUCATION } from '../data';
import type { PlayerView, TechId, TechOption } from '../types';
import { techDiscountText } from './techDiscount';

const FACTIONS = ['India', 'Athens', 'Mongols', 'Rome', 'Sparta', 'Germany', 'Inca'];
const view = (known: TechId[] = []) => ({
  team: 0, research: { known },
  players: FACTIONS.map((faction, id) => ({ id, team: id, name: faction, faction })),
}) as unknown as PlayerView;
const text = (known_by: number, cheaper_from?: number[], known?: TechId[]) =>
  techDiscountText(view(known), { tech: 'Writing', known_by, cheaper_from } as unknown as TechOption);

it('says who makes a technology cheaper, and by how much', () => {
  expect(text(1, [1])).toBe('Athens knows it: 10% cheaper.');
  expect(text(1, [2])).toBe('The Mongols know it: 10% cheaper.');
  expect(text(2, [1, 3])).toBe('Athens and Rome know it: 20% cheaper.');
  expect(text(1, [1], ['Education'])).toBe(`Athens knows it: ${10 + TECH_DIFFUSION_EDUCATION}% cheaper.`);
});

it('says a trade road would help, without naming who knows it', () => {
  expect(text(1)).toBe('1 other empire knows it. An open trade road to it would make this cheaper.');
  expect(text(3)).toBe('3 other empires know it. An open trade road to one would make this cheaper.');
  expect(text(3, [1])).toBe('Athens knows it: 10% cheaper. 2 more empires know it. An open trade road to one would make this cheaper still.');
});

it('says nothing when nobody else knows it, and offers no road past the cap', () => {
  expect(text(0)).toBeNull();
  expect(text(6, [1, 2, 3, 4, 5])).toBe('Athens, the Mongols, Rome, Sparta and Germany know it: 50% cheaper.');
});
