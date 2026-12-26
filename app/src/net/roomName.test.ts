import { expect, it } from 'vitest';
import { listedRoomName } from './roomName';

it('names a room from its id with two plain words and a number', () => {
  expect(listedRoomName('abcdefghijkmnpqr')).toBe('Amber Bridge 67');
  expect(listedRoomName('99999999')).toBe('Scarlet Valley 23');
  expect(listedRoomName('abcdefghijkmnpqr')).toBe(listedRoomName('abcdzzzz'));
});

it('only ever uses its own words', () => {
  const alphabet = 'abcdefghijkmnpqrstuvwxyz23456789';
  for (const a of alphabet) for (const b of alphabet) expect(listedRoomName(`${a}${b}xy`)).toMatch(/^[A-Z][a-z]+ [A-Z][a-z]+ \d\d$/);
});

it('handles empty, short, uppercase, and adversarial room ids without leaking input', () => {
  for (const bad of ['', 'a', 'ab', 'abc', '<script>alert(1)</script>', '__proto__', 'constructor', '😀🔥💀🚀', 'UPPERCASE']) {
    const out = listedRoomName(bad);
    expect(out).toMatch(/^[A-Z][a-z]+ [A-Z][a-z]+ \d\d$/);
    expect(out).not.toContain('<');
  }
});
