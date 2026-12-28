// The phone-native layer must not slide back into adapting desktop panels (docs/design/phone-native/03-plan.md).
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';

const SRC = join(__dirname, '..');
const walk = (dir: string): string[] => readdirSync(dir).flatMap((f) => { const p = join(dir, f); return statSync(p).isDirectory() ? walk(p) : [p]; });
const files = walk(SRC).filter((f) => !f.includes('/wasm-pkg/'));

/** Shared primitives and view-model modules under ui/ that the phone layer may use. Panels are never on this list. */
const SHARED_UI = new Set(['index', 'bits', 'Amounts', 'OrderText', 'forecastWarnings', 'eraResearch', 'productionPurchases', 'SupplyChips', 'techCardUnlocks', 'useCityAlarms', 'useModalDialog', 'unitCardModel', 'glyph', 'TallyMarks', 'goalText', 'productionChoices', 'advisorModel', 'ageCard/payDialog', 'useReducedMotion', 'guideState', 'dealQuotes', 'ScoreParts']);
/** Pure moment models under celebrate/ (no JSX, no stylesheet) that the phone's moment plates read. The takeovers are never on it. */
const SHARED_CELEBRATE = new Set(['moments', 'momentActions', 'momentFilms', 'filmCaption', 'filmManifest', 'filmScope', 'eraArt', 'eraCinematic', 'eraUp', 'scoreCheckCards', 'greetings', 'naming', 'unitIntroModel', 'alarms', 'momentArt', 'raidFilmModel', 'unlockCard', 'vpCards']);

describe('phone-native boundary', () => {
  it('only shared.ts imports the desktop panels\' modules, and no mobile stylesheet uses a width media query', () => {
    const bad: string[] = [];
    for (const f of files.filter((x) => x.includes('/mobile/') && !x.endsWith('.test.ts'))) {
      const text = readFileSync(f, 'utf8'), name = relative(SRC, f);
      if (f.endsWith('.css')) { if (/@media[^{]*(max|min)-width/.test(text)) bad.push(`${name}: width media query`); continue; }
      if (name === 'mobile/shared.ts') continue;
      for (const m of text.matchAll(/from '((?:\.\.\/)+)(ui|screens|celebrate)\/([\w./]+)'/g))
        if (!(m[2] === 'ui' ? SHARED_UI : m[2] === 'celebrate' ? SHARED_CELEBRATE : new Set()).has(m[3]!)) bad.push(`${name}: imports ${m[2]}/${m[3]}`);
      if (/usePhoneLayout/.test(text)) bad.push(`${name}: asks usePhoneLayout`);
    }
    expect(bad).toEqual([]);
  });

  it('the old phone layout is gone: no phone media query (699px or 700px) anywhere, and only App.tsx asks usePhoneLayout', () => {
    const css = files.filter((f) => f.endsWith('.css')).reduce((n, f) => n + (readFileSync(f, 'utf8').match(/max-width:\s*(699|700)px/g)?.length ?? 0), 0);
    const hooks = files.filter((f) => /\.tsx?$/.test(f) && !/\.test\.tsx?$/.test(f) && /usePhoneLayout\(/.test(readFileSync(f, 'utf8'))).map((f) => relative(SRC, f));
    // Every phone gets the shell (docs/design/decisions/2026-12/17-every-phone-gets-the-shell.md): App.tsx decides and
    // passes `phone` down; a shared part that draws differently in the shell takes a prop from its host.
    expect(css).toBe(0);
    expect(hooks).toEqual(['App.tsx']);
  });
});
