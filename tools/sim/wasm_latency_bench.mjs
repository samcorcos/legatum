#!/usr/bin/env node
// Real WASM whole-lobby turn latency benchmark (RFC #3236 Gate G4).
//
// Runs the actual compiled `legatum_wasm` package inside Node.js (V8 WASM) and
// measures wall-clock and process CPU milliseconds per turn across Early (T1-T60),
// Mid (T61-T140), Late (T141-T250), and Overall windows:
//   - Single-seat `plan_ahead` (serial, matching 1 browser Web Worker)
//   - Whole-lobby AI planning (`N-1` AI seats by default, or all `N` with `--all-ai-seats`)
//   - Turn resolution (`end_turn` / `step` including state hash, history, visibility)
//   - Whole-lobby total turn latency (`whole_lobby_plan + step`)
//
// Usage:
//   node tools/sim/wasm_latency_bench.mjs --players 6,8 --seeds 3 --max-turns 250
//   node tools/sim/wasm_latency_bench.mjs --wasm-dir /tmp/legatum-wasm-bench-pkg --json-out /tmp/g4.json

import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, realpathSync, statSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import os from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const SCHEMA_VERSION = 1;
export const DEFAULT_G4_THRESHOLD_MS = 2000;
export const DEFAULT_MAX_TURNS = 250;
export const DEFAULT_SEEDS = 3;
export const DEFAULT_START_SEED = 7000001;
export const DEFAULT_WARMUP_TURNS = 10;
export const DEFAULT_WASM_DIR = '/tmp/legatum-wasm-bench-pkg';

export const FACTIONS = Object.freeze([
  'Switzerland',
  'India',
  'Byzantium',
  'Germany',
  'Celts',
  'Mongols',
  'Sparta',
  'Athens',
  'Aztecs',
  'Egypt',
  'Rome',
  'Russia',
  'Inca',
]);

export const PHASES = Object.freeze([
  Object.freeze({ key: 'early', label: 'Early (T1-T60)', minTurn: 1, maxTurn: 60 }),
  Object.freeze({ key: 'mid', label: 'Mid (T61-T140)', minTurn: 61, maxTurn: 140 }),
  Object.freeze({ key: 'late', label: 'Late (T141-T250)', minTurn: 141, maxTurn: 250 }),
]);

const VALID_DIFFICULTIES = new Set(['Easy', 'Normal', 'Hard']);
const VALID_PROFILES = new Set(['release', 'wasm-release', 'wasm-playtest']);

/**
 * Nearest-rank percentile for an already ascending-sorted array of finite numbers.
 * For length N and percentile p in (0, 100], ordinal rank = ceil((p / 100) * N).
 */
export function nearestRankPercentile(sortedAsc, p) {
  if (!Array.isArray(sortedAsc) || sortedAsc.length === 0) return null;
  if (!(p > 0 && p <= 100)) {
    throw new RangeError(`percentile p must be in (0, 100], got ${p}`);
  }
  const idx = Math.min(sortedAsc.length - 1, Math.max(0, Math.ceil((p / 100) * sortedAsc.length) - 1));
  return sortedAsc[idx];
}

/**
 * Compute count, mean, nearest-rank p50/p95/p99, and max over a list of numeric samples.
 */
export function summarizeSamples(values) {
  if (!Array.isArray(values) || values.length === 0) {
    return { count: 0, mean: null, p50: null, p95: null, p99: null, max: null };
  }
  const sorted = [];
  let sum = 0;
  for (const v of values) {
    if (typeof v !== 'number' || !Number.isFinite(v)) {
      throw new TypeError(`expected finite numeric sample, got ${v}`);
    }
    sorted.push(v);
    sum += v;
  }
  sorted.sort((a, b) => a - b);
  const n = sorted.length;
  return {
    count: n,
    mean: sum / n,
    p50: nearestRankPercentile(sorted, 50),
    p95: nearestRankPercentile(sorted, 95),
    p99: nearestRankPercentile(sorted, 99),
    max: sorted[n - 1],
  };
}

/**
 * Map a 1-indexed game turn to its Gate G4 phase key, or null if outside T1-T250.
 */
export function phaseForTurn(turn) {
  if (!Number.isInteger(turn) || turn < 1) return null;
  for (const phase of PHASES) {
    if (turn >= phase.minTurn && turn <= phase.maxTurn) return phase.key;
  }
  return null;
}

/**
 * Evaluate RFC #3236 Gate G4:
 * - INCOMPLETE if any of early/mid/late has 0 samples (or null p95)
 * - PASS iff all 3 phases have samples AND every phase p95 <= thresholdMs
 * - FAIL otherwise
 */
