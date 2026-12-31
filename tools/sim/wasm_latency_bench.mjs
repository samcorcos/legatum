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
//   node tools/sim/wasm_latency_bench.mjs --strict --players 6,8 --json-out /tmp/g4.json

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { createRequire } from 'node:module';
import os from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const SCHEMA_VERSION = 1;
export const DEFAULT_G4_THRESHOLD_MS = 2000;
export const DEFAULT_MIN_LATE_TURNS = 20;
export const DEFAULT_MAX_TURNS = 250;
export const DEFAULT_SEEDS = 3;
export const DEFAULT_START_SEED = 7000001;
export const DEFAULT_WARMUP_TURNS = 10;
export const DEFAULT_PROFILE = 'wasm-release';
export const MAX_PLAYERS = 8;
export const BUILD_STAMP_FILENAME = '.build-stamp.json';
const MAX_SAFE_BIGINT = BigInt(Number.MAX_SAFE_INTEGER);

function repoRootFromHere() {
  const here = dirname(fileURLToPath(import.meta.url));
  return resolve(here, '..', '..');
}

/**
 * Create a fresh private temporary directory (`0o700`) for an ephemeral WASM build.
 * Default benchmark runs build here and remove the directory on exit so runs never
 * share a predictable `/tmp` cache or load untrusted JS/WASM artifacts.
 */
export function createPrivateWasmDir() {
  const dir = mkdtempSync(join(os.tmpdir(), 'legatum-wasm-bench-'));
  try {
    chmodSync(dir, 0o700);
  } catch {
    // Best-effort on platforms where POSIX permission bits do not apply.
  }
  return dir;
}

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
 * Compute min / avg / max distribution over a list of numeric counts (e.g. alive AI seats per turn).
 */
