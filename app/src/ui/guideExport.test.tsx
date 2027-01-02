// The Guide for the Ask Claude worker (infra/ask/src/guide.ts): the Guide's own chapters (GuideContent.tsx, as a
// computer shows them, without the history articles) written out as plain blocks in app/public/guide/phone.json, which
// the web build carries. The file keeps its old name because the deployed worker fetches it from the live site by that path.
// GuideContent.tsx stays the one source: this test fails when the file no longer matches it.
// Refresh it with: GUIDE_WRITE=1 npx vitest run src/ui/guideExport.test.tsx
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { renderToStaticMarkup } from 'react-dom/server';
import { Window } from 'happy-dom';
import { describe, expect, it } from 'vitest';
import { guideBlocks, type GuideBlock } from './guideExport';
import { WORLD_WONDER_HISTORY } from '../wonderHistory';
import { GUIDE_SECTIONS, GuideContent } from './GuideContent';

const FILE = new URL('../../public/guide/phone.json', import.meta.url);

/** The history articles: the worker answers questions about the rules, every question carries the whole file, and the
 * worker caps it (infra/ask/test/ask.test.ts). An article's "In the game" line is a rule, so it stays. */
const HISTORY_ONLY = '[data-history-extra], .wonder-history-place, .wonder-history-place + p, [data-wonder-history]';

/** The Guide as a computer shows it: mouse and keyboard wording. */
function chapters() {
  const window = new Window();
  return GUIDE_SECTIONS.map((s) => {
    const root = window.document.createElement('div');
    root.innerHTML = renderToStaticMarkup(<GuideContent section={s.id} />);
    for (const el of root.querySelectorAll(`.touch-only, ${HISTORY_ONLY}`)) el.remove();
    return { id: s.id, label: s.id === 'history' ? 'History' : s.label, blocks: guideBlocks(root as unknown as Element) };
  });
}

describe('the Guide export', () => {
  const live = { version: 1, source: 'app/src/ui/GuideContent.tsx', chapters: chapters() };
  const text = `${JSON.stringify(live, null, 1)}\n`;

  it('matches GuideContent.tsx (GUIDE_WRITE=1 refreshes it)', () => {
    if (process.env.GUIDE_WRITE) {
      mkdirSync(fileURLToPath(new URL('.', FILE)), { recursive: true });
      writeFileSync(FILE, text);
    }
    expect(readFileSync(FILE, 'utf8'), 'app/public/guide/phone.json is out of date: run GUIDE_WRITE=1 npx vitest run src/ui/guideExport.test.tsx').toBe(text);
  });

  it('keeps every chapter, its headings and mouse and keyboard wording', () => {
    expect(live.chapters.map((c) => c.id)).toEqual(GUIDE_SECTIONS.map((s) => s.id));
    const all = live.chapters.flatMap((c) => c.blocks);
    const kinds = new Set(all.map((b: GuideBlock) => b.k));
    for (const k of ['p', 'h', 'li', 'dt', 'dd']) expect(kinds.has(k as GuideBlock['k'])).toBe(true);
    const turns = live.chapters.find((c) => c.id === 'turns')!.blocks;
    expect(turns.some((b) => b.k === 'h' && b.t === 'Your capital is ready')).toBe(true);
    const words = all.map((b) => b.t).join('\n');
    expect(words).toContain('right-click a destination');
    expect(words).toContain('open Research (T)');
    // No markup or stray code leaks into the text.
    expect(words).not.toMatch(/<\/?[a-z]+|\[object |undefined|NaN/);
    // A table keeps its header as a bold row.
    const rows = live.chapters.flatMap((c) => c.blocks).filter((b) => b.k === 'row').map((b) => b.t);
    expect(rows[0]).toMatch(/^\*\*Era\*\* · \*\*Resource\*\*/);
  });

  it('keeps what each history article does in the game, without its prose and sources', () => {
    expect(text).not.toContain('Historical sources');
    const [intro, ...articles] = live.chapters.find((c) => c.id === 'history')!.blocks;
    expect(intro.k).toBe('p');
    expect(articles.length).toBeGreaterThan(0);
    articles.forEach((b, i) => {
      expect(b.k).toBe(i % 2 ? 'p' : 'h');
      if (i % 2) expect(b.t).toMatch(/^\*\*In the game\.\*\* ./);
      else if (!b.t.startsWith('History of ')) expect(Object.values(WORLD_WONDER_HISTORY).map(w => w.title)).toContain(b.t);
    });
  });

  // Plain text has no links: Credits print each licence and source address (CC BY and BY-SA attribution).
  it('prints the addresses of links', () => {
    const lines = live.chapters.flatMap((c) => c.blocks.map((b) => b.t));
    expect(lines.filter((t) => /\bSource\.?$/.test(t))).toEqual([]);
    expect(lines.some((t) => /CC BY \S+ \(https:\/\/creativecommons\.org\//.test(t))).toBe(true);
  });

  it('keeps inline data-guide-link buttons as plain text without splitting blocks, while skipping ordinary buttons', () => {
    const window = new Window();
    const root = window.document.createElement('div');
    root.innerHTML = '<p>A <b><button type="button" data-guide-link="">Forge</button></b> makes <button type="button" data-guide-link="">Steel</button>.<button type="button">Ignore me</button></p>';
    expect(guideBlocks(root as unknown as Element)).toEqual([
      { k: 'p', t: 'A **Forge** makes Steel.' },
    ]);
  });
});