export function evaluateG4Gate(phaseStats, thresholdMs = DEFAULT_G4_THRESHOLD_MS) {
  const missingPhases = [];
  const failingPhases = [];
  const phaseP95Ms = {};
  let worstP95Ms = null;

  for (const phase of PHASES) {
    const stat = phaseStats?.[phase.key];
    const count = stat?.count ?? 0;
    const p95 = count > 0 && typeof stat?.p95 === 'number' && Number.isFinite(stat.p95) ? stat.p95 : null;
    phaseP95Ms[phase.key] = p95;
    if (p95 === null) {
      missingPhases.push(phase.key);
    } else {
      if (worstP95Ms === null || p95 > worstP95Ms) worstP95Ms = p95;
      if (p95 > thresholdMs) failingPhases.push(phase.key);
    }
  }

  let verdict;
  if (missingPhases.length > 0) {
    verdict = 'INCOMPLETE';
  } else if (failingPhases.length > 0) {
    verdict = 'FAIL';
  } else {
    verdict = 'PASS';
  }

  return {
    verdict,
    thresholdMs,
    missingPhases,
    failingPhases,
    phaseP95Ms,
    worstP95Ms,
  };
}

/**
 * Aggregate per-lobby Gate G4 verdicts across multiple player counts.
 * Any confirmed FAIL fails the overall gate; otherwise any INCOMPLETE yields INCOMPLETE.
 */
export function aggregateG4Verdicts(lobbyVerdicts, thresholdMs = DEFAULT_G4_THRESHOLD_MS) {
  if (!Array.isArray(lobbyVerdicts) || lobbyVerdicts.length === 0) {
    return {
      verdict: 'INCOMPLETE',
      thresholdMs,
      worstP95Ms: null,
      lobbyVerdicts: [],
    };
  }
  let hasFail = false;
  let hasIncomplete = false;
  let worstP95Ms = null;
  for (const item of lobbyVerdicts) {
    if (item.verdict === 'FAIL') hasFail = true;
    else if (item.verdict === 'INCOMPLETE') hasIncomplete = true;
    if (typeof item.worstP95Ms === 'number' && (worstP95Ms === null || item.worstP95Ms > worstP95Ms)) {
      worstP95Ms = item.worstP95Ms;
    }
  }
  const verdict = hasFail ? 'FAIL' : hasIncomplete ? 'INCOMPLETE' : 'PASS';
  return {
    verdict,
    thresholdMs,
    worstP95Ms,
    lobbyVerdicts: lobbyVerdicts.map((v) => ({
      players: v.players,
      verdict: v.verdict,
      worstP95Ms: v.worstP95Ms,
      missingPhases: v.missingPhases,
      failingPhases: v.failingPhases,
    })),
  };
}

function emptyBucket() {
  return {
    turns: 0,
    singleSeatPlanWall: [],
    singleSeatPlanCpu: [],
    wholeLobbyPlanWall: [],
    wholeLobbyPlanCpu: [],
    stepWall: [],
    stepCpu: [],
    wholeLobbyTotalWall: [],
    wholeLobbyTotalCpu: [],
  };
}

function pushRecordToBucket(bucket, record) {
  bucket.turns += 1;
  for (const ms of record.singleSeatPlanWallMs) bucket.singleSeatPlanWall.push(ms);
  for (const ms of record.singleSeatPlanCpuMs) bucket.singleSeatPlanCpu.push(ms);
  bucket.wholeLobbyPlanWall.push(record.wholeLobbyPlanWallMs);
  bucket.wholeLobbyPlanCpu.push(record.wholeLobbyPlanCpuMs);
  bucket.stepWall.push(record.stepWallMs);
  bucket.stepCpu.push(record.stepCpuMs);
  bucket.wholeLobbyTotalWall.push(record.wholeLobbyTotalWallMs);
  bucket.wholeLobbyTotalCpu.push(record.wholeLobbyTotalCpuMs);
}

function summarizeBucket(bucket) {
  return {
    turns: bucket.turns,
    seatPlans: bucket.singleSeatPlanWall.length,
    singleSeatPlan: {
      wall: summarizeSamples(bucket.singleSeatPlanWall),
      cpu: summarizeSamples(bucket.singleSeatPlanCpu),
    },
    wholeLobbyPlan: {
      wall: summarizeSamples(bucket.wholeLobbyPlanWall),
      cpu: summarizeSamples(bucket.wholeLobbyPlanCpu),
    },
    step: {
      wall: summarizeSamples(bucket.stepWall),
      cpu: summarizeSamples(bucket.stepCpu),
    },
    wholeLobbyTotal: {
      wall: summarizeSamples(bucket.wholeLobbyTotalWall),
      cpu: summarizeSamples(bucket.wholeLobbyTotalCpu),
    },
  };
}

