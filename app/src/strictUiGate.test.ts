// @vitest-environment node
import { rmSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
// @ts-expect-error ESM script without .d.ts
import { isScopedStrictUiPath, runStrictUiCheck } from '../scripts/check-strict-ui.mjs';

const appDir = resolve(process.cwd());

describe('check-strict-ui gate', () => {
  it('matches scoped paths with parentheses and excludes test files', () => {
    const includes = ['src/ui', 'src/store.ts'];
    expect(isScopedStrictUiPath('src/ui/canary(scope).ts', includes)).toBe(true);
    expect(isScopedStrictUiPath('src/ui/canary(scope).test.ts', includes)).toBe(false);
    expect(isScopedStrictUiPath('src/store.ts', includes)).toBe(true);
    expect(isScopedStrictUiPath('src/map/terrain.ts', includes)).toBe(false);
  });

  it('catches TS2532 in a valid scoped filename containing parentheses (canary(scope).ts)', () => {
    const canaryAbs = resolve(appDir, 'src/ui/__canary(scope)__.ts');
    writeFileSync(
      canaryAbs,
      'export function canary(items: string[]): number { return items[0].length; }\n',
      'utf8',
    );
    try {
      const result = runStrictUiCheck({ appDir });
      expect(result.ok).toBe(false);
      expect(result.codes).toContain(2532);
      expect(result.output).toContain('__canary(scope)__.ts');
    } finally {
      rmSync(canaryAbs, { force: true });
    }
  });
});