export function summarizeDistribution(values) {
  if (!Array.isArray(values) || values.length === 0) {
    return { count: 0, min: null, avg: null, max: null };
  }
  let min = Number.POSITIVE_INFINITY;
  let max = Number.NEGATIVE_INFINITY;
  let sum = 0;
  for (const v of values) {
    if (typeof v !== 'number' || !Number.isFinite(v)) {
      throw new TypeError(`expected finite numeric value, got ${v}`);
    }
    if (v < min) min = v;
    if (v > max) max = v;
    sum += v;
  }
  return {
    count: values.length,
    min,
    avg: sum / values.length,
    max,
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

/** Setups, `--difficulty` and saves use the stored level names; the reports print the names on screen. */
const LEVEL_NAMES = { Easy: 'Very Easy', Normal: 'Easy', Hard: 'Normal' };

/**
 * Honest baseline & challenger labeling.
 * - Default Normal (no `--search-spec`) runs the WASM bundle's default Normal (`SearchConfig::live_normal()`
 *   on verified builds from this commit).
 * - Explicit `--search-spec live` runs the same Live Normal baseline without mislabeling it as a
 *   challenger; any other `--search-spec <spec>` (e.g. `fast`, `k=0,jt,jtd=3,jta,vf,wp`) applies a
 *   live `SearchConfig` override via `Game.set_hard_search_spec(spec)` before Turn 1.
 */
export function profileMetadataForDifficulty(difficulty, searchSpec = null) {
  if (difficulty === 'Hard') {
    if (typeof searchSpec === 'string' && searchSpec.trim().length > 0) {
      const spec = searchSpec.trim();
      if (spec.toLowerCase() === 'live') {
        return {
          profileKind: 'live_hard_baseline_explicit',
          profileLabel: `Live Normal baseline (${spec})`,
        };
      }
      return {
        profileKind: 'live_search_challenger',
        profileLabel: `Normal search challenger (${spec})`,
      };
    }
    return {
      profileKind: 'shipped_hard_baseline',
      profileLabel: 'Shipped Normal baseline',
    };
  }
  return {
    profileKind: `shipped_${String(difficulty).toLowerCase()}`,
    profileLabel: `Shipped ${LEVEL_NAMES[difficulty] ?? difficulty} (non-gating)`,
  };
}

/**
 * Determine whether a loaded WASM package is eligible to certify RFC #3236 Gate G4 PASS.
 * Eligibility requires a fresh, non-stale, stamped, optimized `wasm-release` build from a
 * clean git tree matching current `HEAD` with verified `.wasm` and JS entry SHA-256 digests.
 */
export function evaluateBuildEligibility({
  stamp = null,
  stale = false,
  staleReasons = [],
  profile = 'unknown',
  noOpt = null,
  wasmSha256 = null,
  entrySha256 = null,
  gitCommit = null,
  gitDirty = null,
} = {}) {
  const reasons = [];
  const addReason = (reason) => {
    if (reason && !reasons.includes(reason)) reasons.push(reason);
  };

  if (stale) {
    const detail = Array.isArray(staleReasons) && staleReasons.length > 0 ? `: ${staleReasons.join('; ')}` : '';
    addReason(`stale WASM build${detail}`);
  }
  if (!stamp || typeof stamp !== 'object' || Array.isArray(stamp)) {
    addReason(`build is unstamped (missing ${BUILD_STAMP_FILENAME}; profile=${profile})`);
  }
  if (profile !== DEFAULT_PROFILE) {
    addReason(`build profile is ${profile} (G4 requires ${DEFAULT_PROFILE})`);
  }
  if (noOpt === true) {
    addReason('build used --no-opt (G4 requires wasm-opt enabled)');
  } else if (noOpt !== false) {
    addReason('wasm-opt status is unknown (G4 requires optimized wasm-release)');
  }
  if (typeof gitCommit !== 'string' || gitCommit.length === 0) {
    addReason('current git HEAD commit is unknown');
  }
  if (gitDirty === true) {
    addReason('working tree is dirty (G4 requires a clean git tree)');
  } else if (gitDirty !== false) {
    addReason('working tree cleanliness is unknown (G4 requires a clean git tree)');
  }

  if (stamp && typeof stamp === 'object' && !Array.isArray(stamp)) {
    if (stamp.gitDirty === true) {
      addReason('WASM package was built from a dirty working tree (G4 requires a clean git tree)');
    } else if (stamp.gitDirty !== false) {
      addReason('WASM package build-tree cleanliness is unknown');
    }
    if (typeof gitCommit === 'string' && gitCommit.length > 0 && stamp.gitCommit !== gitCommit) {
      addReason(`WASM build commit ${stamp.gitCommit ?? 'unknown'} does not match HEAD ${gitCommit}`);
    }
    if (typeof wasmSha256 === 'string' && stamp.wasmSha256 !== wasmSha256) {
      addReason('WASM binary SHA-256 does not match build stamp');
    }
    if (typeof entrySha256 === 'string' && stamp.entrySha256 !== entrySha256) {
      addReason('WASM JS entry SHA-256 does not match build stamp');
    }
  }

  return {
    buildVerified: reasons.length === 0,
    buildNonGatingReasons: reasons,
  };
}

/**
 * Evaluate RFC #3236 Gate G4:
 * - Gating spec requires: deals === true && difficulty === "Hard" && players >= 6 &&
 *   thresholdMs === 2000 && late.turns >= minLateTurns (default 20) && buildVerified === true
 *   (a clean-tree, stamped, non-stale, optimized `wasm-release` build matching current HEAD).
 * - FAIL beats INCOMPLETE and NON_GATING: if ANY populated phase already exceeds thresholdMs,
 *   report FAIL even if another phase has 0 samples or the build/config is non-gating.
 * - Off-spec or unverified-build runs (deals/difficulty/players/thresholdMs, unverified/stale/
 *   unstamped/dirty/non-wasm-release/--no-opt build, or late.turns < minLateTurns) report
 *   NON_GATING with explicit `nonGatingReasons` instead of printing G4 PASS (never PASS / exit 0).
 * - On-spec, verified-build runs with 0 samples in any phase (and no populated phase failing)
 *   report INCOMPLETE.
 * - PASS iff on-spec, buildVerified === true, all 3 phases have samples, late.turns >= minLateTurns,
 *   and every phase p95 <= thresholdMs.
 */
export function evaluateG4Gate(phaseStats, thresholdMs = DEFAULT_G4_THRESHOLD_MS, spec = {}) {
  const deals = spec.deals ?? true;
  const difficulty = spec.difficulty ?? 'Hard';
  const players = spec.players ?? 6;
  const minLateTurns = spec.minLateTurns ?? DEFAULT_MIN_LATE_TURNS;

  const buildNonGatingReasons = [];
  if (Array.isArray(spec.buildNonGatingReasons)) {
    for (const r of spec.buildNonGatingReasons) {
      if (typeof r === 'string' && r.length > 0 && !buildNonGatingReasons.includes(r)) {
        buildNonGatingReasons.push(r);
      }
    }
  }
  const buildVerified = (spec.buildVerified ?? true) && buildNonGatingReasons.length === 0;
  if (!buildVerified && buildNonGatingReasons.length === 0) {
    buildNonGatingReasons.push(
      'WASM build is unverified (G4 requires a clean, stamped, optimized wasm-release build matching HEAD)',
    );
  }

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

  const configOffSpecReasons = [];
  if (deals !== true) {
    configOffSpecReasons.push('deals is OFF (G4 requires deals=true)');
  }
  if (difficulty !== 'Hard') {
    configOffSpecReasons.push(`difficulty is ${difficulty} (G4 requires Hard, the stored name of Normal)`);
  }
  if (!(typeof players === 'number' && players >= 6)) {
    configOffSpecReasons.push(`players is ${players} (G4 requires >= 6)`);
  }
  if (thresholdMs !== DEFAULT_G4_THRESHOLD_MS) {
    configOffSpecReasons.push(`thresholdMs is ${thresholdMs} (G4 requires ${DEFAULT_G4_THRESHOLD_MS})`);
  }

  const lateTurns = phaseStats?.late?.count ?? 0;
  const lateTurnsReasons = [];
  if (lateTurns < minLateTurns) {
    lateTurnsReasons.push(`late phase has ${lateTurns} turns (G4 requires >= ${minLateTurns})`);
  }

  const nonGatingReasons = [...configOffSpecReasons, ...buildNonGatingReasons, ...lateTurnsReasons];
  const gating = nonGatingReasons.length === 0;

  let verdict;
  if (failingPhases.length > 0) {
    verdict = 'FAIL';
  } else if (configOffSpecReasons.length > 0 || !buildVerified) {
    verdict = 'NON_GATING';
  } else if (missingPhases.length > 0) {
    verdict = 'INCOMPLETE';
  } else if (lateTurnsReasons.length > 0) {
    verdict = 'NON_GATING';
  } else {
    verdict = 'PASS';
  }

  return {
    verdict,
    gating,
    buildVerified,
    buildNonGatingReasons,
    thresholdMs,
    minLateTurns,
    missingPhases,
    failingPhases,
    nonGatingReasons,
    phaseP95Ms,
    worstP95Ms,
  };
}

/**
 * Aggregate per-lobby Gate G4 verdicts across multiple player counts.
 * Priority: FAIL > INCOMPLETE > NON_GATING > PASS.
 */
export function aggregateG4Verdicts(lobbyVerdicts, thresholdMs = DEFAULT_G4_THRESHOLD_MS) {
  if (!Array.isArray(lobbyVerdicts) || lobbyVerdicts.length === 0) {
    return {
      verdict: 'INCOMPLETE',
      gating: false,
      buildVerified: false,
      thresholdMs,
      worstP95Ms: null,
      nonGatingReasons: [],
      lobbyVerdicts: [],
    };
  }
  let hasFail = false;
  let hasIncomplete = false;
  let hasNonGating = false;
  let allBuildsVerified = true;
  let worstP95Ms = null;
  const nonGatingReasons = [];

  for (const item of lobbyVerdicts) {
    if (item.verdict === 'FAIL') hasFail = true;
    else if (item.verdict === 'INCOMPLETE') hasIncomplete = true;
    else if (item.verdict === 'NON_GATING') hasNonGating = true;
    if (item.buildVerified === false) allBuildsVerified = false;

    if (typeof item.worstP95Ms === 'number' && (worstP95Ms === null || item.worstP95Ms > worstP95Ms)) {
      worstP95Ms = item.worstP95Ms;
    }
    if (Array.isArray(item.nonGatingReasons)) {
      for (const reason of item.nonGatingReasons) {
        nonGatingReasons.push(`${item.players}p: ${reason}`);
      }
    }
  }

  const verdict = hasFail
    ? 'FAIL'
    : hasIncomplete
      ? 'INCOMPLETE'
      : hasNonGating || !allBuildsVerified
        ? 'NON_GATING'
        : 'PASS';

  return {
    verdict,
    gating: nonGatingReasons.length === 0 && allBuildsVerified,
    buildVerified: allBuildsVerified,
    thresholdMs,
    worstP95Ms,
    nonGatingReasons,
    lobbyVerdicts: lobbyVerdicts.map((v) => ({
      players: v.players,
      verdict: v.verdict,
      gating: v.gating ?? (Array.isArray(v.nonGatingReasons) ? v.nonGatingReasons.length === 0 : true),
      buildVerified: v.buildVerified ?? true,
      buildNonGatingReasons: v.buildNonGatingReasons ?? [],
      worstP95Ms: v.worstP95Ms,
      missingPhases: v.missingPhases ?? [],
      failingPhases: v.failingPhases ?? [],
      nonGatingReasons: v.nonGatingReasons ?? [],
    })),
  };
}

/**
 * Compute process exit code for a Gate G4 verdict.
 * When `strict` is false, exits 0; when `strict` is true:
 *   PASS -> 0, FAIL -> 1, INCOMPLETE -> 2, NON_GATING -> 3.
 */
export function exitCodeForVerdict(verdict, strict = false) {
  if (!strict) return 0;
  switch (verdict) {
    case 'PASS':
      return 0;
    case 'FAIL':
      return 1;
    case 'INCOMPLETE':
      return 2;
    case 'NON_GATING':
      return 3;
    default:
      return 2;
  }
}

function emptyBucket() {
  return {
    turns: 0,
    aliveAiSeats: [],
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
  bucket.aliveAiSeats.push(record.aiSeatsPlanned);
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
    aliveAiSeats: summarizeDistribution(bucket.aliveAiSeats),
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
export function aggregateTurnRecords(turnRecords, thresholdMs = DEFAULT_G4_THRESHOLD_MS, spec = {}) {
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
    spec,
  );

  return { phases, overall, gateG4 };
}

/**
 * Default map dimensions matching the live lobby presets in `app/src/lobby.ts`.
 */
export function defaultMapDimensions(players) {
  if (players <= 4) return { width: 40, height: 26 };
  return { width: 48, height: 32 };
}

/**
 * Validate that `startSeed`, `seeds`, and the final seed `startSeed + seeds - 1`
 * are all exact safe integers (<= Number.MAX_SAFE_INTEGER) so consecutive seeds
 * can never round or silently duplicate games.
 */
export function assertSafeSeedRange(startSeed, seeds) {
  if (!Number.isSafeInteger(startSeed) || startSeed < 0) {
    throw new RangeError(
      `--start-seed must be a non-negative safe integer <= ${Number.MAX_SAFE_INTEGER}, got ${startSeed}`,
    );
  }
  if (!Number.isSafeInteger(seeds) || seeds <= 0) {
    throw new RangeError(
      `--seeds must be a positive safe integer <= ${Number.MAX_SAFE_INTEGER}, got ${seeds}`,
    );
  }
  const finalSeed = BigInt(startSeed) + BigInt(seeds) - 1n;
  if (finalSeed > MAX_SAFE_BIGINT) {
    throw new RangeError(
      `seed range ${startSeed}..${finalSeed} exceeds Number.MAX_SAFE_INTEGER (${Number.MAX_SAFE_INTEGER})`,
    );
  }
}

/**
 * Build a deterministic `GameSetup` JSON payload for `legatum_wasm.Game`.
 * Uses all 13 factions rotated deterministically by seed (up to MAX_PLAYERS=8 per
 * `crates/core/src/validation.rs`), deals ON by default, barbarians ON by default,
 * and Normal (`difficulty: "Hard"`, `search: false`; shipped Normal by default, or an
 * opt-in challenger via `Game.set_hard_search_spec(...)` when `--search-spec` is set).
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
  if (!Number.isInteger(players) || players < 2 || players > MAX_PLAYERS) {
    throw new RangeError(`players must be an integer in [2, ${MAX_PLAYERS}], got ${players}`);
  }
  if (!VALID_DIFFICULTIES.has(difficulty)) {
    throw new RangeError(`difficulty must be Easy, Normal, or Hard (the stored names), got ${difficulty}`);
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
    wasmDir: null,
    explicitWasmDir: false,
    forceBuild: false,
    allowAutoBuild: true,
    allowStale: false,
    profile: DEFAULT_PROFILE,
    cargoTargetDir: process.env.CARGO_TARGET_DIR || null,
    noOpt: process.env.LEGATUM_WASM_NO_OPT === '1',
    playersList: [6],
    maxTurns: DEFAULT_MAX_TURNS,
    seeds: DEFAULT_SEEDS,
    startSeed: DEFAULT_START_SEED,
    difficulty: 'Hard',
    searchSpec: null,
    allAiSeats: false,
    deals: true,
    barbarians: true,
    width: null,
    height: null,
    warmupTurns: DEFAULT_WARMUP_TURNS,
    thresholdMs: DEFAULT_G4_THRESHOLD_MS,
    minLateTurns: DEFAULT_MIN_LATE_TURNS,
    strict: false,
    jsonOut: null,
    quiet: false,
    help: false,
  };

  const nextVal = (args, i, flag) => {
    if (i + 1 >= args.length) throw new Error(`missing value for ${flag}`);
    return args[i + 1];
  };

  const parsePositiveInt = (raw, flag) => {
    if (typeof raw !== 'string' || !/^\d+$/.test(raw)) {
      throw new Error(`${flag} must be a positive integer, got ${raw}`);
    }
    const big = BigInt(raw);
    if (big <= 0n || big > MAX_SAFE_BIGINT) {
      throw new Error(`${flag} must be a positive safe integer <= ${Number.MAX_SAFE_INTEGER}, got ${raw}`);
    }
    return Number(big);
  };

  const parseNonNegativeInt = (raw, flag) => {
    if (typeof raw !== 'string' || !/^\d+$/.test(raw)) {
      throw new Error(`${flag} must be a non-negative integer, got ${raw}`);
    }
    const big = BigInt(raw);
    if (big > MAX_SAFE_BIGINT) {
      throw new Error(`${flag} must be a non-negative safe integer <= ${Number.MAX_SAFE_INTEGER}, got ${raw}`);
    }
    return Number(big);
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
      case '--wasm-dir': {
        const val = readVal();
        if (!val) throw new Error('--wasm-dir must be a non-empty path');
        opts.wasmDir = val;
        opts.explicitWasmDir = true;
        break;
      }
      case '--build':
        opts.forceBuild = true;
        break;
      case '--no-build':
        opts.allowAutoBuild = false;
        break;
      case '--allow-stale':
        opts.allowStale = true;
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
          if (p < 2 || p > MAX_PLAYERS) {
            throw new Error(`--players values must be in [2, ${MAX_PLAYERS}], got ${p}`);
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
          throw new Error(`--difficulty must be Easy, Normal, or Hard (the stored names), got ${val}`);
        }
        opts.difficulty = val;
        break;
      }
      case '--search-spec': {
        const val = readVal().trim();
        if (!val || !val.split(',').some((p) => p.trim().length > 0)) {
          throw new Error('--search-spec must be a non-empty search spec string');
        }
        opts.searchSpec = val;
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
      case '--min-late-turns':
        opts.minLateTurns = parsePositiveInt(readVal(), '--min-late-turns');
        break;
      case '--strict':
        opts.strict = true;
        break;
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

  if (opts.searchSpec !== null && opts.difficulty !== 'Hard') {
    throw new Error(`--search-spec requires --difficulty Hard, got --difficulty ${opts.difficulty}`);
  }

  assertSafeSeedRange(opts.startSeed, opts.seeds);

  return opts;
}

export function usageText() {
  return [
    'Usage: node tools/sim/wasm_latency_bench.mjs [options]',
    '',
    'Options:',
    '  --wasm-dir <path>         Explicit path for building/reusing a nodejs wasm-pack pkg',
    '                            (default: fresh private temp dir, mode 0700, removed on exit)',
    '  --build                   Force wasm-pack rebuild before running',
    '  --no-build                Refuse to auto-build (requires --wasm-dir; refuses stale/dirty',
    '                            stamped packages unless --allow-stale is also set)',
    '  --allow-stale             Allow diagnostic reuse of a stale/dirty stamped pkg with --no-build',
    '                            (marks the run NON_GATING; ineligible for Gate G4 PASS)',
    `  --profile <name>          Build profile: wasm-release | release | wasm-playtest (default: ${DEFAULT_PROFILE};`,
    '                            non-wasm-release profiles report NON_GATING)',
    '  --cargo-target-dir <path> Override CARGO_TARGET_DIR for wasm-pack build',
    '  --no-opt                  Pass --no-opt to wasm-pack build (diagnostic only -> NON_GATING)',
    `  --players <csv>           Comma-separated lobby sizes in [2, ${MAX_PLAYERS}] (default: 6; e.g. 6,8; <6 -> NON_GATING)`,
    `  --max-turns <n>           Maximum turns per game (default: ${DEFAULT_MAX_TURNS})`,
    `  --seeds <n>               Number of consecutive seeds per lobby size (default: ${DEFAULT_SEEDS})`,
    `  --start-seed <n>          First seed (default: ${DEFAULT_START_SEED})`,
    '  --difficulty <level>      Stored AI level: Easy | Normal | Hard (default: Hard, Normal on screen; !=Hard -> NON_GATING)',
    '  --search-spec <spec>      Optional SearchConfig spec override for Normal AI seats (e.g.',
    '                            "k=0,jt,jtd=2,vf,wp"; omit = shipped Normal baseline)',
    '  --all-ai-seats            Make all N seats AI (default: N-1 AI seats + 1 active stand-in seat)',
    '  --no-deals                Disable diplomacy deals (default: deals ON; off-spec -> NON_GATING)',
    '  --no-barbarians           Disable barbarians (default: barbarians ON)',
    '  --width <n>               Override map width',
    '  --height <n>              Override map height',
    `  --warmup-turns <n>        Untimed V8/WASM warmup turns before measuring (default: ${DEFAULT_WARMUP_TURNS})`,
    `  --threshold-ms <n>        Gate G4 whole-lobby p95 threshold in ms (default: ${DEFAULT_G4_THRESHOLD_MS})`,
    `  --min-late-turns <n>      Minimum Late (T141-T250) turns for G4-gating PASS (default: ${DEFAULT_MIN_LATE_TURNS})`,
    '  --strict                  Exit non-zero unless Gate G4 is PASS (1=FAIL, 2=INCOMPLETE, 3=NON_GATING)',
    '  --json-out <path>         Write machine-readable JSON report to PATH',
    '  --quiet                   Suppress per-seed progress logs on stderr',
    '  -h, --help                Show this help',
    '',
    'Gate G4 Eligibility:',
    '  PASS (exit 0 under --strict) requires BOTH on-spec settings (deals=true, difficulty=Hard,',
    `  players>=6, thresholdMs=${DEFAULT_G4_THRESHOLD_MS}, late.turns>=minLateTurns) AND a verified build (clean git`,
    '  tree, matching HEAD commit, .build-stamp.json matching both .wasm and JS entry SHA-256,',
    `  profile=${DEFAULT_PROFILE}, wasm-opt enabled, not stale). Stale, unstamped (profile=unknown),`,
    '  dirty-tree, --no-opt, or non-wasm-release builds stay runnable for diagnostics but report',
    '  NON_GATING (exit 3 under --strict; FAIL exit 1 still wins if a populated phase breaches thresholdMs).',
    '  When --wasm-dir is provided on a dirty git tree, cached builds are never treated as fresh',
    '  (rebuilt automatically, or refused under --no-build unless --allow-stale is passed).',
  ].join('\n');
}

function resolveWasmEntry(wasmDir) {
  for (const name of ['legatum_wasm.js', 'legatum.js']) {
    const candidate = join(wasmDir, name);
    if (existsSync(candidate)) return candidate;
  }
  return null;
}

function resolveWasmBinary(wasmDir) {
  for (const name of ['legatum_wasm_bg.wasm', 'legatum_bg.wasm']) {
    const candidate = join(wasmDir, name);
    if (existsSync(candidate)) return candidate;
  }
  return null;
}

/**
 * Compute exact SHA-256 hex digest of a file on disk.
 */
export function computeFileSha256(filePath) {
  const bytes = readFileSync(filePath);
  return createHash('sha256').update(bytes).digest('hex');
}

/**
 * Inspect git HEAD and working-tree cleanliness for binary build provenance.
 */
export function getGitProvenance(repoRoot) {
  try {
    const gitCommit = execFileSync('git', ['rev-parse', 'HEAD'], {
      cwd: repoRoot,
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'ignore'],
    }).trim();
    const porcelain = execFileSync('git', ['status', '--porcelain', '--untracked-files=normal'], {
      cwd: repoRoot,
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'ignore'],
    });
    const gitDirty = porcelain.trim().length > 0;
    return { gitCommit, gitDirty };
  } catch {
    return { gitCommit: null, gitDirty: null };
  }
}

/**
 * Verify a `.build-stamp.json` object against expected `{ gitCommit, gitDirty, profile, noOpt, wasmSha256, entrySha256 }`.
 * Dirty working trees (and dirty/unknown stamps) are NEVER treated as fresh for reuse.
 */
export function validateBuildStamp(stamp, expected) {
  const mismatches = [];
  if (!stamp || typeof stamp !== 'object' || Array.isArray(stamp)) {
    return { ok: false, mismatches: ['invalid .build-stamp.json'] };
  }
  if (typeof expected.gitCommit !== 'string' || expected.gitCommit.length === 0) {
    mismatches.push('current gitCommit is unknown');
  }
  if (expected.gitDirty === true) {
    mismatches.push('working tree is dirty (dirty trees are never reused as fresh)');
  } else if (expected.gitDirty !== false) {
    mismatches.push('working tree cleanliness (gitDirty) is unknown');
  }
  if (stamp.gitDirty !== false) {
    mismatches.push(`built from dirty/unknown tree (gitDirty=${stamp.gitDirty})`);
  }
  if (stamp.gitCommit !== expected.gitCommit) {
    mismatches.push(`gitCommit mismatch (built=${stamp.gitCommit}, current=${expected.gitCommit})`);
  }
  if (stamp.profile !== expected.profile) {
    mismatches.push(`profile mismatch (built=${stamp.profile}, requested=${expected.profile})`);
  }
  if (stamp.noOpt !== expected.noOpt) {
    mismatches.push(`noOpt mismatch (built=${stamp.noOpt}, requested=${expected.noOpt})`);
  }
  if (stamp.wasmSha256 !== expected.wasmSha256) {
    mismatches.push(`wasmSha256 mismatch (stamp=${stamp.wasmSha256}, actual=${expected.wasmSha256})`);
  }
  if (expected.entrySha256 !== undefined && stamp.entrySha256 !== expected.entrySha256) {
    mismatches.push(`entrySha256 mismatch (stamp=${stamp.entrySha256}, actual=${expected.entrySha256})`);
  }
  return { ok: mismatches.length === 0, mismatches };
}

function readBuildStamp(absWasmDir) {
  const stampPath = join(absWasmDir, BUILD_STAMP_FILENAME);
  if (!existsSync(stampPath)) {
    return { exists: false, stamp: null, parseError: null };
  }
  try {
    const parsed = JSON.parse(readFileSync(stampPath, 'utf8'));
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
      return { exists: true, stamp: null, parseError: 'corrupt .build-stamp.json (not an object)' };
    }
    return { exists: true, stamp: parsed, parseError: null };
  } catch (err) {
    return {
      exists: true,
      stamp: null,
      parseError: `corrupt .build-stamp.json (${err instanceof Error ? err.message : String(err)})`,
    };
  }
}