/**
 * Bucket per-turn measurement records into Early, Mid, Late, and Overall summaries,
 * and evaluate Gate G4 on whole-lobby total wall-clock p95 across Early/Mid/Late.
 */
export function aggregateTurnRecords(turnRecords, thresholdMs = DEFAULT_G4_THRESHOLD_MS) {
  const buckets = {
    early: emptyBucket(),
    mid: emptyBucket(),
    late: emptyBucket(),
    overall: emptyBucket(),
  };

  for (const record of turnRecords) {
    pushRecordToBucket(buckets.overall, record);
    const phaseKey = phaseForTurn(record.turn);
    if (phaseKey) {
      pushRecordToBucket(buckets[phaseKey], record);
    }
  }

  const phases = {
    early: summarizeBucket(buckets.early),
    mid: summarizeBucket(buckets.mid),
    late: summarizeBucket(buckets.late),
  };
  const overall = summarizeBucket(buckets.overall);
  const gateG4 = evaluateG4Gate(
    {
      early: phases.early.wholeLobbyTotal.wall,
      mid: phases.mid.wholeLobbyTotal.wall,
      late: phases.late.wholeLobbyTotal.wall,
    },
    thresholdMs,
  );

  return { phases, overall, gateG4 };
}

/**
 * Default map dimensions matching the live lobby presets in `app/src/lobby.ts`.
 */
export function defaultMapDimensions(players) {
  if (players <= 4) return { width: 40, height: 26 };
  if (players <= 8) return { width: 48, height: 32 };
  return { width: 60, height: 40 };
}

/**
 * Build a deterministic `GameSetup` JSON payload for `legatum_wasm.Game`.
 * Uses all 13 factions rotated deterministically by seed, deals ON by default,
 * barbarians ON by default, and shipped Hard (`difficulty: "Hard"`, `search: false`).
 */
export function buildGameSetup({
  seed,
  players,
  difficulty = 'Hard',
  allAiSeats = false,
  deals = true,
  barbarians = true,
  width = null,
  height = null,
}) {
  if (!Number.isInteger(players) || players < 2 || players > FACTIONS.length) {
    throw new RangeError(`players must be an integer in [2, ${FACTIONS.length}], got ${players}`);
  }
  if (!VALID_DIFFICULTIES.has(difficulty)) {
    throw new RangeError(`difficulty must be Easy, Normal, or Hard, got ${difficulty}`);
  }
  const dims = defaultMapDimensions(players);
  const mapWidth = width ?? dims.width;
  const mapHeight = height ?? dims.height;
  const seedBig = BigInt(seed);
  const offset = Number(((seedBig % BigInt(FACTIONS.length)) + BigInt(FACTIONS.length)) % BigInt(FACTIONS.length));

  const seats = [];
  for (let i = 0; i < players; i++) {
    const isHuman = !allAiSeats && i === 0;
    seats.push({
      name: isHuman ? 'StandIn 0' : `AI ${i}`,
      faction: FACTIONS[(offset + i) % FACTIONS.length],
      team: i,
      is_human: isHuman,
      difficulty,
    });
  }

  return {
    seed: String(seed),
    width: mapWidth,
    height: mapHeight,
    turn_limit: null,
    barbarians,
    deals,
    players: seats,
  };
}

/**
 * Parse CLI arguments into normalized benchmark options.
 */
