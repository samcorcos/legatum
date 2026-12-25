// The people cards for the native iPhone screens (NativePeople.swift): the phone's own words (peopleCard.ts) written
// out to app/public/guide/peoples.json, which the web build carries and the app bundles, like the Guide's phone.json.
// The sheets stay the one source: this test fails when the file no longer matches them.
// Refresh it with: PEOPLES_WRITE=1 npx vitest run src/mobile/pregame/peopleCardExport.test.ts
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { FACTIONS } from '../../data';
import { AMOUNT_ICON, RESOURCE_UNITS, splitAmounts } from '../../ui/amountParts';
import { peopleCard, ROSTER_CHOICES, RULES_LINK } from './peopleCard';

const FILE = new URL('../../../public/guide/peoples.json', import.meta.url);

/** A line in pieces, as `Amounts` draws it: words, and amounts whose unit is an icon (a resource keeps its word). */
interface Piece { t: string; n?: string; icon?: string }
const pieces = (text: string): Piece[] => splitAmounts(text).map((s) => {
  if ('text' in s) return { t: s.text };
  const { sign, n, unit } = s.amount;
  const t = `${sign}${n} ${unit}`;
  return RESOURCE_UNITS.includes(unit) ? { t } : { t, n: `${sign}${n}`, icon: AMOUNT_ICON[unit] };
});

const peoples = ROSTER_CHOICES.map((f) => {
  const card = peopleCard(f);
  return {
    ...card,
    note: card.note && pieces(card.note),
    strengths: card.strengths.map(pieces),
    price: card.price && pieces(card.price),
    goal: card.goal && { name: card.goal.name, terms: pieces(card.goal.terms) },
  };
});
const live = { version: 1, source: 'app/src/mobile/pregame/peopleCard.ts', rules: RULES_LINK, peoples };

describe('the native people cards', () => {
  it('match the phone’s cards (PEOPLES_WRITE=1 refreshes them)', () => {
    const text = `${JSON.stringify(live, null, 1)}\n`;
    if (process.env.PEOPLES_WRITE) writeFileSync(FILE, text);
    expect(readFileSync(FILE, 'utf8'), 'app/public/guide/peoples.json is out of date: run PEOPLES_WRITE=1 npx vitest run src/mobile/pregame/peopleCardExport.test.ts').toBe(text);
  });

  it('give every people an identity, a motto, a strength, a price and a goal with its VP', () => {
    expect(peoples.map((p) => p.id).sort()).toEqual(['Random', ...FACTIONS].sort());
    for (const p of peoples.filter((c) => c.id !== 'Random')) {
      expect(p.identity && p.motto, p.id).toBeTruthy();
      expect(p.strengths.length, p.id).toBeGreaterThan(0);
      expect(p.price, p.id).not.toBeNull();
      expect(p.goal?.terms.some((t) => t.icon === 'vp'), p.id).toBe(true);
      // The goal's name alone explains nothing: its line opens with what to do, then what it scores.
      expect(p.goal?.terms.map((t) => t.t).join(''), p.id).toMatch(/^[A-Z][a-z]+ .+\. \+2\sVP .+\.$/);
    }
  });

  it('read as the same sentences, with icons the app has', () => {
    for (const f of ROSTER_CHOICES) {
      const card = peopleCard(f);
      for (const line of [...card.strengths, card.price ?? '', card.goal?.terms ?? '']) {
        const spoken = pieces(line).map((p) => p.t).join('');
        expect(spoken.replace(/\s/g, ' ')).toBe(line.replace(/\s/g, ' '));
        for (const { icon } of pieces(line)) {
          if (icon) expect(existsSync(new URL(`../../assets/icons/${icon}.svg`, import.meta.url)), icon).toBe(true);
        }
      }
    }
  });
});