function defaultRunWasmPack({ args, repoRoot, cargoTargetDir, quiet }) {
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
}

export function ensureWasmPackage({
  wasmDir = null,
  explicitWasmDir = wasmDir !== null && wasmDir !== undefined,
  forceBuild = false,
  allowAutoBuild = true,
  allowStale = false,
  profile = DEFAULT_PROFILE,
  cargoTargetDir = null,
  noOpt = false,
  repoRoot,
  quiet = false,
  _getGitProvenance = getGitProvenance,
  _runWasmPack = defaultRunWasmPack,
}) {
  let git = _getGitProvenance(repoRoot);
  const useEphemeralDir = !explicitWasmDir || !wasmDir;
  if (useEphemeralDir && !allowAutoBuild) {
    throw new Error(
      'Cannot use --no-build without --wasm-dir (default mode builds a fresh package in a private temporary directory)',
    );
  }

  const ephemeralDir = useEphemeralDir ? createPrivateWasmDir() : null;
  const absWasmDir = ephemeralDir ?? resolve(wasmDir);

  const performBuild = () => {
    const gitBeforeBuild = git;
    const args = ['build', 'crates/wasm', '--target', 'nodejs'];
    if (profile === 'release') {
      args.push('--release');
    } else {
      args.push('--profile', profile);
    }
    if (noOpt) args.push('--no-opt');
    args.push('--out-dir', absWasmDir);

    _runWasmPack({ args, repoRoot, cargoTargetDir, quiet });

    // Recheck git HEAD and working-tree cleanliness after wasm-pack finishes so files
    // created/modified or commits switched during the build cannot be stamped clean.
    const gitAfterBuild = _getGitProvenance(repoRoot);
    git = gitAfterBuild;
    const headChangedDuringBuild = gitBeforeBuild.gitCommit !== gitAfterBuild.gitCommit;
    const stampGitDirty =
      gitBeforeBuild.gitDirty === true || gitAfterBuild.gitDirty === true || headChangedDuringBuild
        ? true
        : gitBeforeBuild.gitDirty === false && gitAfterBuild.gitDirty === false
          ? false
          : null;
    const stampGitCommit = headChangedDuringBuild ? gitBeforeBuild.gitCommit : gitAfterBuild.gitCommit;

    const builtEntry = resolveWasmEntry(absWasmDir);
    if (!builtEntry) {
      throw new Error(`wasm-pack completed but no legatum_wasm.js found in ${absWasmDir}`);
    }
    const builtWasmBin = resolveWasmBinary(absWasmDir);
    if (!builtWasmBin) {
      throw new Error(`wasm-pack completed but no .wasm binary found in ${absWasmDir}`);
    }
    const builtWasmSha256 = computeFileSha256(builtWasmBin);
    const builtEntrySha256 = computeFileSha256(builtEntry);
    const stamp = {
      gitCommit: stampGitCommit,
      gitDirty: stampGitDirty,
      profile,
      noOpt,
      wasmSha256: builtWasmSha256,
      entrySha256: builtEntrySha256,
      builtAt: new Date().toISOString(),
    };
    writeFileSync(join(absWasmDir, BUILD_STAMP_FILENAME), `${JSON.stringify(stamp, null, 2)}\n`, 'utf8');
    return {
      entry: builtEntry,
      wasmBin: builtWasmBin,
      wasmSha256: builtWasmSha256,
      entrySha256: builtEntrySha256,
      wasmBytes: statSync(builtWasmBin).size,
      profile: stamp.profile,
      noOpt: stamp.noOpt,
      stamp,
      stale: false,
      staleReasons: [],
      rebuilt: true,
    };
  };

  try {
    let pkg;
    if (useEphemeralDir || forceBuild) {
      pkg = performBuild();
    } else {
      const entry = resolveWasmEntry(absWasmDir);
      const wasmBin = resolveWasmBinary(absWasmDir);

      if (!entry || !wasmBin) {
        if (!allowAutoBuild) {
          throw new Error(`No nodejs WASM package found in ${absWasmDir} (pass --build or omit --no-build)`);
        }
        pkg = performBuild();
      } else {
        const actualWasmSha256 = computeFileSha256(wasmBin);
        const actualEntrySha256 = computeFileSha256(entry);
        const actualBytes = statSync(wasmBin).size;
        const stampRead = readBuildStamp(absWasmDir);

        if (!stampRead.exists) {
          // Explicit --wasm-dir without a build stamp: keep diagnostic runs available without
          // clobbering, never misreport the CLI --profile flag, and mark NON_GATING via eligibility.
          if (!quiet) {
            process.stderr.write(
              `[wasm-bench] external --wasm-dir ${absWasmDir} has no ${BUILD_STAMP_FILENAME}; reporting profile="unknown", stamp=null (NON_GATING)\n`,
            );
          }
          pkg = {
            entry,
            wasmBin,
            wasmSha256: actualWasmSha256,
            entrySha256: actualEntrySha256,
            wasmBytes: actualBytes,
            profile: 'unknown',
            noOpt: null,
            stamp: null,
            stale: false,
            staleReasons: [],
            rebuilt: false,
          };
        } else {
          const check = stampRead.parseError
            ? { ok: false, mismatches: [stampRead.parseError] }
            : validateBuildStamp(stampRead.stamp, {
                gitCommit: git.gitCommit,
                gitDirty: git.gitDirty,
                profile,
                noOpt,
                wasmSha256: actualWasmSha256,
                entrySha256: actualEntrySha256,
              });

          if (check.ok) {
            pkg = {
              entry,
              wasmBin,
              wasmSha256: actualWasmSha256,
              entrySha256: actualEntrySha256,
              wasmBytes: actualBytes,
              profile: stampRead.stamp.profile,
              noOpt: stampRead.stamp.noOpt,
              stamp: stampRead.stamp,
              stale: false,
              staleReasons: [],
              rebuilt: false,
            };
          } else if (allowAutoBuild) {
            if (!quiet) {
              process.stderr.write(
                `[wasm-bench] stale/dirty WASM build in ${absWasmDir} (${check.mismatches.join('; ')}); rebuilding...\n`,
              );
            }
            pkg = performBuild();
          } else if (allowStale) {
            if (!quiet) {
              process.stderr.write(
                `[wasm-bench] WARNING: reusing stale WASM build in ${absWasmDir} (--allow-stale, NON_GATING): ${check.mismatches.join('; ')}\n`,
              );
            }
            pkg = {
              entry,
              wasmBin,
              wasmSha256: actualWasmSha256,
              entrySha256: actualEntrySha256,
              wasmBytes: actualBytes,
              profile: typeof stampRead.stamp?.profile === 'string' ? stampRead.stamp.profile : 'unknown',
              noOpt: typeof stampRead.stamp?.noOpt === 'boolean' ? stampRead.stamp.noOpt : null,
              stamp: stampRead.stamp,
              stale: true,
              staleReasons: check.mismatches,
              rebuilt: false,
            };
          } else {
            throw new Error(
              `Refusing to reuse stale WASM package at ${absWasmDir} with --no-build: ${check.mismatches.join('; ')} ` +
                '(omit --no-build to auto-rebuild, or pass --allow-stale for a NON_GATING diagnostic run)',
            );
          }
        }
      }
    }

    const require = createRequire(import.meta.url);
    try {
      const resolvedEntry = require.resolve(pkg.entry);
      delete require.cache[resolvedEntry];
    } catch {
      // Best-effort cache clear for rebuilt modules.
    }
    const wasmMod = require(pkg.entry);
    if (typeof wasmMod.Game !== 'function') {
      throw new Error(`WASM module at ${pkg.entry} does not export Game`);
    }

    const eligibility = evaluateBuildEligibility({
      stamp: pkg.stamp,
      stale: pkg.stale,
      staleReasons: pkg.staleReasons,
      profile: pkg.profile,
      noOpt: pkg.noOpt,
      wasmSha256: pkg.wasmSha256,
      entrySha256: pkg.entrySha256,
      gitCommit: git.gitCommit,
      gitDirty: git.gitDirty,
    });

    return {
      wasmMod,
      entry: pkg.entry,
      wasmDir: absWasmDir,
      ephemeralDir,
      wasmBinaryPath: pkg.wasmBin,
      wasmBytes: pkg.wasmBytes,
      wasmSha256: pkg.wasmSha256,
      entrySha256: pkg.entrySha256,
      profile: pkg.profile,
      noOpt: pkg.noOpt,
      stamp: pkg.stamp,
      stale: pkg.stale,
      staleReasons: pkg.staleReasons,
      rebuilt: pkg.rebuilt,
      gitCommit: git.gitCommit,
      gitDirty: git.gitDirty,
      buildVerified: eligibility.buildVerified,
      buildNonGatingReasons: eligibility.buildNonGatingReasons,
    };
  } catch (err) {
    if (ephemeralDir) {
      rmSync(ephemeralDir, { recursive: true, force: true });
    }
    throw err;
  }
}