export function parseArgs(argv) {
  const opts = {
    wasmDir: DEFAULT_WASM_DIR,
    forceBuild: false,
    allowAutoBuild: true,
    profile: 'release',
    cargoTargetDir: process.env.CARGO_TARGET_DIR || null,
    noOpt: process.env.LEGATUM_WASM_NO_OPT === '1',
    playersList: [6],
    maxTurns: DEFAULT_MAX_TURNS,
    seeds: DEFAULT_SEEDS,
    startSeed: DEFAULT_START_SEED,
    difficulty: 'Hard',
    allAiSeats: false,
    deals: true,
    barbarians: true,
    width: null,
    height: null,
    warmupTurns: DEFAULT_WARMUP_TURNS,
    thresholdMs: DEFAULT_G4_THRESHOLD_MS,
    jsonOut: null,
    quiet: false,
    help: false,
  };

  const nextVal = (args, i, flag) => {
    if (i + 1 >= args.length) throw new Error(`missing value for ${flag}`);
    return args[i + 1];
  };

  const parsePositiveInt = (raw, flag) => {
    const n = Number(raw);
    if (!Number.isInteger(n) || n <= 0) throw new Error(`${flag} must be a positive integer, got ${raw}`);
    return n;
  };

  const parseNonNegativeInt = (raw, flag) => {
    const n = Number(raw);
    if (!Number.isInteger(n) || n < 0) throw new Error(`${flag} must be a non-negative integer, got ${raw}`);
    return n;
  };

  for (let i = 0; i < argv.length; i++) {
    let arg = argv[i];
    let inlineVal = null;
    const eq = arg.indexOf('=');
    if (arg.startsWith('--') && eq !== -1) {
      inlineVal = arg.slice(eq + 1);
      arg = arg.slice(0, eq);
    }
    const readVal = () => (inlineVal !== null ? inlineVal : nextVal(argv, i++, arg));

    switch (arg) {
      case '-h':
      case '--help':
        opts.help = true;
        break;
      case '--wasm-dir':
        opts.wasmDir = readVal();
        break;
      case '--build':
        opts.forceBuild = true;
        break;
      case '--no-build':
        opts.allowAutoBuild = false;
        break;
      case '--profile': {
        const val = readVal();
        if (!VALID_PROFILES.has(val)) {
          throw new Error(`--profile must be one of ${[...VALID_PROFILES].join(', ')}, got ${val}`);
        }
        opts.profile = val;
        break;
      }
      case '--cargo-target-dir':
        opts.cargoTargetDir = readVal();
        break;
      case '--no-opt':
        opts.noOpt = true;
        break;
      case '--players': {
        const raw = readVal();
        const parsed = raw
          .split(',')
          .map((s) => s.trim())
          .filter(Boolean)
          .map((s) => parsePositiveInt(s, '--players'));
        if (parsed.length === 0) throw new Error('--players requires at least one lobby size');
        for (const p of parsed) {
          if (p < 2 || p > FACTIONS.length) {
            throw new Error(`--players values must be in [2, ${FACTIONS.length}], got ${p}`);
          }
        }
        opts.playersList = parsed;
        break;
      }
      case '--max-turns':
        opts.maxTurns = parsePositiveInt(readVal(), '--max-turns');
        break;
      case '--seeds':
        opts.seeds = parsePositiveInt(readVal(), '--seeds');
        break;
      case '--start-seed':
        opts.startSeed = parseNonNegativeInt(readVal(), '--start-seed');
        break;
      case '--difficulty': {
        const val = readVal();
        if (!VALID_DIFFICULTIES.has(val)) {
          throw new Error(`--difficulty must be Easy, Normal, or Hard, got ${val}`);
        }
        opts.difficulty = val;
        break;
      }
      case '--all-ai-seats':
        opts.allAiSeats = true;
        break;
      case '--no-deals':
        opts.deals = false;
        break;
      case '--no-barbarians':
        opts.barbarians = false;
        break;
      case '--width':
        opts.width = parsePositiveInt(readVal(), '--width');
        break;
      case '--height':
        opts.height = parsePositiveInt(readVal(), '--height');
        break;
      case '--warmup-turns':
        opts.warmupTurns = parseNonNegativeInt(readVal(), '--warmup-turns');
        break;
      case '--threshold-ms': {
        const n = Number(readVal());
        if (!Number.isFinite(n) || n <= 0) {
          throw new Error(`--threshold-ms must be a positive number, got ${n}`);
        }
        opts.thresholdMs = n;
        break;
      }
      case '--json-out':
        opts.jsonOut = readVal();
        break;
      case '--quiet':
        opts.quiet = true;
        break;
      default:
        throw new Error(`unknown argument: ${arg}`);
    }
  }

  return opts;
}

export function usageText() {
  return [
    'Usage: node tools/sim/wasm_latency_bench.mjs [options]',
    '',
    'Options:',
    `  --wasm-dir <path>         Path to built nodejs wasm-pack pkg (default: ${DEFAULT_WASM_DIR})`,
    '  --build                   Force wasm-pack rebuild before running',
    '  --no-build                Fail instead of auto-building if --wasm-dir is missing',
    '  --profile <name>          Build profile: release | wasm-release | wasm-playtest (default: release)',
    '  --cargo-target-dir <path> Override CARGO_TARGET_DIR for wasm-pack build',
    '  --no-opt                  Pass --no-opt to wasm-pack build',
    '  --players <csv>           Comma-separated lobby sizes (default: 6; e.g. 6,8)',
    `  --max-turns <n>           Maximum turns per game (default: ${DEFAULT_MAX_TURNS})`,
    `  --seeds <n>               Number of consecutive seeds per lobby size (default: ${DEFAULT_SEEDS})`,
    `  --start-seed <n>          First seed (default: ${DEFAULT_START_SEED})`,
    '  --difficulty <level>      AI difficulty: Easy | Normal | Hard (default: Hard)',
    '  --all-ai-seats            Make all N seats AI (default: N-1 AI seats + 1 active stand-in seat)',
    '  --no-deals                Disable diplomacy deals (default: deals ON)',
    '  --no-barbarians           Disable barbarians (default: barbarians ON)',
    '  --width <n>               Override map width',
    '  --height <n>              Override map height',
    `  --warmup-turns <n>        Untimed V8/WASM warmup turns before measuring (default: ${DEFAULT_WARMUP_TURNS})`,
    `  --threshold-ms <n>        Gate G4 whole-lobby p95 threshold in ms (default: ${DEFAULT_G4_THRESHOLD_MS})`,
    '  --json-out <path>         Write machine-readable JSON report to PATH',
    '  --quiet                   Suppress per-seed progress logs on stderr',
    '  -h, --help                Show this help',
  ].join('\n');
}

