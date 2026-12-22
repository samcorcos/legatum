// The cases the iPhone app's Rust runs too (crates/client/src/account.rs), so the phone names a synced game, its day
// and a typed code as the web does.
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { cloudPeoplesLabel, savedDay, signInCode } from './platform/accountFlow';

const cases = JSON.parse(readFileSync(new URL('../../crates/client/src/account_cases.json', import.meta.url), 'utf8')) as {
  peoples: { faction: string; label: string; says: string }[];
  days: { at: string; now: string; says: string }[];
  codes: { typed: string; code: string | null }[];
};
/** The cases are written in UTC; `savedDay` reads the machine's own zone, so shift both times by it. */
const local = (iso: string) => {
  const at = new Date(iso);
  return new Date(at.getTime() + at.getTimezoneOffset() * 60_000);
};

describe('account words shared with the iPhone app', () => {
  it.each(cases.peoples)('peoples: $faction / $label', ({ faction, label, says }) => {
    expect(cloudPeoplesLabel({ faction, label })).toBe(says);
  });
  it.each(cases.days)('day: $at seen $now', ({ at, now, says }) => {
    expect(savedDay(local(at).toISOString(), local(now))).toBe(says);
  });
  it.each(cases.codes)('code: "$typed"', ({ typed, code }) => {
    expect(signInCode(typed)).toBe(code);
  });
});