function measureCpuMs(startCpu) {
  const delta = process.cpuUsage(startCpu);
  return (delta.user + delta.system) / 1000;
}

function processRssMb() {
  return process.memoryUsage().rss / (1024 * 1024);
}

/**
 * Play one deterministic game inside the real WASM engine, measuring per-seat
 * `plan_ahead`, whole-lobby AI planning, `end_turn` resolution, and whole-lobby total.
 */
export function runSingleGame(wasmMod, setup, maxTurns, { timed = true, searchSpec = null } = {}) {
  const allAiSeats = setup.players.every((p) => !p.is_human);
  if (!allAiSeats && typeof wasmMod.advisor_orders !== 'function') {
    throw new Error('WASM module does not export advisor_orders (required for active stand-in seat)');
  }

  const game = new wasmMod.Game(JSON.stringify(setup));
  const turnRecords = [];
  let humanAlive = !allAiSeats;
  let finished = false;
  let winner = null;
  let finalHash = null;
  let turnsPlayed = 0;
  let peakRssMb = processRssMb();
  let searchSpecLabel = null;

  try {
    if (searchSpec !== null && searchSpec !== undefined) {
      if (typeof game.set_hard_search_spec !== 'function') {
        throw new Error(
          'WASM module Game instance does not export set_hard_search_spec (required for --search-spec)',
        );
      }
      try {
        const returnedLabel = game.set_hard_search_spec(searchSpec);
        if (typeof returnedLabel === 'string' && returnedLabel.length > 0) {
          searchSpecLabel = returnedLabel;
        }
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        throw new Error(`invalid --search-spec "${searchSpec}": ${msg}`);
      }
    }
    finalHash = game.hash();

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
      // Note: `Game.save()` serialization is outside the Gate G4 planning+resolution window.
      const stepCpu0 = timed ? process.cpuUsage() : null;
      const stepT0 = timed ? performance.now() : 0;
      const reportJson = game.end_turn(allAiSeats ? '' : humanOrdersJson);
      const stepWallMs = timed ? performance.now() - stepT0 : 0;
      const stepCpuMs = timed ? measureCpuMs(stepCpu0) : 0;

      const report = JSON.parse(reportJson);
      turnsPlayed += 1;
      finalHash = report.hash ?? game.hash();

      const rssMb = processRssMb();
      if (rssMb > peakRssMb) {
        peakRssMb = rssMb;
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
    peakRssMb,
    searchSpec: searchSpec ?? null,
    searchSpecLabel,
    turnRecords,
  };
}

export const BENCHMARK_NOTES = Object.freeze([
  'process.cpuUsage() covers the whole Node.js process (including V8 background/GC/JIT threads), so CPU ms can exceed wall-clock ms.',
  'Game.save() serialization is outside the Gate G4 planning (plan_ahead) + resolution (end_turn) window.',
  'peakRssMb reports Node.js process RSS (process.memoryUsage().rss), not isolated WASM linear memory.',
]);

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
  const searchSpec =
    typeof config.searchSpec === 'string' && config.searchSpec.trim().length > 0
      ? config.searchSpec.trim()
      : null;
  const searchSpecLabel =
    typeof config.searchSpecLabel === 'string' && config.searchSpecLabel.trim().length > 0
      ? config.searchSpecLabel.trim()
      : null;
  const meta = profileMetadataForDifficulty(config.difficulty, searchSpec);
  return {
    schemaVersion: SCHEMA_VERSION,
    generatedAt: new Date().toISOString(),
    profileKind: config.profileKind ?? meta.profileKind,
    profileLabel: config.profileLabel ?? meta.profileLabel,
    searchSpec,
    ...(searchSpecLabel ? { searchSpecLabel } : {}),
    config: {
      ...config,
      searchSpec,
      ...(searchSpecLabel ? { searchSpecLabel } : {}),
      profileKind: config.profileKind ?? meta.profileKind,
      profileLabel: config.profileLabel ?? meta.profileLabel,
    },
    environment,
    gateG4: overallGateG4,
    lobbies,
    notes: [...BENCHMARK_NOTES],
  };
}