function resolveWasmEntry(wasmDir) {
  for (const name of ['legatum_wasm.js', 'legatum.js']) {
    const candidate = join(wasmDir, name);
    if (existsSync(candidate)) return candidate;
  }
  return null;
}

function findWasmBinaryBytes(wasmDir) {
  for (const name of ['legatum_wasm_bg.wasm', 'legatum_bg.wasm']) {
    const candidate = join(wasmDir, name);
    if (existsSync(candidate)) return statSync(candidate).size;
  }
  return null;
}

export function ensureWasmPackage({
  wasmDir,
  forceBuild = false,
  allowAutoBuild = true,
  profile = 'release',
  cargoTargetDir = null,
  noOpt = false,
  repoRoot,
  quiet = false,
}) {
  const absWasmDir = resolve(wasmDir);
  let entry = resolveWasmEntry(absWasmDir);

  if (forceBuild || !entry) {
    if (!forceBuild && !allowAutoBuild) {
      throw new Error(`No nodejs WASM package found in ${absWasmDir} (pass --build or omit --no-build)`);
    }
    const args = ['build', 'crates/wasm', '--target', 'nodejs'];
    if (profile === 'release') {
      args.push('--release');
    } else {
      args.push('--profile', profile);
    }
    if (noOpt) args.push('--no-opt');
    args.push('--out-dir', absWasmDir);

    const env = { ...process.env };
    if (cargoTargetDir) env.CARGO_TARGET_DIR = cargoTargetDir;

    if (!quiet) {
      process.stderr.write(`[wasm-bench] building WASM: wasm-pack ${args.join(' ')}\n`);
    }
    execFileSync('wasm-pack', args, {
      cwd: repoRoot,
      env,
      stdio: quiet ? 'pipe' : 'inherit',
    });
    entry = resolveWasmEntry(absWasmDir);
    if (!entry) {
      throw new Error(`wasm-pack completed but no legatum_wasm.js found in ${absWasmDir}`);
    }
  }

  const require = createRequire(import.meta.url);
  const wasmMod = require(entry);
  if (typeof wasmMod.Game !== 'function') {
    throw new Error(`WASM module at ${entry} does not export Game`);
  }
  return {
    wasmMod,
    entry,
    wasmDir: absWasmDir,
    wasmBytes: findWasmBinaryBytes(absWasmDir),
  };
}

function measureCpuMs(startCpu) {
  const delta = process.cpuUsage(startCpu);
  return (delta.user + delta.system) / 1000;
}

function wasmMemoryMb(wasmMod) {
  const memory = wasmMod?.__wasm?.memory;
  if (!memory || !memory.buffer) return null;
  return memory.buffer.byteLength / (1024 * 1024);
}

/**
 * Play one deterministic game inside the real WASM engine, measuring per-seat
 * `plan_ahead`, whole-lobby AI planning, `end_turn` resolution, and whole-lobby total.
 */
