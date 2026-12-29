// The desktop-native layer must not slide back into adapting the older panels, and the older layout only shrinks
// (docs/design/desktop-native/03-plan.md, rules 1 and 3).
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';

const SRC = join(__dirname, '..');
const walk = (dir: string): string[] => readdirSync(dir).flatMap((f) => { const p = join(dir, f); return statSync(p).isDirectory() ? walk(p) : [p]; });
const files = walk(SRC).filter((f) => !f.includes('/wasm-pkg/'));

/** Shared primitives and view-model modules under ui/ that the desktop layer may use. Panels are never on this list. */
const SHARED_UI = new Set(['index', 'bits', 'glyph', 'Amounts', 'forecastWarnings', 'eraResearch', 'productionPurchases', 'SupplyChips', 'premium', 'DecadenceNote', 'settle', 'ask/AskLink']);

describe('desktop-native boundary', () => {
  it('only legacy.tsx imports the older panels, and no desktop stylesheet uses a media query on the window size', () => {
    const bad: string[] = [];
    for (const f of files.filter((x) => x.includes('/desktop/') && !x.endsWith('.test.ts'))) {
      const text = readFileSync(f, 'utf8'), name = relative(SRC, f);
      if (f.endsWith('.css')) { if (/@media[^{]*(max|min)-(width|height)/.test(text)) bad.push(`${name}: window-size media query`); continue; }
      if (name === 'desktop/legacy.tsx') continue;
      for (const m of text.matchAll(/from '((?:\.\.\/)+)(ui|screens|celebrate|mobile)\/([\w./]+)'/g))
        if (m[2] !== 'ui' || !SHARED_UI.has(m[3]!)) bad.push(`${name}: imports ${m[2]}/${m[3]}`);
    }
    expect(bad).toEqual([]);
  });

  it('the old layout only shrinks: short-window blocks and distinct stacking levels never go up', () => {
    const css = files.filter((f) => f.endsWith('.css')).map((f) => readFileSync(f, 'utf8')).join('\n');
    const short = css.match(/max-height:\s*700px/g)?.length ?? 0;
    const levels = new Set([...css.matchAll(/z-index:\s*(-?\d+)/g)].map((m) => m[1])).size;
    // Lower these as each increment deletes what it replaces; the short-window blocks end at 0.
    expect(short).toBeLessThanOrEqual(SHORT_CEILING);
    expect(levels).toBeLessThanOrEqual(LEVEL_CEILING);
  });
});
const SHORT_CEILING = 30, LEVEL_CEILING = 35;
