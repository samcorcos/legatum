// CI runs only a few of the browser specs on a pull request. The rest import app code in Node, so a module that
// needs Vite as it loads breaks them all without a failure here until the nightly run (#4706).
import { execFile } from 'node:child_process';
import { readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { expect, it } from 'vitest';

const app = fileURLToPath(new URL('..', import.meta.url));

it('loads every browser spec in Node', async () => {
  const specs = readdirSync(`${app}/e2e`, { recursive: true }).map(String).filter((f) => f.endsWith('.spec.ts'));
  // Vitest's own variables would tell Playwright's workers they are in a unit test.
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !k.startsWith('VITEST') && k !== 'NODE_ENV'));
  const run = promisify(execFile)(process.execPath, ['node_modules/@playwright/test/cli.js', 'test', '--list'], { cwd: app, env, maxBuffer: 1 << 26 });
  const said = await run.catch((e: { stdout: string; stderr: string }) => e);
  const lines = `${said.stdout}\n${said.stderr}`.split('\n');
  // Each error with the app line it came from, once.
  const errors = lines.flatMap((line, i) => /^\w*Error: /.test(line) ? [[line, ...lines.slice(i + 1, i + 3).filter((x) => /^ +at /.test(x))].join('\n')] : []);
  expect([...new Set(errors)], 'load errors').toEqual([]);
  expect(said.stdout).toContain(`in ${specs.length} files`);
}, 120_000);