export function runSingleGame(wasmMod, setup, maxTurns, { timed = true } = {}) {
  const allAiSeats = setup.players.every((p) => !p.is_human);
  if (!allAiSeats && typeof wasmMod.advisor_orders !== 'function') {
    throw new Error('WASM module does not export advisor_orders (required for active stand-in seat)');
  }

  const game = new wasmMod.Game(JSON.stringify(setup));
  const turnRecords = [];
  let humanAlive = !allAiSeats;
  let finished = false;
  let winner = null;
  let finalHash = game.hash();
  let turnsPlayed = 0;
  let peakWasmMb = wasmMemoryMb(wasmMod);

  try {
    for (let i = 0; i < maxTurns; i++) {
      const turn = game.turn();

      // Active stand-in seat orders are computed outside timed AI/step windows so the human
      // seat plays like a real empire without polluting AI lobby latency.
      let humanOrdersJson = '{}';
      if (!allAiSeats && humanAlive) {
        const viewJson = game.view(0);
        const view = JSON.parse(viewJson);
        const seat0 = view.players?.find((p) => p.id === 0);
        if (seat0 && seat0.alive) {
          const ordersJson = wasmMod.advisor_orders(viewJson);
          humanOrdersJson = `{"0":${ordersJson}}`;
        } else {
          humanAlive = false;
        }
      }

      const singleSeatPlanWallMs = [];
      const singleSeatPlanCpuMs = [];
      let wholeLobbyPlanWallMs = 0;
      let wholeLobbyPlanCpuMs = 0;

      // Serial single-seat `plan_ahead`, matching one browser Web Worker.
      let remaining = 1;
      while (remaining > 0) {
        const cpu0 = timed ? process.cpuUsage() : null;
        const t0 = timed ? performance.now() : 0;
        remaining = game.plan_ahead();
        if (timed) {
          const wallMs = performance.now() - t0;
          const cpuMs = measureCpuMs(cpu0);
          singleSeatPlanWallMs.push(wallMs);
          singleSeatPlanCpuMs.push(cpuMs);
          wholeLobbyPlanWallMs += wallMs;
          wholeLobbyPlanCpuMs += cpuMs;
        }
      }

      // Turn resolution (`end_turn`: step + state hash + history + visibility).
      const stepCpu0 = timed ? process.cpuUsage() : null;
      const stepT0 = timed ? performance.now() : 0;
      const reportJson = game.end_turn(allAiSeats ? '' : humanOrdersJson);
      const stepWallMs = timed ? performance.now() - stepT0 : 0;
      const stepCpuMs = timed ? measureCpuMs(stepCpu0) : 0;

      const report = JSON.parse(reportJson);
      turnsPlayed += 1;
      finalHash = report.hash ?? game.hash();

      const memMb = wasmMemoryMb(wasmMod);
      if (memMb !== null && (peakWasmMb === null || memMb > peakWasmMb)) {
        peakWasmMb = memMb;
      }

      if (timed) {
        turnRecords.push({
          seed: Number(setup.seed),
          turn,
          aiSeatsPlanned: singleSeatPlanWallMs.length,
          singleSeatPlanWallMs,
          singleSeatPlanCpuMs,
          wholeLobbyPlanWallMs,
          wholeLobbyPlanCpuMs,
          stepWallMs,
          stepCpuMs,
          wholeLobbyTotalWallMs: wholeLobbyPlanWallMs + stepWallMs,
          wholeLobbyTotalCpuMs: wholeLobbyPlanCpuMs + stepCpuMs,
        });
      }

      if (report.finished) {
        finished = true;
        winner = report.winner ?? null;
        break;
      }
    }
  } finally {
    if (typeof game.free === 'function') {
      game.free();
    }
  }

  return {
    seed: Number(setup.seed),
    players: setup.players.length,
    turnsPlayed,
    finished,
    winner,
    finalHash,
    peakWasmMb,
    turnRecords,
  };
}

/**
 * Construct the machine-readable JSON report object.
 */
export function buildJsonReport({ config, environment, lobbies }) {
  const overallGateG4 = aggregateG4Verdicts(
    lobbies.map((l) => ({
      players: l.players,
      ...l.gateG4,
    })),
    config.thresholdMs,
  );
  return {
    schemaVersion: SCHEMA_VERSION,
    generatedAt: new Date().toISOString(),
    config,
    environment,
    gateG4: overallGateG4,
    lobbies,
  };
}

function fmtMs(v) {
  return typeof v === 'number' && Number.isFinite(v) ? v.toFixed(1) : '-';
}

function fmtStatsCell(stat) {
  if (!stat || stat.count === 0) return '- / - / - / - / -';
  return `${fmtMs(stat.mean)} / ${fmtMs(stat.p50)} / ${fmtMs(stat.p95)} / ${fmtMs(stat.p99)} / ${fmtMs(stat.max)}`;
}

/**
 * Render a concise, readable summary table for stdout and PR reports.
 */