function fmtMs(v) {
  return typeof v === 'number' && Number.isFinite(v) ? v.toFixed(1) : '-';
}

function fmtStatsCell(stat) {
  if (!stat || stat.count === 0) return '- / - / - / - / -';
  return `${fmtMs(stat.mean)} / ${fmtMs(stat.p50)} / ${fmtMs(stat.p95)} / ${fmtMs(stat.p99)} / ${fmtMs(stat.max)}`;
}

function fmtAliveAiCell(dist) {
  if (!dist || dist.count === 0) return '-';
  return `${dist.min}/${dist.avg.toFixed(1)}/${dist.max}`;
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
  const wasmShaStr = environment.wasmSha256 || 'unknown';
  const buildProfileStr = environment.wasmProfile ?? config.profile ?? 'unknown';
  const stamp = environment.buildStamp ?? null;
  const stampSummary = stamp
    ? `commit=${stamp.gitCommit ? stamp.gitCommit.slice(0, 10) : 'unknown'}${stamp.gitDirty ? '-dirty' : ''} | noOpt=${Boolean(stamp.noOpt)}`
    : 'stamp=none (unstamped)';
  const staleSuffix = environment.wasmStale
    ? ` | STALE (${(environment.wasmStaleReasons ?? []).join('; ')})`
    : '';
  const verifiedSuffix =
    environment.buildVerified === true
      ? ' | verified=YES'
      : environment.buildVerified === false
        ? ' | verified=NO (NON_GATING)'
        : '';
  const searchSpec = report.searchSpec ?? config.searchSpec ?? null;
  const searchSpecLabel = report.searchSpecLabel ?? config.searchSpecLabel ?? null;
  const fallbackMeta = profileMetadataForDifficulty(config.difficulty, searchSpec);
  const profileLabel = report.profileLabel ?? config.profileLabel ?? fallbackMeta.profileLabel;
  const profileKind = report.profileKind ?? config.profileKind ?? fallbackMeta.profileKind;

  lines.push(`=== Real WASM Whole-Lobby Latency Benchmark — ${profileLabel} (RFC #3236 Gate G4) ===`);
  lines.push(
    `Runtime: Node ${environment.nodeVersion} (${environment.platform}/${environment.arch}, ${environment.cpuModel})`,
  );
  lines.push(
    `WASM: ${wasmSizeStr} | profile=${buildProfileStr} | ${stampSummary}${verifiedSuffix}${staleSuffix}`,
  );
  lines.push(`WASM SHA-256: ${wasmShaStr}`);
  if (searchSpec) {
    const canonicalSuffix = searchSpecLabel ? ` | canonical=${searchSpecLabel}` : '';
    lines.push(
      `Profile: ${profileLabel} (profileKind=${profileKind}; searchSpec=${searchSpec}${canonicalSuffix})`,
    );
  } else if (config.difficulty === 'Hard') {
    const hardDetail = environment.buildVerified
      ? 'default WASM Normal SearchConfig::live_normal()'
      : 'default WASM Normal [unverified build]';
    lines.push(`Baseline: ${profileLabel} (profileKind=${profileKind}; ${hardDetail})`);
  } else {
    lines.push(
      `Baseline: ${profileLabel} (profileKind=${profileKind}; scripted ${LEVEL_NAMES[config.difficulty] ?? config.difficulty} AI)`,
    );
  }
  const searchSpecConfigSuffix = searchSpec ? ` | searchSpec=${searchSpec}` : '';
  lines.push(
    `Config: players=${config.playersList.join(',')} | seeds=${config.seeds} (${config.startSeed}..${config.startSeed + config.seeds - 1}) | maxTurns=${config.maxTurns} | difficulty=${config.difficulty}${searchSpecConfigSuffix} | mode=${config.allAiSeats ? 'all-AI' : 'N-1 AI + active stand-in'} | deals=${config.deals ? 'ON' : 'OFF'} | warmup=${config.warmupTurns}t | minLateTurns=${config.minLateTurns ?? DEFAULT_MIN_LATE_TURNS} | G4<= ${config.thresholdMs} ms`,
  );

  for (const lobby of lobbies) {
    lines.push('');
    lines.push(
      `--- ${lobby.players}p Lobby (${lobby.aiSeats} AI seats, ${lobby.seatMode}, ${lobby.mapSize.width}x${lobby.mapSize.height}) ---`,
    );
    for (const s of lobby.seedSummaries) {
      const outcome = s.finished ? `won by team ${s.winner}` : 'turn cap';
      const mem = typeof s.peakRssMb === 'number' ? `, peakRss=${s.peakRssMb.toFixed(1)}MiB` : '';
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
        aliveAi: fmtAliveAiCell(b.aliveAiSeats),
        cells: [
          fmtStatsCell(b.singleSeatPlan[kind]),
          fmtStatsCell(b.wholeLobbyPlan[kind]),
          fmtStatsCell(b.step[kind]),
          fmtStatsCell(b.wholeLobbyTotal[kind]),
        ],
      }));
      const aliveColWidth = Math.max('AliveAI'.length, ...rows.map((r) => r.aliveAi.length));
      const widths = headers.map((h, idx) =>
        Math.max(h.length, ...rows.map((r) => r.cells[idx].length)),
      );
      const headerLine =
        `  ${'Phase'.padEnd(17)} ${'Turns'.padStart(5)} ${'Seats'.padStart(6)} ${'AliveAI'.padStart(aliveColWidth)} | ` +
        headers.map((h, idx) => h.padEnd(widths[idx])).join(' | ');
      lines.push('');
      lines.push(`  ${title}`);
      lines.push(headerLine);
      lines.push(`  ${'-'.repeat(headerLine.length - 2)}`);
      for (const r of rows) {
        lines.push(
          `  ${r.label.padEnd(17)} ${r.turns.padStart(5)} ${r.seats.padStart(6)} ${r.aliveAi.padStart(aliveColWidth)} | ` +
            r.cells.map((c, idx) => c.padEnd(widths[idx])).join(' | '),
        );
      }
    };

    renderMetricTable('Wall-Clock Latency (ms) — mean / p50 / p95 / p99 / max (AliveAI = min/avg/max):', 'wall');
    renderMetricTable('Process CPU Latency (ms) — mean / p50 / p95 / p99 / max (AliveAI = min/avg/max):', 'cpu');

    const g4 = lobby.gateG4;
    const extras = [];
    if (g4.missingPhases?.length > 0) extras.push(`missing phases: ${g4.missingPhases.join(', ')}`);
    if (g4.failingPhases?.length > 0) extras.push(`failing phases: ${g4.failingPhases.join(', ')}`);
    if (g4.nonGatingReasons?.length > 0) extras.push(`non-gating: ${g4.nonGatingReasons.join('; ')}`);
    lines.push('');
    lines.push(
      `  G4 WASM Verdict (${lobby.players}p): ${g4.verdict} (Early p95=${fmtMs(g4.phaseP95Ms.early)} ms, Mid p95=${fmtMs(g4.phaseP95Ms.mid)} ms, Late p95=${fmtMs(g4.phaseP95Ms.late)} ms; threshold <= ${g4.thresholdMs} ms)` +
        (extras.length > 0 ? ` [${extras.join(' | ')}]` : ''),
    );
  }

  lines.push('');
  const overallExtras = [];
  if (gateG4.nonGatingReasons?.length > 0) {
    overallExtras.push(`non-gating: ${gateG4.nonGatingReasons.join('; ')}`);
  }
  lines.push(
    `OVERALL G4 WASM VERDICT: ${gateG4.verdict} (worst phase p95=${fmtMs(gateG4.worstP95Ms)} ms, threshold <= ${gateG4.thresholdMs} ms)` +
      (overallExtras.length > 0 ? ` [${overallExtras.join(' | ')}]` : ''),
  );
  lines.push('Notes:');
  for (const note of report.notes ?? BENCHMARK_NOTES) {
    lines.push(`  - ${note}`);
  }
  return lines.join('\n');
}

