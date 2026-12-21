// How to Play for the native iPhone screens (plans/native-client.md, Phase 2b): the Guide's own chapters
// (GuideContent.tsx, as the phone reads them: `phone`, touch) written out as plain blocks in
// app/public/guide/phone.json, which the web build carries and the app bundles (Capacitor copies app/dist).
// GuideContent.tsx stays the one source: this test fails when the file no longer matches it.
// Refresh it with: GUIDE_WRITE=1 npx vitest run src/ui/guideExport.test.tsx
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { renderToStaticMarkup } from 'react-dom/server';
import { Window } from 'happy-dom';
import { describe, expect, it } from 'vitest';
import { guideBlocks, type GuideBlock } from './guideExport';
import { GUIDE_SECTIONS, GuideContent } from './GuideContent';

const FILE = new URL('../../public/guide/phone.json', import.meta.url);

/** The Guide as a phone reads it: a touch screen (no keys), the phone's own lines. */
function chapters() {
  const before = globalThis.matchMedia;
  globalThis.matchMedia = ((query: string) => ({ matches: query.includes('coarse'), media: query, addEventListener() {}, removeEventListener() {} })) as unknown as typeof matchMedia;
  try {
    const window = new Window();
    return GUIDE_SECTIONS.map((s) => {
      const html = renderToStaticMarkup(<GuideContent section={s.id} phone native />);
      const root = window.document.createElement('div');
      root.innerHTML = html;
      return { id: s.id, label: s.label, blocks: guideBlocks(root as unknown as Element) };
    });
  } finally {
    globalThis.matchMedia = before;
  }
}

describe('the native Guide export', () => {
  const live = { version: 1, source: 'app/src/ui/GuideContent.tsx', chapters: chapters() };
  const text = `${JSON.stringify(live, null, 1)}\n`;

  it('matches GuideContent.tsx (GUIDE_WRITE=1 refreshes it)', () => {
    if (process.env.GUIDE_WRITE) {
      mkdirSync(fileURLToPath(new URL('.', FILE)), { recursive: true });
      writeFileSync(FILE, text);
    }
    expect(readFileSync(FILE, 'utf8'), 'app/public/guide/phone.json is out of date: run GUIDE_WRITE=1 npx vitest run src/ui/guideExport.test.tsx').toBe(text);
  });

  it('keeps every chapter, its headings and touch wording', () => {
    expect(live.chapters.map((c) => c.id)).toEqual(GUIDE_SECTIONS.map((s) => s.id));
    const all = live.chapters.flatMap((c) => c.blocks);
    const kinds = new Set(all.map((b: GuideBlock) => b.k));
    for (const k of ['p', 'h', 'li', 'dt', 'dd']) expect(kinds.has(k as GuideBlock['k'])).toBe(true);
    const turns = live.chapters.find((c) => c.id === 'turns')!.blocks;
    expect(turns.some((b) => b.k === 'h' && b.t === 'Your capital is ready')).toBe(true);
    // A touch screen: no keyboard keys, no right-click.
    const words = all.map((b) => b.t).join('\n');
    expect(words).not.toMatch(/Right-click|Shift\+right-click|press Esc/);
    // No markup or stray code leaks into the text.
    expect(words).not.toMatch(/<\/?[a-z]+|\[object |undefined|NaN/);
  });
});
