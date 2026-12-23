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
    // A table keeps its header as a bold row, and an empty cell stays blank.
    const rows = live.chapters.flatMap((c) => c.blocks).filter((b) => b.k === 'row').map((b) => b.t);
    expect(rows[0]).toMatch(/^\*\*Era\*\* · \*\*Resource\*\*/);
    expect(rows.join('\n')).not.toContain('—');
  });

  // The native screens have only some of the web's controls (plans/native-client.md, Phase 2b). Each lane that lands
  // one on native (unit orders, online, the economy) writes its native Guide lines in
  // GuideContent.tsx (the `native` flag) and takes its words off this list.
  it('names only controls the native screens have', () => {
    // Controls by their exact label (case matters: "Confirm" is a web button, "confirm" a plain verb).
    const absent = /Confirm|Hold a tile|Double-tap|ⓘ|Full screen|Install Legatum|This Turn|Skip this turn|Ping|Quick deals|Relations tab|Load Game|Auto-explore|Ranged attack\b(?!s)|Launch campaign|Air wing|\(([A-Z])\)|tap Buy|choose Buy|after Ready|press Ready|Declare War now|tap Recon|Research button/;
    // What the screens draw, in any case: marks, tags, cards and strips native does not draw.
    const undrawn = /\bpanel\b|lens bar|the strip|\bchip\b|tooltip|Hangar line|unit rotation|side card|Losses card|watch its fight|own forecast line|forecast lists it|risk word|outclasses|tile card|numbered cards|grey target|unit card|record marks|standing or fallen|crossed out|appears on its card|card line|Gold breakdown|cost breakdown|which city owns|research cell|gets a card|build card|Revenue Office card|turned down|gets an alarm|One more turn|Next tile|blocks rivals|what that unlocks|Now producing|Striped own tiles|population unlocks|claims or gives back|Blue stripes|line patterns|dashed outline|Red border|siege gear|gilt-ringed seal|dashed seal|map marks the cities|emphasis and the reason|Advanced settings|Unlimited or a time limit|told why|Heal keeps it resting|told who paid|sees the work|Torches represent|next era that turn, and every empire|with a notice|the city picks the tile|turn Raze on|Turning Raze off|Retire this veteran|\bRebase\b|\brebase another|Fighter met a strike|zero and the turn report|names the winner|starts, pauses and finishes|small marks in the empty|manual queue|queue several|queued item|choose, queue|on one line under|lists each one|card in the production list/i;
    // A sentence that sends the player to Classic screens may name what is there.
    const sentences = live.chapters.flatMap((c) => c.blocks.flatMap((b) => b.t.split(/(?<=[.:!?])\s+/).map((t) => `${c.id}: ${t}`)));
    const hits = sentences.filter((t) => !t.includes('Classic screens') && (absent.test(t) || undrawn.test(t)));
    expect(hits).toEqual([]);
    // Only research has + Queue on native; production picks one build.
    const queues = live.chapters.flatMap((c) => c.blocks).filter((b) => b.t.includes('+ Queue') && !/technology/.test(b.t));
    expect(queues).toEqual([]);
  });

  // The app shows no links: Credits print each licence and source address (CC BY and BY-SA attribution).
  it('prints the addresses of links', () => {
    const lines = live.chapters.flatMap((c) => c.blocks.map((b) => b.t));
    expect(lines.filter((t) => /\bSource\.?$/.test(t))).toEqual([]);
    expect(lines.some((t) => /CC BY \S+ \(https:\/\/creativecommons\.org\//.test(t))).toBe(true);
  });
});
