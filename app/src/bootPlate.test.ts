import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';

// The boot plate (index.html) inlines the wordmark so it shows before any script runs. It is a copy, so a change to
// the logo file must reach it too, or the first second of every launch shows a stale logo.
it('the boot plate carries the same wordmark as the logo file', () => {
  const html = readFileSync(new URL('../index.html', import.meta.url), 'utf8');
  const logo = readFileSync(new URL('./assets/icons/logo-legatum.svg', import.meta.url), 'utf8');
  const paths = [...logo.matchAll(/<path[^>]*>/g)].map((m) => m[0]);
  expect(paths.length).toBeGreaterThan(0);
  for (const path of paths) expect(html).toContain(path);
});
