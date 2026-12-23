import { expect, it } from 'vitest';
import { possessiveName, verbFor } from './plural';

it('a plural people or a team of two takes a plural verb', () => {
  expect(['Mongols', 'Mongols · AI 2', 'Rome & Sparta', 'Barbarians', 'Rome', 'Athens'].map((n) => verbFor(n, 'get')))
    .toEqual(['get', 'get', 'get', 'get', 'gets', 'gets']);
});

it('a name ending in s takes only the apostrophe', () => {
  expect(['Mongols', 'Athens', 'Rome', 'Inca'].map(possessiveName)).toEqual(['Mongols’', 'Athens’', 'Rome’s', 'Inca’s']);
});