export function formatSummaryTable(report) {
  const lines = [];
  const { config, environment, gateG4, lobbies } = report;
  const wasmSizeStr =
    typeof environment.wasmBytes === 'number'
      ? `${(environment.wasmBytes / (1024 * 1024)).toFixed(2)} MiB`
      : 'unknown';

  lines.push('=== Real WASM Whole-Lobby Latency Benchmark (RFC #3236 Gate G4) ===');
  lines.push(
    `Runtime: Node ${environment.nodeVersion} (${environment.platform}/${environment.arch}, ${environment.cpuModel}) | WASM: ${wasmSizeStr}`,
  );
  lines.push(
    `Config: players=${config.playersList.join(',')} | seeds=${config.seeds} (${config.startSeed}..${config.startSeed + config.seeds - 1}) | maxTurns=${config.maxTurns} | difficulty=${config.difficulty} | mode=${config.allAiSeats ? 'all-AI' : 'N-1 AI + active stand-in'} | deals=${config.deals ? 'ON' : 'OFF'} | warmup=${config.warmupTurns}t | G4<= ${config.thresholdMs} ms`,
  );

  for (const lobby of lobbies) {
    lines.push('');
    lines.push(
      `--- ${lobby.players}p Lobby (${lobby.aiSeats} AI seats, ${lobby.seatMode}, ${lobby.mapSize.width}x${lobby.mapSize.height}) ---`,
    );
    for (const s of lobby.seedSummaries) {
      const outcome = s.finished ? `won by team ${s.winner}` : 'turn cap';
      const mem = typeof s.peakWasmMb === 'number' ? `, peakWasm=${s.peakWasmMb.toFixed(1)}MiB` : '';
      lines.push(`  seed ${s.seed}: ${s.turnsPlayed} turns (${outcome}), hash=${s.finalHash}${mem}`);
    }

    const bucketRows = [
      ['Early (T1-T60)', lobby.phases.early],
      ['Mid (T61-T140)', lobby.phases.mid],
      ['Late (T141-T250)', lobby.phases.late],
      ['Overall', lobby.overall],
    ];

    const renderMetricTable = (title, kind) => {
      const headers = ['Single plan_ahead', 'Whole-Lobby Plan', 'Step (end_turn)', 'Whole-Lobby Total'];
      const rows = bucketRows.map(([label, b]) => ({
        label,
        turns: String(b.turns),
        seats: String(b.seatPlans),
        cells: [
          fmtStatsCell(b.singleSeatPlan[kind]),
          fmtStatsCell(b.wholeLobbyPlan[kind]),
          fmtStatsCell(b.step[kind]),
          fmtStatsCell(b.wholeLobbyTotal[kind]),
        ],
      }));
      const widths = headers.map((h, idx) =>
        Math.max(h.length, ...rows.map((r) => r.cells[idx].length)),
      );
      const headerLine =
        `  ${'Phase'.padEnd(17)} ${'Turns'.padStart(5)} ${'Seats'.padStart(6)} | ` +
        headers.map((h, idx) => h.padEnd(widths[idx])).join(' | ');
      lines.push('');
      lines.push(`  ${title}`);
      lines.push(headerLine);
      lines.push(`  ${'-'.repeat(headerLine.length - 2)}`);
      for (const r of rows) {
        lines.push(
          `  ${r.label.padEnd(17)} ${r.turns.padStart(5)} ${r.seats.padStart(6)} | ` +
            r.cells.map((c, idx) => c.padEnd(widths[idx])).join(' | '),
        );
      }
    };

    renderMetricTable('Wall-Clock Latency (ms) — mean / p50 / p95 / p99 / max:', 'wall');
    renderMetricTable('Process CPU Latency (ms) — mean / p50 / p95 / p99 / max:', 'cpu');

    const g4 = lobby.gateG4;
    lines.push('');
    lines.push(
      `  G4 WASM Verdict (${lobby.players}p): ${g4.verdict} (Early p95=${fmtMs(g4.phaseP95Ms.early)} ms, Mid p95=${fmtMs(g4.phaseP95Ms.mid)} ms, Late p95=${fmtMs(g4.phaseP95Ms.late)} ms; threshold <= ${g4.thresholdMs} ms)` +
        (g4.missingPhases.length > 0 ? ` [missing phases: ${g4.missingPhases.join(', ')}]` : '') +
        (g4.failingPhases.length > 0 ? ` [failing phases: ${g4.failingPhases.join(', ')}]` : ''),
    );
  }

  lines.push('');
  lines.push(
    `OVERALL G4 WASM VERDICT: ${gateG4.verdict} (worst phase p95=${fmtMs(gateG4.worstP95Ms)} ms, threshold <= ${gateG4.thresholdMs} ms)`,
  );
  return lines.join('\n');
}

function repoRootFromHere() {
  const here = dirname(fileURLToPath(import.meta.url));
  return resolve(here, '..', '..');
}