export function runBenchmark(opts, deps = {}) {
  assertSafeSeedRange(opts.startSeed, opts.seeds);
  const repoRoot = deps._repoRoot ?? repoRootFromHere();
  const wasmPkg = ensureWasmPackage({
    wasmDir: opts.wasmDir,
    explicitWasmDir: Boolean(opts.explicitWasmDir),
    forceBuild: opts.forceBuild,
    allowAutoBuild: opts.allowAutoBuild,
    allowStale: Boolean(opts.allowStale),
    profile: opts.profile,
    cargoTargetDir: opts.cargoTargetDir,
    noOpt: opts.noOpt,
    repoRoot,
    quiet: opts.quiet,
    ...(deps._getGitProvenance ? { _getGitProvenance: deps._getGitProvenance } : {}),
    ...(deps._runWasmPack ? { _runWasmPack: deps._runWasmPack } : {}),
  });

  try {
    let searchSpecLabel = null;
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
      const warmupRes = runSingleGame(wasmPkg.wasmMod, warmupSetup, opts.warmupTurns, {
        timed: false,
        searchSpec: opts.searchSpec ?? null,
      });
      if (warmupRes.searchSpecLabel) {
        searchSpecLabel = warmupRes.searchSpecLabel;
      }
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
        const result = runSingleGame(wasmPkg.wasmMod, setup, opts.maxTurns, {
          timed: true,
          searchSpec: opts.searchSpec ?? null,
        });
        if (result.searchSpecLabel && !searchSpecLabel) {
          searchSpecLabel = result.searchSpecLabel;
        }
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
          peakRssMb: result.peakRssMb,
        });
      }

      const aggregated = aggregateTurnRecords(allTurnRecords, opts.thresholdMs, {
        deals: opts.deals,
        difficulty: opts.difficulty,
        players,
        minLateTurns: opts.minLateTurns,
        buildVerified: wasmPkg.buildVerified,
        buildNonGatingReasons: wasmPkg.buildNonGatingReasons,
      });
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
    const profileMeta = profileMetadataForDifficulty(opts.difficulty, opts.searchSpec ?? null);
    const report = buildJsonReport({
      config: {
        wasmDir: wasmPkg.wasmDir,
        ephemeralWasmDir: Boolean(wasmPkg.ephemeralDir),
        profile: wasmPkg.profile,
        profileKind: profileMeta.profileKind,
        profileLabel: profileMeta.profileLabel,
        searchSpec: opts.searchSpec ?? null,
        searchSpecLabel,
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
        minLateTurns: opts.minLateTurns,
        strict: opts.strict,
      },
      environment: {
        nodeVersion: process.version,
        platform: process.platform,
        arch: process.arch,
        cpuModel: cpus?.[0]?.model?.trim() || 'unknown',
        cpuCount: cpus?.length ?? 0,
        wasmBytes: wasmPkg.wasmBytes,
        wasmSha256: wasmPkg.wasmSha256,
        wasmEntrySha256: wasmPkg.entrySha256,
        wasmProfile: wasmPkg.profile,
        wasmNoOpt: wasmPkg.noOpt,
        buildStamp: wasmPkg.stamp,
        wasmStale: wasmPkg.stale,
        wasmStaleReasons: wasmPkg.staleReasons,
        gitCommit: wasmPkg.gitCommit,
        gitDirty: wasmPkg.gitDirty,
        buildVerified: wasmPkg.buildVerified,
        buildNonGatingReasons: wasmPkg.buildNonGatingReasons,
      },
      lobbies,
    });

    if (opts.jsonOut) {
      const outPath = resolve(opts.jsonOut);
      mkdirSync(dirname(outPath), { recursive: true });
      writeFileSync(outPath, `${JSON.stringify(report, null, 2)}\n`, 'utf8');
    }

    return report;
  } finally {
    if (wasmPkg.ephemeralDir) {
      rmSync(wasmPkg.ephemeralDir, { recursive: true, force: true });
    }
  }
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
    const exitCode = exitCodeForVerdict(report.gateG4.verdict, opts.strict);
    if (exitCode !== 0) {
      process.exit(exitCode);
    }
  } catch (err) {
    process.stderr.write(`Error: ${err instanceof Error ? err.message : String(err)}\n`);
    process.exit(2);
  }
}
