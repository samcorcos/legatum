import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const appDir = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const configPath = resolve(appDir, 'tsconfig.strict-ui.json');
const config = JSON.parse(readFileSync(configPath, 'utf8'));
const includes = (config.include ?? []).map((p) => p.replace(/\\/g, '/').replace(/\/+$/, ''));

const tscBin = resolve(appDir, 'node_modules', '.bin', process.platform === 'win32' ? 'tsc.cmd' : 'tsc');
const result = spawnSync(tscBin, ['-p', 'tsconfig.strict-ui.json', '--noEmit', '--pretty', 'false'], {
  cwd: appDir,
  encoding: 'utf8',
  maxBuffer: 32 * 1024 * 1024,
});

if (result.error) {
  console.error('Failed to invoke tsc:', result.error);
  process.exit(1);
}

const combined = `${result.stdout ?? ''}${result.stderr ?? ''}`;
const lines = combined.split(/\r?\n/);

function isInScope(filePath) {
  const norm = filePath.replace(/\\/g, '/');
  if (/\.test\.tsx?$/.test(norm)) return false;
  return includes.some((inc) => norm === inc || norm.startsWith(`${inc}/`));
}

// TypeScript diagnostics start with `<path>(<line>,<col>): error TS<code>: ...`
// Multi-line continuation lines are indented with spaces.
const scopedErrors = [];
const nonFileErrors = [];
let keepingBlock = false;

for (const line of lines) {
  const match = line.match(/^([^(\s][^:(]*)\(\d+,\d+\): error TS\d+:/);
  if (match) {
    keepingBlock = isInScope(match[1]);
    if (keepingBlock) scopedErrors.push(line);
  } else if (/^error TS\d+:/.test(line)) {
    keepingBlock = false;
    nonFileErrors.push(line);
  } else if (keepingBlock && /^\s+/.test(line)) {
    scopedErrors.push(line);
  } else {
    keepingBlock = false;
  }
}

if (nonFileErrors.length > 0) {
  console.error(nonFileErrors.join('\n'));
  process.exit(1);
}

if (scopedErrors.length > 0) {
  console.error(scopedErrors.join('\n'));
  const errorCount = scopedErrors.filter((l) => /^\S+\(\d+,\d+\): error TS\d+:/.test(l)).length;
  console.error(`\nstrict-ui check failed with ${errorCount} error(s) in scoped files.`);
  process.exit(1);
}

if (result.status !== 0 && !/error TS\d+:/.test(combined)) {
  console.error(combined || `tsc exited with status ${result.status}`);
  process.exit(result.status ?? 1);
}
