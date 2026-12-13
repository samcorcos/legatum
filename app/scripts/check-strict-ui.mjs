import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const defaultAppDir = resolve(dirname(fileURLToPath(import.meta.url)), '..');

export function isScopedStrictUiPath(relPath, includes) {
  const norm = relPath.replace(/\\/g, '/').replace(/^\.\//, '');
  if (/\.test\.tsx?$/.test(norm)) return false;
  return includes.some((inc) => norm === inc || norm.startsWith(`${inc}/`));
}

/**
 * Runs TypeScript (`node_modules/typescript/bin/tsc`) via `process.execPath` (cross-platform on
 * macOS, Linux, and Windows) against `tsconfig.strict-ui.json` (`noUncheckedIndexedAccess: true`).
 *
 * Matches any valid source filename (including parentheses/spaces) using a greedy prefix up to the
 * trailing `(line,col): error TS<code>:` anchor, and fails closed on any unparsed non-empty output
 * when `tsc` exits non-zero.
 */
export function runStrictUiCheck({
  appDir = defaultAppDir,
  configName = 'tsconfig.strict-ui.json',
} = {}) {
  const configPath = resolve(appDir, configName);
  const config = JSON.parse(readFileSync(configPath, 'utf8'));
  const includes = (config.include ?? []).map((p) => String(p).replace(/\\/g, '/').replace(/\/+$/, ''));

  const localTscEntry = resolve(appDir, 'node_modules', 'typescript', 'bin', 'tsc');
  const tscEntry = existsSync(localTscEntry)
    ? localTscEntry
    : resolve(defaultAppDir, 'node_modules', 'typescript', 'bin', 'tsc');
  const result = spawnSync(
    process.execPath,
    [tscEntry, '-p', configName, '--noEmit', '--pretty', 'false'],
    {
      cwd: appDir,
      encoding: 'utf8',
      maxBuffer: 32 * 1024 * 1024,
    },
  );

  if (result.error) {
    return {
      ok: false,
      errorCount: 1,
      codes: [],
      output: `Failed to invoke tsc: ${String(result.error)}`,
    };
  }

  const combined = `${result.stdout ?? ''}${result.stderr ?? ''}`;
  const lines = combined.split(/\r?\n/);

  const scopedLines = [];
  const unparsedLines = [];
  const codes = [];
  let state = 'none'; // 'in-scope' | 'out-of-scope' | 'none'

  for (const line of lines) {
    if (!line.trim()) {
      state = 'none';
      continue;
    }
    // Greedy prefix before `(line,col): error TS<code>:` handles filenames containing `(`, `)`, spaces, or `:`.
    const fileMatch = line.match(/^(.+)\(\d+,\d+\): error TS(\d+):/);
    if (fileMatch) {
      const filePath = fileMatch[1];
      const code = Number(fileMatch[2]);
      if (isScopedStrictUiPath(filePath, includes)) {
        state = 'in-scope';
        codes.push(code);
        scopedLines.push(line);
      } else {
        state = 'out-of-scope';
      }
      continue;
    }
    if (/^\s+/.test(line)) {
      if (state === 'in-scope') scopedLines.push(line);
      else if (state === 'none') unparsedLines.push(line);
      continue;
    }
    // Non-file error (e.g. `error TS5023: ...`) or any unparsed compiler output: fail closed.
    state = 'none';
    const globalMatch = line.match(/^error TS(\d+):/);
    if (globalMatch) codes.push(Number(globalMatch[1]));
    unparsedLines.push(line);
  }

  if (unparsedLines.length > 0) {
    return {
      ok: false,
      errorCount: unparsedLines.length + codes.length,
      codes,
      output: [...unparsedLines, ...scopedLines].join('\n'),
    };
  }

  if (scopedLines.length > 0) {
    return {
      ok: false,
      errorCount: codes.length,
      codes,
      output: scopedLines.join('\n'),
    };
  }

  if (result.status !== 0 && !combined.trim()) {
    return {
      ok: false,
      errorCount: 1,
      codes: [],
      output: `tsc exited with status ${result.status} without diagnostics`,
    };
  }

  return { ok: true, errorCount: 0, codes: [], output: '' };
}

const isEntrypoint = process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isEntrypoint) {
  const result = runStrictUiCheck();
  if (!result.ok) {
    console.error(result.output);
    console.error(`\nstrict-ui check failed with ${result.errorCount} error(s) in scoped files.`);
    process.exit(1);
  }
}
