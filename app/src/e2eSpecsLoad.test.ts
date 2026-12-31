// CI runs only a few of the browser specs on a pull request. The rest import app code in Node, so a module that
// needs Vite as it loads breaks them all without a failure here until the nightly run (#4706).
import { spawnSync } from 'node:child_process';
import { readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { expect, it } from 'vitest';

const app = fileURLToPath(new URL('..', import.meta.url));

it('loads every browser spec in Node', () => {
  const specs = readdirSync(`${app}/e2e`, { recursive: true }).map(String).filter((f) => f.endsWith('.spec.ts'));
  // Not Vitest's own variables, nor a browser choice: listing the tests opens no browser.
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^VITEST|^NODE_ENV$|^LEGATUM_E2E_BROWSER$|^FORCE_COLOR$/.test(k)));
  const listed = spawnSync(process.execPath, ['node_modules/@playwright/test/cli.js', 'test', '--list'], { cwd: app, env: { ...env, NO_COLOR: '1' }, encoding: 'utf8', maxBuffer: 1 << 26, timeout: 90_000 });
  const lines = `${listed.stdout}\n${listed.stderr}`.split('\n');
  // Each error with the app line it came from, once.
  const errors = lines.flatMap((line, i) => /^\w*Error: /.test(line) ? [[line, ...lines.slice(i + 1, i + 3).filter((x) => /^ +at /.test(x))].join('\n')] : []);
  expect([...new Set(errors)], 'load errors').toEqual([]);
  expect(listed.status, `${listed.error ?? ''}\n${lines.slice(-20).join('\n')}`).toBe(0);
  expect(listed.stdout).toContain(`in ${specs.length} files`);
}, 120_000);
