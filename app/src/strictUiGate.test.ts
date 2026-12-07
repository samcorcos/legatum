// @vitest-environment node
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
// @ts-expect-error ESM script without .d.ts
import { isScopedStrictUiPath, runStrictUiCheck } from '../scripts/check-strict-ui.mjs';

function makeTempApp(files: Record<string, string>) {
  const dir = mkdtempSync(join(tmpdir(), 'legatum-strict-ui-'));
  writeFileSync(
    join(dir, 'tsconfig.strict-ui.json'),
    JSON.stringify({
      compilerOptions: {
        target: 'ES2022',
        module: 'ESNext',
        moduleResolution: 'bundler',
        strict: true,
        noUncheckedIndexedAccess: true,
        noEmit: true,
        skipLibCheck: true,
      },
      include: ['src/ui'],
    }),
    'utf8',
  );
  for (const [rel, content] of Object.entries(files)) {
    const abs = join(dir, rel);
    mkdirSync(join(abs, '..'), { recursive: true });
    writeFileSync(abs, content, 'utf8');
  }
  return dir;
}

describe('check-strict-ui gate', () => {
  it('matches scoped paths with parentheses and excludes test files', () => {
    const includes = ['src/ui', 'src/store.ts'];
    expect(isScopedStrictUiPath('src/ui/canary(scope).ts', includes)).toBe(true);
    expect(isScopedStrictUiPath('src/ui/canary(scope).test.ts', includes)).toBe(false);
    expect(isScopedStrictUiPath('src/store.ts', includes)).toBe(true);
    expect(isScopedStrictUiPath('src/map/terrain.ts', includes)).toBe(false);
  });

  it('catches TS2532 in an isolated temp canary filename containing parentheses (canary(scope).ts)', () => {
    const tempDir = makeTempApp({
      'src/ui/canary(scope).ts': 'export function canary(items: string[]): number { return items[0].length; }\n',
    });
    try {
      const result = runStrictUiCheck({ appDir: tempDir });
      expect(result.ok).toBe(false);
      expect(result.codes).toContain(2532);
      expect(result.output).toContain('canary(scope).ts');
    } finally {
      rmSync(tempDir, { recursive: true, force: true });
    }
  });

  it('passes when diagnostics occur only in an imported out-of-scope file', () => {
    const tempDir = makeTempApp({
      'src/map/outOfScope.ts': 'export function readFirst(items: string[]): number { return items[0].length; }\n',
      'src/ui/ok.ts': "import { readFirst } from '../map/outOfScope';\nexport const n = readFirst(['a']);\n",
    });
    try {
      const result = runStrictUiCheck({ appDir: tempDir });
      expect(result.ok).toBe(true);
      expect(result.errorCount).toBe(0);
    } finally {
      rmSync(tempDir, { recursive: true, force: true });
    }
  });
});
