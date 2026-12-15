import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { expect, it } from 'vitest';

// React hooks must run on every render. A hook placed after `&&`, `||` or `?` is skipped when the
// condition flips (a layout flag crossing 700 px crashed the game with error #300, #1926).
const CONDITIONAL_HOOK = /(&&|\|\||\?)\s*use[A-Z]\w*\(/;

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === 'wasm-pkg' || name === 'test' ? [] : sources(path);
    return /\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name) ? [path] : [];
  });
}

it('never calls a React hook behind a condition', () => {
  const root = join(__dirname);
  const hits = sources(root).flatMap((file) => readFileSync(file, 'utf8').split('\n')
    .map((line, i) => ({ line: line.trim(), at: `${file.slice(root.length + 1)}:${i + 1}` }))
    .filter(({ line }) => !line.startsWith('//') && !line.startsWith('*') && CONDITIONAL_HOOK.test(line))
    .map(({ at, line }) => `${at}: ${line}`));
  expect(hits).toEqual([]);
});