export function runBenchmark(opts) {
  const repoRoot = repoRootFromHere();
  const { wasmMod, wasmDir, wasmBytes } = ensureWasmPackage({
    wasmDir: opts.wasmDir,
    forceBuild: opts.forceBuild,
    allowAutoBuild: opts.allowAutoBuild,
    profile: opts.profile,
    cargoTargetDir: opts.cargoTargetDir,
    noOpt: opts.noOpt,
    repoRoot,
    quiet: opts.quiet,
  });

  // Untimed warmup before measurement so V8 JIT compilation and WASM memory allocation
  // are warm before the first measured seed starts.
  if (opts.warmupTurns > 0) {
    const warmupPlayers = opts.playersList[0];
    const warmupSeed = opts.startSeed > 0 ? opts.startSeed - 1 : 999999;
    if (!opts.quiet) {
      process.stderr.write(
        `[wasm-bench] warmup: ${warmupPlayers}p seed ${warmupSeed} for ${opts.warmupTurns} turns (untimed)\n`,
      );
    }
    const warmupSetup = buildGameSetup({
      seed: warmupSeed,
      players: warmupPlayers,
      difficulty: opts.difficulty,
      allAiSeats: opts.allAiSeats,
      deals: opts.deals,
      barbarians: opts.barbarians,
      width: opts.width,
      height: opts.height,
    });
    runSingleGame(wasmMod, warmupSetup, opts.warmupTurns, { timed: false });
  }

  const lobbies = [];
  for (const players of opts.playersList) {
    const allTurnRecords = [];
    const seedSummaries = [];
    const dims = {
      width: opts.width ?? defaultMapDimensions(players).width,
      height: opts.height ?? defaultMapDimensions(players).height,
    };

    for (let sIdx = 0; sIdx < opts.seeds; sIdx++) {
      const seed = opts.startSeed + sIdx;
      const setup = buildGameSetup({
        seed,
        players,
        difficulty: opts.difficulty,
        allAiSeats: opts.allAiSeats,
        deals: opts.deals,
        barbarians: opts.barbarians,
        width: dims.width,
        height: dims.height,
      });

      if (!opts.quiet) {
        process.stderr.write(
          `[wasm-bench] running ${players}p seed ${seed} (${sIdx + 1}/${opts.seeds}, maxTurns=${opts.maxTurns})...\n`,
        );
      }
      const wallStart = performance.now();
      const result = runSingleGame(wasmMod, setup, opts.maxTurns, { timed: true });
      const elapsedS = (performance.now() - wallStart) / 1000;
      if (!opts.quiet) {
        process.stderr.write(
          `[wasm-bench] done ${players}p seed ${seed}: ${result.turnsPlayed} turns in ${elapsedS.toFixed(1)}s` +
            (result.finished ? ` (won by team ${result.winner})` : ' (turn cap)') +
            '\n',
        );
      }

      for (const rec of result.turnRecords) allTurnRecords.push(rec);
      seedSummaries.push({
        seed: result.seed,
        turnsPlayed: result.turnsPlayed,
        finished: result.finished,
        winner: result.winner,
        finalHash: result.finalHash,
        peakWasmMb: result.peakWasmMb,
      });
    }

    const aggregated = aggregateTurnRecords(allTurnRecords, opts.thresholdMs);
    lobbies.push({
      players,
      aiSeats: opts.allAiSeats ? players : players - 1,
      seatMode: opts.allAiSeats ? 'all-ai-seats' : 'active-stand-in',
      mapSize: dims,
      seeds: seedSummaries.map((s) => s.seed),
      seedSummaries,
      phases: aggregated.phases,
      overall: aggregated.overall,
      gateG4: aggregated.gateG4,
    });
  }

  const cpus = os.cpus();
  const report = buildJsonReport({
    config: {
      wasmDir,
      profile: opts.profile,
      playersList: opts.playersList,
      seeds: opts.seeds,
      startSeed: opts.startSeed,
      maxTurns: opts.maxTurns,
      difficulty: opts.difficulty,
      allAiSeats: opts.allAiSeats,
      deals: opts.deals,
      barbarians: opts.barbarians,
      warmupTurns: opts.warmupTurns,
      thresholdMs: opts.thresholdMs,
    },
    environment: {
      nodeVersion: process.version,
      platform: process.platform,
      arch: process.arch,
      cpuModel: cpus?.[0]?.model?.trim() || 'unknown',
      cpuCount: cpus?.length ?? 0,
      wasmBytes,
    },
    lobbies,
  });

  if (opts.jsonOut) {
    const outPath = resolve(opts.jsonOut);
    mkdirSync(dirname(outPath), { recursive: true });
    writeFileSync(outPath, `${JSON.stringify(report, null, 2)}\n`, 'utf8');
  }

  return report;
}

function isMainModule() {
  if (!process.argv[1]) return false;
  try {
    return realpathSync(fileURLToPath(import.meta.url)) === realpathSync(process.argv[1]);
  } catch {
    return false;
  }
}

if (isMainModule()) {
  try {
    const opts = parseArgs(process.argv.slice(2));
    if (opts.help) {
      process.stdout.write(`${usageText()}\n`);
      process.exit(0);
    }
    const report = runBenchmark(opts);
    process.stdout.write(`${formatSummaryTable(report)}\n`);
  } catch (err) {
    process.stderr.write(`Error: ${err instanceof Error ? err.message : String(err)}\n`);
    process.exit(2);
  }
}
