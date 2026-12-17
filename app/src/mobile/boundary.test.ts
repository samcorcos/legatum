// The phone-native layer must not slide back into adapting desktop panels (docs/design/phone-native/03-plan.md).
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';

const SRC = join(__dirname, '..');
const walk = (dir: string): string[] => readdirSync(dir).flatMap((f) => { const p = join(dir, f); return statSync(p).isDirectory() ? walk(p) : [p]; });
const files = walk(SRC).filter((f) => !f.includes('/wasm-pkg/'));

/** Shared primitives and view-model modules under ui/ that the phone layer may use. Panels are never on this list. */
const SHARED_UI = new Set(['index', 'bits', 'Amounts', 'forecastWarnings', 'eraResearch', 'productionPurchases', 'SupplyChips', 'techCardUnlocks', 'useCityAlarms', 'unitCardModel', 'glyph', 'TallyMarks', 'goalText', 'productionChoices', 'advisorModel', 'ageCard/payDialog', 'useReducedMotion', 'guideState', 'dealQuotes']);
/** Pure moment models under celebrate/ (no JSX, no stylesheet) that the phone's moment plates read. The takeovers are never on it. */
const SHARED_CELEBRATE = new Set(['moments', 'momentActions', 'momentFilms', 'filmManifest', 'eraArt', 'eraCinematic', 'eraUp', 'scoreCheckCards', 'greetings', 'naming', 'unitIntroModel', 'alarms', 'momentArt', 'raidFilmModel', 'unlockCard', 'vpCards']);

describe('phone-native boundary', () => {
  it('only legacy.tsx imports the older panels, and no mobile stylesheet uses a width media query', () => {
    const bad: string[] = [];
    for (const f of files.filter((x) => x.includes('/mobile/') && !x.endsWith('.test.ts'))) {
      const text = readFileSync(f, 'utf8'), name = relative(SRC, f);
      if (f.endsWith('.css')) { if (/@media[^{]*(max|min)-width/.test(text)) bad.push(`${name}: width media query`); continue; }
      if (name === 'mobile/legacy.tsx') continue;
      for (const m of text.matchAll(/from '((?:\.\.\/)+)(ui|screens|celebrate)\/([\w./]+)'/g))
        if (!(m[2] === 'ui' ? SHARED_UI : m[2] === 'celebrate' ? SHARED_CELEBRATE : new Set()).has(m[3]!)) bad.push(`${name}: imports ${m[2]}/${m[3]}`);
      if (/usePhoneLayout/.test(text)) bad.push(`${name}: asks usePhoneLayout`);
    }
    expect(bad).toEqual([]);
  });

  it('the old phone layout only shrinks: phone media queries (699px and 700px together) and usePhoneLayout call sites never go up', () => {
    const css = files.filter((f) => f.endsWith('.css')).reduce((n, f) => n + (readFileSync(f, 'utf8').match(/max-width:\s*(699|700)px/g)?.length ?? 0), 0);
    const hooks = files.filter((f) => /\.tsx?$/.test(f) && !/\.test\.tsx?$/.test(f) && /usePhoneLayout\(/.test(readFileSync(f, 'utf8'))).length;
    // Lower these as each increment deletes what it replaces; they end at 0 and 1.
    expect(css).toBeLessThanOrEqual(CSS_CEILING);
    expect(hooks).toBeLessThanOrEqual(HOOK_CEILING);
  });
});
const CSS_CEILING = 73, HOOK_CEILING = 35;
