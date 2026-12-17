// "Tap" is a touch word: an advisor instruction that starts with it must be gated on a touch screen (or a phone-only
// surface such as the shell's forecast strip); with a mouse the same step says "Click" (plain-language review of PR 2149).
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const FILES = ['advisorAim.ts', 'advisorTips.ts', 'advisorDiscovery.ts', 'advisorModel.ts'];
/** What counts as a touch gate on the instruction's line or the four before it (the ternary's condition, or a
 * shell-only argument). A verb picker (`click(touch)`, `touch ? 'Tap' : 'Click'`) is no gate for a literal "Tap". */
const GATE = /touch|phone|shell|stripAim|stripOrder/; // the forecast strip is shell-only
const PICKER = /click\(touch\)|(?:ctx\.)?touch \? 'Tap' : 'Click'/g;

describe('advisor instructions', () => {
  it('every instruction that starts with "Tap " sits behind a touch gate', () => {
    const bad: string[] = [];
    for (const file of FILES) {
      const lines = readFileSync(fileURLToPath(new URL(`./${file}`, import.meta.url)), 'utf8').split('\n');
      lines.forEach((line, i) => {
        const tap = /instruction:\s*[^,]*?['`"]Tap /.test(line) || (/\?\s*['`"]Tap /.test(line) && /instruction/.test(lines.slice(Math.max(0, i - 3), i + 1).join(' ')));
        if (tap && !GATE.test(lines.slice(Math.max(0, i - 4), i + 1).join(' ').replace(PICKER, ''))) bad.push(`${file}:${i + 1}: ${line.trim().slice(0, 120)}`);
      });
    }
    expect(bad).toEqual([]);
  });
});
