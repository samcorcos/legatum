import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import { dirname, join, resolve } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import {
  BUILD_STAMP_FILENAME,
  DEFAULT_G4_THRESHOLD_MS,
  DEFAULT_MIN_LATE_TURNS,
  DEFAULT_PROFILE,
  FACTIONS,
  MAX_PLAYERS,
  SCHEMA_VERSION,
  aggregateG4Verdicts,
  aggregateTurnRecords,
  assertSafeSeedRange,
  buildGameSetup,
  buildJsonReport,
  computeFileSha256,
  createPrivateWasmDir,
  defaultMapDimensions,
  ensureWasmPackage,
  evaluateBuildEligibility,
  evaluateG4Gate,
  exitCodeForVerdict,
  formatSummaryTable,
  nearestRankPercentile,
  parseArgs,
  phaseForTurn,
  profileMetadataForDifficulty,
  runBenchmark,
  runSingleGame,
  summarizeDistribution,
  summarizeSamples,
  usageText,
  validateBuildStamp,
} from './wasm_latency_bench.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));
const BENCH_SCRIPT = resolve(HERE, 'wasm_latency_bench.mjs');

function makeTempDir(prefix = 'legatum-wasm-bench-test-') {
  return mkdtempSync(join(os.tmpdir(), prefix));
}

function writeMockWasmPkg(dir, { wasmContent = 'mock-wasm-bytes-v1', endTurnDelayMs = 0, finishOnTurn = 3 } = {}) {
  const jsSource = `
class MockGame {
  constructor(setupJson) {
    this.setup = JSON.parse(setupJson);
    this.currentTurn = 1;
    this.aiSeats = this.setup.players.filter((p) => !p.is_human).length;
    this.remainingToPlan = this.aiSeats;
    this.appliedSearchSpec = null;
  }
  set_hard_search_spec(spec) {
    const trimmed = String(spec ?? '').trim();
    if (!trimmed || trimmed.includes('bogus') || trimmed.includes('omniscient')) {
      throw new Error('unknown search option ' + trimmed);
    }
    this.appliedSearchSpec = trimmed;
    return 'mock-label(' + trimmed + ')';
  }
  turn() { return this.currentTurn; }
  hash() { return 'hash-' + this.currentTurn; }
  view(playerId) {
    return JSON.stringify({
      me: playerId,
      turn: this.currentTurn,
      players: this.setup.players.map((p, idx) => ({ id: idx, alive: true })),
    });
  }
  plan_ahead() {
    this.remainingToPlan = Math.max(0, this.remainingToPlan - 1);
    return this.remainingToPlan;
  }
  end_turn() {
    const delay = ${Number(endTurnDelayMs)};
    if (delay > 0) {
      const target = performance.now() + delay;
      while (performance.now() < target) {}
    }
    const resolved = this.currentTurn;
    this.currentTurn += 1;
    this.remainingToPlan = this.aiSeats;
    const finished = resolved >= ${Number(finishOnTurn)};
    return JSON.stringify({
      turn: resolved,
      hash: 'hash-' + resolved,
      finished,
      winner: finished ? 1 : null,
    });
  }
  free() {}
}
module.exports = {
  Game: MockGame,
  advisor_orders() { return '[]'; },
};
`;
  writeFileSync(join(dir, 'legatum_wasm.js'), jsSource, 'utf8');
  writeFileSync(join(dir, 'legatum_wasm_bg.wasm'), Buffer.from(wasmContent, 'utf8'));
}

function writeStampForMockPkg(
  dir,
  {
    gitCommit,
    gitDirty = false,
    profile = DEFAULT_PROFILE,
    noOpt = false,
    wasmSha256 = computeFileSha256(join(dir, 'legatum_wasm_bg.wasm')),
    entrySha256 = computeFileSha256(join(dir, 'legatum_wasm.js')),
  },
) {
  const stamp = {
    gitCommit,
    gitDirty,
    profile,
    noOpt,
    wasmSha256,
    entrySha256,
    builtAt: '2026-12-26T00:00:00.000Z',
  };
  writeFileSync(join(dir, BUILD_STAMP_FILENAME), `${JSON.stringify(stamp, null, 2)}\n`, 'utf8');
  return stamp;
}

function makeTempGitRepoWithBench() {
  const repoDir = makeTempDir('legatum-wasm-cli-repo-');
  const scriptDir = join(repoDir, 'tools', 'sim');
  mkdirSync(scriptDir, { recursive: true });
  const scriptPath = join(scriptDir, 'wasm_latency_bench.mjs');
  copyFileSync(BENCH_SCRIPT, scriptPath);
  execFileSync('git', ['init', '-q'], { cwd: repoDir });
  execFileSync('git', ['add', 'tools/sim/wasm_latency_bench.mjs'], { cwd: repoDir });
  execFileSync(
    'git',
    ['-c', 'user.name=Test', '-c', 'user.email=test@example.com', '-c', 'commit.gpgsign=false', 'commit', '-q', '-m', 'init'],
    { cwd: repoDir },
  );
  const headCommit = execFileSync('git', ['rev-parse', 'HEAD'], { cwd: repoDir, encoding: 'utf8' }).trim();
  return { repoDir, scriptPath, headCommit };
}

const HIDE_UNTRACKED_GIT_ENV = Object.freeze({
  GIT_CONFIG_COUNT: '1',
  GIT_CONFIG_KEY_0: 'status.showUntrackedFiles',
  GIT_CONFIG_VALUE_0: 'no',
});

function runBenchCli(
  scriptPath,
  {
    wasmDir,
    noBuild = true,
    players = 6,
    seeds = 1,
    maxTurns = 170,
    warmupTurns = 0,
    strict = true,
    extraArgs = [],
    env,
  } = {},
) {
  const args = [scriptPath];
  if (wasmDir !== undefined) args.push('--wasm-dir', wasmDir);
  if (noBuild) args.push('--no-build');
  args.push(
    '--players', String(players),
    '--seeds', String(seeds),
    '--max-turns', String(maxTurns),
    '--warmup-turns', String(warmupTurns),
  );
  if (strict) args.push('--strict');
  args.push('--quiet', ...extraArgs);
  return spawnSync(process.execPath, args, {
    encoding: 'utf8',
    ...(env ? { env } : {}),
  });
}

test('createPrivateWasmDir creates unique private mode-0700 directories', () => {
  const dirA = createPrivateWasmDir();
  const dirB = createPrivateWasmDir();
  try {
    assert.notEqual(dirA, dirB);
    assert.ok(dirA.startsWith(join(os.tmpdir(), 'legatum-wasm-bench-')));
    assert.ok(dirB.startsWith(join(os.tmpdir(), 'legatum-wasm-bench-')));
    if (process.platform !== 'win32') {
      assert.equal(statSync(dirA).mode & 0o777, 0o700);
      assert.equal(statSync(dirB).mode & 0o777, 0o700);
    }
  } finally {
    rmSync(dirA, { recursive: true, force: true });
    rmSync(dirB, { recursive: true, force: true });
  }
});

test('nearestRankPercentile uses exact nearest-rank indexing', () => {
  assert.equal(nearestRankPercentile([], 95), null);
  assert.equal(nearestRankPercentile([42], 50), 42);
  assert.equal(nearestRankPercentile([42], 95), 42);
  assert.equal(nearestRankPercentile([42], 99), 42);

  const hundred = Array.from({ length: 100 }, (_, i) => i + 1);
  assert.equal(nearestRankPercentile(hundred, 50), 50);
  assert.equal(nearestRankPercentile(hundred, 95), 95);
  assert.equal(nearestRankPercentile(hundred, 99), 99);

  const ten = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
  assert.equal(nearestRankPercentile(ten, 50), 50);
  assert.equal(nearestRankPercentile(ten, 95), 100);
  assert.equal(nearestRankPercentile(ten, 99), 100);

  const twenty = Array.from({ length: 20 }, (_, i) => (i + 1) * 5);
  assert.equal(nearestRankPercentile(twenty, 95), 95);
  assert.equal(nearestRankPercentile(twenty, 99), 100);

  assert.throws(() => nearestRankPercentile([1, 2], 0), RangeError);
  assert.throws(() => nearestRankPercentile([1, 2], 101), RangeError);
});

test('summarizeSamples and summarizeDistribution handle unsorted, empty, and invalid inputs', () => {
  assert.deepEqual(summarizeSamples([]), {
    count: 0,
    mean: null,
    p50: null,
    p95: null,
    p99: null,
    max: null,
  });

  const input = [90, 10, 50, 30, 70, 20, 80, 40, 60, 100];
  const copy = [...input];
  const stats = summarizeSamples(input);
  assert.deepEqual(input, copy, 'must not mutate input array');
  assert.equal(stats.count, 10);
  assert.equal(stats.mean, 55);
  assert.equal(stats.p50, 50);
  assert.equal(stats.p95, 100);
  assert.equal(stats.p99, 100);
  assert.equal(stats.max, 100);

  assert.throws(() => summarizeSamples([1, Number.NaN]), TypeError);
  assert.throws(() => summarizeSamples([1, Number.POSITIVE_INFINITY]), TypeError);

  assert.deepEqual(summarizeDistribution([]), { count: 0, min: null, avg: null, max: null });
  assert.deepEqual(summarizeDistribution([5, 5, 4, 3, 3]), { count: 5, min: 3, avg: 4, max: 5 });
});

test('phaseForTurn maps exact RFC #3236 Early/Mid/Late boundaries', () => {
  assert.equal(phaseForTurn(0), null);
  assert.equal(phaseForTurn(-1), null);
  assert.equal(phaseForTurn(1), 'early');
  assert.equal(phaseForTurn(60), 'early');
  assert.equal(phaseForTurn(61), 'mid');
  assert.equal(phaseForTurn(140), 'mid');
  assert.equal(phaseForTurn(141), 'late');
  assert.equal(phaseForTurn(250), 'late');
  assert.equal(phaseForTurn(251), null);
});

test('evaluateG4Gate enforces PASS, FAIL beats INCOMPLETE, INCOMPLETE, and NON_GATING', () => {
  // PASS: on-spec, all three phases populated, late.count >= 20, all p95 <= 2000.
  const pass = evaluateG4Gate(
    {
      early: { count: 60, p95: 120.5 },
      mid: { count: 80, p95: 850.0 },
      late: { count: 20, p95: 2000.0 },
    },
    DEFAULT_G4_THRESHOLD_MS,
    { deals: true, difficulty: 'Hard', players: 6, minLateTurns: 20 },
  );
  assert.equal(pass.verdict, 'PASS');
  assert.equal(pass.gating, true);
  assert.deepEqual(pass.missingPhases, []);
  assert.deepEqual(pass.failingPhases, []);
  assert.deepEqual(pass.nonGatingReasons, []);
  assert.equal(pass.worstP95Ms, 2000.0);

  // FAIL: all three phases have samples, Mid and Late exceed 2000 ms.
  const fail = evaluateG4Gate(
    {
      early: { count: 60, p95: 150 },
      mid: { count: 80, p95: 2000.1 },
      late: { count: 110, p95: 2450.5 },
    },
    DEFAULT_G4_THRESHOLD_MS,
  );
  assert.equal(fail.verdict, 'FAIL');
  assert.deepEqual(fail.missingPhases, []);
  assert.deepEqual(fail.failingPhases, ['mid', 'late']);
  assert.equal(fail.worstP95Ms, 2450.5);

  // INCOMPLETE: on-spec, missing Late samples while Early & Mid pass.
  const incompleteMissingLate = evaluateG4Gate(
    {
      early: { count: 60, p95: 100 },
      mid: { count: 80, p95: 400 },
      late: { count: 0, p95: null },
    },
    DEFAULT_G4_THRESHOLD_MS,
  );
  assert.equal(incompleteMissingLate.verdict, 'INCOMPLETE');
  assert.deepEqual(incompleteMissingLate.missingPhases, ['late']);
  assert.deepEqual(incompleteMissingLate.failingPhases, []);

  // FAIL beats INCOMPLETE: if ANY populated phase exceeds thresholdMs, report FAIL
  // even if another phase has 0 samples.
  const failBeatsIncomplete = evaluateG4Gate(
    {
      early: { count: 60, p95: 100 },
      mid: { count: 80, p95: 2500 },
      late: { count: 0, p95: null },
    },
    DEFAULT_G4_THRESHOLD_MS,
  );
  assert.equal(failBeatsIncomplete.verdict, 'FAIL');
  assert.deepEqual(failBeatsIncomplete.missingPhases, ['late']);
  assert.deepEqual(failBeatsIncomplete.failingPhases, ['mid']);

  // NON_GATING: off-spec runs (deals=false, difficulty!=Normal, players<6, thresholdMs!=2000, late.turns<minLateTurns).
  const okPhases = {
    early: { count: 60, p95: 10 },
    mid: { count: 80, p95: 20 },
    late: { count: 40, p95: 30 },
  };

  const offDeals = evaluateG4Gate(okPhases, 2000, { deals: false, difficulty: 'Hard', players: 6 });
  assert.equal(offDeals.verdict, 'NON_GATING');
  assert.equal(offDeals.gating, false);
  assert.ok(offDeals.nonGatingReasons.some((r) => r.includes('deals')));

  const offDiff = evaluateG4Gate(okPhases, 2000, { deals: true, difficulty: 'Normal', players: 6 });
  assert.equal(offDiff.verdict, 'NON_GATING');
  assert.ok(offDiff.nonGatingReasons.some((r) => r.includes('difficulty')));

  const offPlayers = evaluateG4Gate(okPhases, 2000, { deals: true, difficulty: 'Hard', players: 4 });
  assert.equal(offPlayers.verdict, 'NON_GATING');
  assert.ok(offPlayers.nonGatingReasons.some((r) => r.includes('players')));

  const offThreshold = evaluateG4Gate(okPhases, 5000, { deals: true, difficulty: 'Hard', players: 6 });
  assert.equal(offThreshold.verdict, 'NON_GATING');
  assert.ok(offThreshold.nonGatingReasons.some((r) => r.includes('thresholdMs')));

  const fewLateTurns = evaluateG4Gate(
    {
      early: { count: 60, p95: 10 },
      mid: { count: 80, p95: 20 },
      late: { count: 19, p95: 30 },
    },
    2000,
    { deals: true, difficulty: 'Hard', players: 6, minLateTurns: 20 },
  );
  assert.equal(fewLateTurns.verdict, 'NON_GATING');
  assert.equal(fewLateTurns.gating, false);
  assert.ok(fewLateTurns.nonGatingReasons.some((r) => r.includes('late phase has 19 turns')));

  // Unverified build is NEVER eligible for PASS -> NON_GATING even with passing latency.
  const unverifiedBuild = evaluateG4Gate(okPhases, 2000, {
    deals: true,
    difficulty: 'Hard',
    players: 6,
    minLateTurns: 20,
    buildVerified: false,
    buildNonGatingReasons: ['build is unstamped (missing .build-stamp.json; profile=unknown)'],
  });
  assert.equal(unverifiedBuild.verdict, 'NON_GATING');
  assert.equal(unverifiedBuild.gating, false);
  assert.equal(unverifiedBuild.buildVerified, false);
  assert.ok(unverifiedBuild.nonGatingReasons.some((r) => r.includes('unstamped')));

  // Unverified build with omitted reasons synthesizes an explicit fallback reason.
  const unverifiedFallback = evaluateG4Gate(okPhases, 2000, {
    deals: true,
    difficulty: 'Hard',
    players: 6,
    minLateTurns: 20,
    buildVerified: false,
  });
  assert.equal(unverifiedFallback.verdict, 'NON_GATING');
  assert.equal(unverifiedFallback.gating, false);
  assert.equal(unverifiedFallback.buildVerified, false);
  assert.ok(unverifiedFallback.buildNonGatingReasons.length > 0);

  // FAIL still wins over NON_GATING when a populated phase breaches thresholdMs (diagnostic FAIL).
  const unverifiedFail = evaluateG4Gate(
    {
      early: { count: 60, p95: 2500 },
      mid: { count: 0, p95: null },
      late: { count: 0, p95: null },
    },
    2000,
    {
      deals: true,
      difficulty: 'Hard',
      players: 6,
      buildVerified: false,
      buildNonGatingReasons: ['working tree is dirty'],
    },
  );
  assert.equal(unverifiedFail.verdict, 'FAIL');
  assert.equal(unverifiedFail.gating, false);
  assert.equal(unverifiedFail.buildVerified, false);
});

test('evaluateBuildEligibility certifies only clean, stamped, non-stale, optimized wasm-release builds matching HEAD', () => {
  const validStamp = {
    gitCommit: 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
    gitDirty: false,
    profile: 'wasm-release',
    noOpt: false,
    wasmSha256: '1111111111111111111111111111111111111111111111111111111111111111',
    entrySha256: '2222222222222222222222222222222222222222222222222222222222222222',
  };
  const validInput = {
    stamp: validStamp,
    stale: false,
    staleReasons: [],
    profile: 'wasm-release',
    noOpt: false,
    wasmSha256: validStamp.wasmSha256,
    entrySha256: validStamp.entrySha256,
    gitCommit: validStamp.gitCommit,
    gitDirty: false,
  };
  assert.deepEqual(evaluateBuildEligibility(validInput), {
    buildVerified: true,
    buildNonGatingReasons: [],
  });

  // Unstamped / profile=unknown
  const unstamped = evaluateBuildEligibility({ ...validInput, stamp: null, profile: 'unknown', noOpt: null });
  assert.equal(unstamped.buildVerified, false);
  assert.ok(unstamped.buildNonGatingReasons.some((r) => r.includes('unstamped')));

  // Stale / mismatched commit
  const mismatchedCommit = evaluateBuildEligibility({
    ...validInput,
    stale: true,
    staleReasons: ['gitCommit mismatch'],
    gitCommit: 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb',
  });
  assert.equal(mismatchedCommit.buildVerified, false);
  assert.ok(mismatchedCommit.buildNonGatingReasons.some((r) => r.includes('stale')));
  assert.ok(mismatchedCommit.buildNonGatingReasons.some((r) => r.includes('does not match HEAD')));

  // Dirty working tree
  const dirtyTree = evaluateBuildEligibility({
    ...validInput,
    gitDirty: true,
    stamp: { ...validStamp, gitDirty: true },
  });
  assert.equal(dirtyTree.buildVerified, false);
  assert.ok(dirtyTree.buildNonGatingReasons.some((r) => r.includes('dirty')));

  // --no-opt
  const noOptBuild = evaluateBuildEligibility({
    ...validInput,
    noOpt: true,
    stamp: { ...validStamp, noOpt: true },
  });
  assert.equal(noOptBuild.buildVerified, false);
  assert.ok(noOptBuild.buildNonGatingReasons.some((r) => r.includes('--no-opt')));

  // --profile release
  const releaseProfile = evaluateBuildEligibility({
    ...validInput,
    profile: 'release',
    stamp: { ...validStamp, profile: 'release' },
  });
  assert.equal(releaseProfile.buildVerified, false);
  assert.ok(releaseProfile.buildNonGatingReasons.some((r) => r.includes('profile is release')));

  // Tampered JS entry SHA-256
  const tamperedEntry = evaluateBuildEligibility({
    ...validInput,
    entrySha256: 'deadbeef',
  });
  assert.equal(tamperedEntry.buildVerified, false);
  assert.ok(tamperedEntry.buildNonGatingReasons.some((r) => r.includes('JS entry SHA-256')));
});

test('aggregateG4Verdicts preserves FAIL > INCOMPLETE > NON_GATING > PASS', () => {
  assert.equal(aggregateG4Verdicts([]).verdict, 'INCOMPLETE');
  assert.equal(
    aggregateG4Verdicts([
      { players: 6, verdict: 'PASS', gating: true, worstP95Ms: 800, missingPhases: [], failingPhases: [], nonGatingReasons: [] },
      { players: 8, verdict: 'PASS', gating: true, worstP95Ms: 1450, missingPhases: [], failingPhases: [], nonGatingReasons: [] },
    ]).verdict,
    'PASS',
  );
  const nonGatingAgg = aggregateG4Verdicts([
    { players: 4, verdict: 'NON_GATING', gating: false, worstP95Ms: 15, missingPhases: [], failingPhases: [], nonGatingReasons: ['players is 4 (G4 requires >= 6)'] },
    { players: 6, verdict: 'PASS', gating: true, worstP95Ms: 30, missingPhases: [], failingPhases: [], nonGatingReasons: [] },
  ]);
  assert.equal(nonGatingAgg.verdict, 'NON_GATING');
  assert.equal(nonGatingAgg.gating, false);
  assert.ok(nonGatingAgg.nonGatingReasons[0].includes('4p:'));

  assert.equal(
    aggregateG4Verdicts([
      { players: 4, verdict: 'NON_GATING', gating: false, worstP95Ms: 15, missingPhases: [], failingPhases: [], nonGatingReasons: ['players is 4'] },
      { players: 6, verdict: 'INCOMPLETE', gating: false, worstP95Ms: 400, missingPhases: ['late'], failingPhases: [], nonGatingReasons: [] },
    ]).verdict,
    'INCOMPLETE',
  );
  assert.equal(
    aggregateG4Verdicts([
      { players: 6, verdict: 'INCOMPLETE', gating: false, worstP95Ms: 400, missingPhases: ['late'], failingPhases: [], nonGatingReasons: [] },
      { players: 8, verdict: 'FAIL', gating: true, worstP95Ms: 2500, missingPhases: [], failingPhases: ['late'], nonGatingReasons: [] },
    ]).verdict,
    'FAIL',
  );
});

test('exitCodeForVerdict maps strict and non-strict exit codes accurately', () => {
  for (const v of ['PASS', 'FAIL', 'INCOMPLETE', 'NON_GATING']) {
    assert.equal(exitCodeForVerdict(v, false), 0);
  }
  assert.equal(exitCodeForVerdict('PASS', true), 0);
  assert.equal(exitCodeForVerdict('FAIL', true), 1);
  assert.equal(exitCodeForVerdict('INCOMPLETE', true), 2);
  assert.equal(exitCodeForVerdict('NON_GATING', true), 3);
});

test('aggregateTurnRecords tracks aliveAiSeats distribution and evaluates G4 gating', () => {
  const mkTurn = (turn, seatWallMs, stepWallMs, cpuScale = 0.9) => {
    const wholeLobbyPlanWallMs = seatWallMs.reduce((a, b) => a + b, 0);
    const singleSeatPlanCpuMs = seatWallMs.map((x) => x * cpuScale);
    const wholeLobbyPlanCpuMs = wholeLobbyPlanWallMs * cpuScale;
    const stepCpuMs = stepWallMs * cpuScale;
    return {
      seed: 7000001,
      turn,
      aiSeatsPlanned: seatWallMs.length,
      singleSeatPlanWallMs: seatWallMs,
      singleSeatPlanCpuMs,
      wholeLobbyPlanWallMs,
      wholeLobbyPlanCpuMs,
      stepWallMs,
      stepCpuMs,
      wholeLobbyTotalWallMs: wholeLobbyPlanWallMs + stepWallMs,
      wholeLobbyTotalCpuMs: wholeLobbyPlanCpuMs + stepCpuMs,
    };
  };

  const records = [
    mkTurn(1, [10, 20, 30, 10, 10], 5), // early, 5 alive AI
    mkTurn(60, [20, 20, 20, 10], 10), // early, 4 alive AI
    mkTurn(61, [100, 120, 130, 10], 20), // mid, 4 alive AI
    mkTurn(140, [150, 150, 150], 30), // mid, 3 alive AI
    mkTurn(141, [300, 350, 400], 50), // late, 3 alive AI, total=1100
    mkTurn(250, [500, 500], 100), // late, 2 alive AI, total=1100 -> make it 1600 below
    mkTurn(255, [10, 10], 5), // beyond T250 -> overall only
  ];
  records[5] = mkTurn(250, [750, 750], 100); // late, 2 alive AI, total=1600

  // Default minLateTurns=20 with only 2 late turns -> NON_GATING.
  const aggDefaultMin = aggregateTurnRecords(records, 2000, { deals: true, difficulty: 'Hard', players: 6 });
  assert.equal(aggDefaultMin.gateG4.verdict, 'NON_GATING');
  assert.deepEqual(aggDefaultMin.phases.early.aliveAiSeats, { count: 2, min: 4, avg: 4.5, max: 5 });
  assert.deepEqual(aggDefaultMin.phases.mid.aliveAiSeats, { count: 2, min: 3, avg: 3.5, max: 4 });
  assert.deepEqual(aggDefaultMin.phases.late.aliveAiSeats, { count: 2, min: 2, avg: 2.5, max: 3 });

  // With minLateTurns=2 -> PASS.
  const agg = aggregateTurnRecords(records, 2000, { deals: true, difficulty: 'Hard', players: 6, minLateTurns: 2 });
  assert.equal(agg.phases.early.turns, 2);
  assert.equal(agg.phases.early.seatPlans, 9);
  assert.equal(agg.phases.late.wholeLobbyTotal.wall.p95, 1600);
  assert.equal(agg.overall.turns, 7);
  assert.equal(agg.gateG4.verdict, 'PASS');
  assert.equal(agg.gateG4.worstP95Ms, 1600);

  // Tighter threshold triggers FAIL on Late.
  const aggFail = aggregateTurnRecords(records, 1500, { deals: true, difficulty: 'Hard', players: 6, minLateTurns: 2 });
  assert.equal(aggFail.gateG4.verdict, 'FAIL');
  assert.deepEqual(aggFail.gateG4.failingPhases, ['late']);

  // Without Late turns -> INCOMPLETE.
  const aggIncomplete = aggregateTurnRecords(records.slice(0, 4), 2000, { deals: true, difficulty: 'Hard', players: 6 });
  assert.equal(aggIncomplete.gateG4.verdict, 'INCOMPLETE');
  assert.deepEqual(aggIncomplete.gateG4.missingPhases, ['late']);
});

test('buildGameSetup creates live-matching deterministic setups and honest baseline labels', () => {
  assert.deepEqual(defaultMapDimensions(4), { width: 40, height: 26 });
  assert.deepEqual(defaultMapDimensions(6), { width: 48, height: 32 });
  assert.deepEqual(defaultMapDimensions(8), { width: 48, height: 32 });

  assert.deepEqual(profileMetadataForDifficulty('Hard'), {
    profileKind: 'shipped_hard_baseline',
    profileLabel: 'Shipped Normal baseline',
  });
  assert.deepEqual(profileMetadataForDifficulty('Hard', 'live'), {
    profileKind: 'live_normal_baseline_explicit',
    profileLabel: 'Live Normal baseline (live)',
  });
  assert.deepEqual(profileMetadataForDifficulty('Hard', 'k=0,jt,jtd=2,vf,wp'), {
    profileKind: 'live_search_challenger',
    profileLabel: 'Normal search challenger (k=0,jt,jtd=2,vf,wp)',
  });
  assert.deepEqual(profileMetadataForDifficulty('Normal'), {
    profileKind: 'shipped_normal',
    profileLabel: 'Shipped Easy (non-gating)',
  });

  const s6 = buildGameSetup({ seed: 7000001, players: 6 });
  assert.equal(s6.seed, '7000001');
  assert.equal(s6.width, 48);
  assert.equal(s6.height, 32);
  assert.equal(s6.deals, true);
  assert.equal(s6.barbarians, true);
  assert.equal(s6.turn_limit, null);
  assert.equal(s6.players.length, 6);
  assert.equal(s6.players[0].is_human, true);
  assert.equal(s6.players.filter((p) => !p.is_human).length, 5);
  assert.equal(new Set(s6.players.map((p) => p.faction)).size, 6);
  for (const p of s6.players) {
    assert.ok(FACTIONS.includes(p.faction));
    assert.equal(p.difficulty, 'Hard');
  }

  // Lobby player count is capped at 8 (matching crates/core/src/validation.rs).
  assert.equal(MAX_PLAYERS, 8);
  assert.equal(buildGameSetup({ seed: 7000001, players: 8 }).players.length, 8);
  assert.throws(() => buildGameSetup({ seed: 7000001, players: 1 }), RangeError);
  assert.throws(() => buildGameSetup({ seed: 7000001, players: 9 }), RangeError);
});

test('parseArgs defaults profile to wasm-release and ephemeral wasmDir=null', () => {
  assert.equal(DEFAULT_PROFILE, 'wasm-release');
  const defaults = parseArgs([]);
  assert.equal(defaults.wasmDir, null);
  assert.equal(defaults.profile, 'wasm-release');
  assert.equal(defaults.explicitWasmDir, false);
  assert.equal(defaults.allowStale, false);
  assert.equal(defaults.minLateTurns, DEFAULT_MIN_LATE_TURNS);
  assert.equal(defaults.strict, false);
  assert.deepEqual(defaults.playersList, [6]);
  assert.equal(defaults.maxTurns, 250);
  assert.equal(defaults.seeds, 3);
  assert.equal(defaults.startSeed, 7000001);
  assert.equal(defaults.deals, true);
  assert.equal(defaults.allAiSeats, false);
  assert.equal(defaults.thresholdMs, 2000);
  assert.equal(defaults.searchSpec, null);

  const custom = parseArgs([
    '--wasm-dir', '/tmp/custom-wasm',
    '--no-build',
    '--allow-stale',
    '--players', '6,8',
    '--seeds=2',
    '--max-turns', '150',
    '--start-seed', '8000001',
    '--search-spec', 'k=0,jt,jtd=2,vf,wp',
    '--all-ai-seats',
    '--no-deals',
    '--warmup-turns', '0',
    '--min-late-turns', '30',
    '--strict',
    '--json-out', '/tmp/out.json',
    '--profile', 'release',
  ]);
  assert.equal(custom.wasmDir, '/tmp/custom-wasm');
  assert.equal(custom.explicitWasmDir, true);
  assert.equal(custom.allowAutoBuild, false);
  assert.equal(custom.allowStale, true);
  assert.deepEqual(custom.playersList, [6, 8]);
  assert.equal(custom.seeds, 2);
  assert.equal(custom.maxTurns, 150);
  assert.equal(custom.startSeed, 8000001);
  assert.equal(custom.searchSpec, 'k=0,jt,jtd=2,vf,wp');
  assert.equal(custom.allAiSeats, true);
  assert.equal(custom.deals, false);
  assert.equal(custom.warmupTurns, 0);
  assert.equal(custom.minLateTurns, 30);
  assert.equal(custom.strict, true);
  assert.equal(custom.jsonOut, '/tmp/out.json');
  assert.equal(custom.profile, 'release');

  assert.equal(
    parseArgs(['--search-spec=k=3,h=8,d=1,r=3,z,jt,jtd=2,vf,wp,rc=full']).searchSpec,
    'k=3,h=8,d=1,r=3,z,jt,jtd=2,vf,wp,rc=full',
  );
  assert.throws(() => parseArgs(['--search-spec', '']), /non-empty search spec/);
  assert.throws(() => parseArgs(['--search-spec', '   ']), /non-empty search spec/);
  assert.throws(() => parseArgs(['--search-spec', ',,,']), /non-empty search spec/);
  assert.throws(
    () => parseArgs(['--difficulty', 'Normal', '--search-spec', 'k=0,jt,jtd=2,vf,wp']),
    /--search-spec requires --difficulty Hard/,
  );

  assert.throws(() => parseArgs(['--unknown-flag']));
  assert.throws(() => parseArgs(['--players', '1']));
  assert.throws(() => parseArgs(['--players', '9']));
  assert.throws(() => parseArgs(['--players', '13']));
  assert.throws(() => parseArgs(['--profile', 'bogus']));
  assert.throws(() => parseArgs(['--min-late-turns', '0']));
  assert.throws(() => parseArgs(['--wasm-dir=']));

  // Safe integer seed boundary & range overflow checks (prevents silent seed rounding/duplication).
  assert.equal(parseArgs(['--start-seed', '9007199254740991', '--seeds', '1']).startSeed, Number.MAX_SAFE_INTEGER);
  assert.equal(parseArgs(['--start-seed', '9007199254740990', '--seeds', '2']).startSeed, Number.MAX_SAFE_INTEGER - 1);
  assert.throws(() => parseArgs(['--start-seed', '9007199254740992', '--seeds', '1']), /safe integer/);
  assert.throws(() => parseArgs(['--start-seed', '9007199254740993', '--seeds', '3']), /safe integer/);
  assert.throws(() => parseArgs(['--start-seed', '9007199254740990', '--seeds', '3']), /MAX_SAFE_INTEGER/);
  assert.throws(() => parseArgs(['--start-seed', '9007199254740991', '--seeds', '2']), /MAX_SAFE_INTEGER/);
  assert.throws(() => assertSafeSeedRange(Number.MAX_SAFE_INTEGER, 2), RangeError);

  const help = usageText();
  assert.match(help, /private temp dir, mode 0700, removed on exit/);
  assert.match(help, /Gate G4 Eligibility:/);
  assert.match(help, /NON_GATING/);
});

test('validateBuildStamp rejects commit, dirty-tree, profile, noOpt, wasmSha256, and entrySha256 mismatches', () => {
  const base = {
    gitCommit: 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
    gitDirty: false,
    profile: 'wasm-release',
    noOpt: false,
    wasmSha256: '1111111111111111111111111111111111111111111111111111111111111111',
    entrySha256: '2222222222222222222222222222222222222222222222222222222222222222',
  };
  assert.deepEqual(validateBuildStamp(base, base), { ok: true, mismatches: [] });

  const badCommit = validateBuildStamp({ ...base, gitCommit: 'bbbb' }, base);
  assert.equal(badCommit.ok, false);
  assert.ok(badCommit.mismatches.some((m) => m.includes('gitCommit')));

  // Dirty current tree is NEVER treated as fresh, even if the stamp was also dirty!
  const dirtyCurrent = validateBuildStamp({ ...base, gitDirty: true }, { ...base, gitDirty: true });
  assert.equal(dirtyCurrent.ok, false);
  assert.ok(dirtyCurrent.mismatches.some((m) => m.includes('working tree is dirty')));

  const badStampDirty = validateBuildStamp({ ...base, gitDirty: true }, base);
  assert.equal(badStampDirty.ok, false);
  assert.ok(badStampDirty.mismatches.some((m) => m.includes('dirty/unknown')));

  const badProfile = validateBuildStamp({ ...base, profile: 'release' }, base);
  assert.equal(badProfile.ok, false);
  assert.ok(badProfile.mismatches.some((m) => m.includes('profile')));

  const badNoOpt = validateBuildStamp({ ...base, noOpt: true }, base);
  assert.equal(badNoOpt.ok, false);
  assert.ok(badNoOpt.mismatches.some((m) => m.includes('noOpt')));

  const badWasmSha = validateBuildStamp({ ...base, wasmSha256: 'deadbeef' }, base);
  assert.equal(badWasmSha.ok, false);
  assert.ok(badWasmSha.mismatches.some((m) => m.includes('wasmSha256')));

  const badEntrySha = validateBuildStamp({ ...base, entrySha256: 'deadbeef' }, base);
  assert.equal(badEntrySha.ok, false);
  assert.ok(badEntrySha.mismatches.some((m) => m.includes('entrySha256')));
});

test('ensureWasmPackage defaults to private ephemeral build and cleans up via runBenchmark', () => {
  let builtDir = null;
  let buildCount = 0;
  const mockBuild = ({ args }) => {
    buildCount += 1;
    const outIdx = args.indexOf('--out-dir');
    builtDir = args[outIdx + 1];
    writeMockWasmPkg(builtDir, { wasmContent: `ephemeral-${buildCount}`, finishOnTurn: 180 });
  };

  // --no-build without --wasm-dir is refused.
  assert.throws(
    () =>
      ensureWasmPackage({
        wasmDir: null,
        explicitWasmDir: false,
        allowAutoBuild: false,
        repoRoot: os.tmpdir(),
        quiet: true,
        _getGitProvenance: () => ({ gitCommit: 'commit-clean', gitDirty: false }),
        _runWasmPack: mockBuild,
      }),
    /Cannot use --no-build without --wasm-dir/,
  );

  // Default runBenchmark builds into a fresh private dir (0700), certifies PASS, and deletes the dir on exit.
  const opts = parseArgs(['--players', '6', '--seeds', '1', '--max-turns', '170', '--warmup-turns', '0', '--quiet']);
  const report = runBenchmark(opts, {
    _repoRoot: os.tmpdir(),
    _getGitProvenance: () => ({ gitCommit: 'commit-clean', gitDirty: false }),
    _runWasmPack: mockBuild,
  });
  assert.equal(buildCount, 1);
  assert.ok(builtDir && builtDir.startsWith(join(os.tmpdir(), 'legatum-wasm-bench-')));
  assert.equal(existsSync(builtDir), false, 'ephemeral private temp dir must be cleaned up on exit');
  assert.equal(report.config.ephemeralWasmDir, true);
  assert.equal(report.environment.buildVerified, true);
  assert.equal(report.gateG4.verdict, 'PASS');

  // Unsafe seed range passed directly to runBenchmark must fail BEFORE invoking wasm-pack.
  let overflowBuildCount = 0;
  assert.throws(
    () =>
      runBenchmark(
        { ...opts, startSeed: Number.MAX_SAFE_INTEGER, seeds: 2 },
        {
          _repoRoot: os.tmpdir(),
          _getGitProvenance: () => ({ gitCommit: 'commit-clean', gitDirty: false }),
          _runWasmPack: () => {
            overflowBuildCount += 1;
          },
        },
      ),
    /MAX_SAFE_INTEGER/,
  );
  assert.equal(overflowBuildCount, 0, 'seed overflow must reject before building WASM');
});

test('ensureWasmPackage writes .build-stamp.json, rebuilds stale/dirty explicit --wasm-dir, and enforces --no-build / --allow-stale', () => {
  const tmpDir = makeTempDir();
  try {
    let buildCount = 0;
    let currentGit = { gitCommit: 'commit-1111', gitDirty: false };
    let buildWasmBytes = 'wasm-v1';

    const mockBuild = ({ args }) => {
      buildCount += 1;
      const outIdx = args.indexOf('--out-dir');
      const outDir = args[outIdx + 1];
      writeMockWasmPkg(outDir, { wasmContent: `${buildWasmBytes}-${buildCount}` });
    };

    // 1. Fresh build into explicit --wasm-dir writes .build-stamp.json with exact wasmSha256 & entrySha256.
    const first = ensureWasmPackage({
      wasmDir: tmpDir,
      explicitWasmDir: true,
      profile: 'wasm-release',
      noOpt: false,
      repoRoot: tmpDir,
      quiet: true,
      _getGitProvenance: () => currentGit,
      _runWasmPack: mockBuild,
    });
    assert.equal(buildCount, 1);
    assert.equal(first.rebuilt, true);
    assert.equal(first.ephemeralDir, null);
    assert.equal(first.profile, 'wasm-release');
    assert.equal(first.stale, false);
    assert.equal(first.buildVerified, true);
    assert.deepEqual(first.buildNonGatingReasons, []);
    assert.equal(first.wasmSha256, computeFileSha256(join(tmpDir, 'legatum_wasm_bg.wasm')));
    assert.equal(first.entrySha256, computeFileSha256(join(tmpDir, 'legatum_wasm.js')));
    const stampOnDisk = JSON.parse(readFileSync(join(tmpDir, BUILD_STAMP_FILENAME), 'utf8'));
    assert.equal(stampOnDisk.gitCommit, 'commit-1111');
    assert.equal(stampOnDisk.gitDirty, false);
    assert.equal(stampOnDisk.profile, 'wasm-release');
    assert.equal(stampOnDisk.noOpt, false);
    assert.equal(stampOnDisk.wasmSha256, first.wasmSha256);
    assert.equal(stampOnDisk.entrySha256, first.entrySha256);
    assert.equal(typeof stampOnDisk.builtAt, 'string');

    // 2. Reusing explicit --wasm-dir with clean matching git/profile/sha256 does NOT rebuild and stays verified.
    const reused = ensureWasmPackage({
      wasmDir: tmpDir,
      explicitWasmDir: true,
      profile: 'wasm-release',
      noOpt: false,
      repoRoot: tmpDir,
      quiet: true,
      _getGitProvenance: () => currentGit,
      _runWasmPack: mockBuild,
    });
    assert.equal(buildCount, 1);
    assert.equal(reused.rebuilt, false);
    assert.equal(reused.stale, false);
    assert.equal(reused.buildVerified, true);
    assert.equal(reused.profile, 'wasm-release');

    // 3. When working tree becomes dirty (gitDirty === true), NEVER treat cached build as fresh:
    //    - under --no-build (without --allow-stale): refuse!
    currentGit = { gitCommit: 'commit-1111', gitDirty: true };
    assert.throws(
      () =>
        ensureWasmPackage({
          wasmDir: tmpDir,
          explicitWasmDir: true,
          allowAutoBuild: false,
          allowStale: false,
          profile: 'wasm-release',
          noOpt: false,
          repoRoot: tmpDir,
          quiet: true,
          _getGitProvenance: () => currentGit,
          _runWasmPack: mockBuild,
        }),
      /Refusing to reuse stale WASM package.*working tree is dirty/,
    );
    assert.equal(buildCount, 1);

    //    - when auto-build is allowed on dirty tree: ALWAYS rebuild, and still mark buildVerified=false!
    const dirtyRebuilt = ensureWasmPackage({
      wasmDir: tmpDir,
      explicitWasmDir: true,
      allowAutoBuild: true,
      profile: 'wasm-release',
      noOpt: false,
      repoRoot: tmpDir,
      quiet: true,
      _getGitProvenance: () => currentGit,
      _runWasmPack: mockBuild,
    });
    assert.equal(buildCount, 2);
    assert.equal(dirtyRebuilt.rebuilt, true);
    assert.equal(dirtyRebuilt.buildVerified, false);
    assert.ok(dirtyRebuilt.buildNonGatingReasons.some((r) => r.includes('dirty')));

    //    - even a second consecutive run on the same dirty tree MUST rebuild again (never reuse dirty cache).
    const dirtyRebuiltAgain = ensureWasmPackage({
      wasmDir: tmpDir,
      explicitWasmDir: true,
      allowAutoBuild: true,
      profile: 'wasm-release',
      noOpt: false,
      repoRoot: tmpDir,
      quiet: true,
      _getGitProvenance: () => currentGit,
      _runWasmPack: mockBuild,
    });
    assert.equal(buildCount, 3);
    assert.equal(dirtyRebuiltAgain.rebuilt, true);
    assert.equal(dirtyRebuiltAgain.buildVerified, false);

    //    - with --no-build --allow-stale on dirty tree: reuse for diagnostic run, marked stale & NON_GATING.
    const dirtyAllowedStale = ensureWasmPackage({
      wasmDir: tmpDir,
      explicitWasmDir: true,
      allowAutoBuild: false,
      allowStale: true,
      profile: 'wasm-release',
      noOpt: false,
      repoRoot: tmpDir,
      quiet: true,
      _getGitProvenance: () => currentGit,
      _runWasmPack: mockBuild,
    });
    assert.equal(buildCount, 3);
    assert.equal(dirtyAllowedStale.stale, true);
    assert.equal(dirtyAllowedStale.buildVerified, false);

    // 4. Clean commit advances: --no-build refuses; --no-build --allow-stale reports stamp's profile & buildVerified=false.
    currentGit = { gitCommit: 'commit-2222', gitDirty: false };
    const cleanRebuild = ensureWasmPackage({
      wasmDir: tmpDir,
      explicitWasmDir: true,
      allowAutoBuild: true,
      profile: 'wasm-release',
      noOpt: false,
      repoRoot: tmpDir,
      quiet: true,
      _getGitProvenance: () => currentGit,
      _runWasmPack: mockBuild,
    });
    assert.equal(buildCount, 4);
    assert.equal(cleanRebuild.buildVerified, true);

    currentGit = { gitCommit: 'commit-3333', gitDirty: false };
    assert.throws(
      () =>
        ensureWasmPackage({
          wasmDir: tmpDir,
          explicitWasmDir: true,
          allowAutoBuild: false,
          allowStale: false,
          profile: 'wasm-release',
          noOpt: false,
          repoRoot: tmpDir,
          quiet: true,
          _getGitProvenance: () => currentGit,
          _runWasmPack: mockBuild,
        }),
      /Refusing to reuse stale WASM package.*gitCommit mismatch/,
    );
    assert.equal(buildCount, 4);

    const allowedStale = ensureWasmPackage({
      wasmDir: tmpDir,
      explicitWasmDir: true,
      allowAutoBuild: false,
      allowStale: true,
      profile: 'release', // CLI flag differs from stamped 'wasm-release'
      noOpt: false,
      repoRoot: tmpDir,
      quiet: true,
      _getGitProvenance: () => currentGit,
      _runWasmPack: mockBuild,
    });
    assert.equal(buildCount, 4);
    assert.equal(allowedStale.stale, true);
    assert.equal(allowedStale.buildVerified, false);
    assert.equal(allowedStale.profile, 'wasm-release', 'must report stamped profile, never CLI --profile');
    assert.ok(allowedStale.staleReasons.some((r) => r.includes('gitCommit')));
    assert.ok(allowedStale.staleReasons.some((r) => r.includes('profile')));

    // 5. Auto-rebuild on clean commit-3333 restores buildVerified=true.
    const autoRebuilt = ensureWasmPackage({
      wasmDir: tmpDir,
      explicitWasmDir: true,
      allowAutoBuild: true,
      profile: 'wasm-release',
      noOpt: false,
      repoRoot: tmpDir,
      quiet: true,
      _getGitProvenance: () => currentGit,
      _runWasmPack: mockBuild,
    });
    assert.equal(buildCount, 5);
    assert.equal(autoRebuilt.rebuilt, true);
    assert.equal(autoRebuilt.stale, false);
    assert.equal(autoRebuilt.buildVerified, true);
    assert.equal(autoRebuilt.stamp.gitCommit, 'commit-3333');

    // 6. Tampered .wasm binary on disk mismatches stamp.wasmSha256 -> refused with --no-build!
    writeFileSync(join(tmpDir, 'legatum_wasm_bg.wasm'), Buffer.from('tampered-binary', 'utf8'));
    assert.throws(
      () =>
        ensureWasmPackage({
          wasmDir: tmpDir,
          explicitWasmDir: true,
          allowAutoBuild: false,
          allowStale: false,
          profile: 'wasm-release',
          noOpt: false,
          repoRoot: tmpDir,
          quiet: true,
          _getGitProvenance: () => currentGit,
          _runWasmPack: mockBuild,
        }),
      /wasmSha256 mismatch/,
    );

    // 7. Rebuild, then tamper with legatum_wasm.js -> refused with --no-build (entrySha256 mismatch)!
    ensureWasmPackage({
      wasmDir: tmpDir,
      explicitWasmDir: true,
      allowAutoBuild: true,
      profile: 'wasm-release',
      noOpt: false,
      repoRoot: tmpDir,
      quiet: true,
      _getGitProvenance: () => currentGit,
      _runWasmPack: mockBuild,
    });
    writeFileSync(join(tmpDir, 'legatum_wasm.js'), `${readFileSync(join(tmpDir, 'legatum_wasm.js'), 'utf8')}\n// tampered\n`, 'utf8');
    assert.throws(
      () =>
        ensureWasmPackage({
          wasmDir: tmpDir,
          explicitWasmDir: true,
          allowAutoBuild: false,
          allowStale: false,
          profile: 'wasm-release',
          noOpt: false,
          repoRoot: tmpDir,
          quiet: true,
          _getGitProvenance: () => currentGit,
          _runWasmPack: mockBuild,
        }),
      /entrySha256 mismatch/,
    );
  } finally {
    rmSync(tmpDir, { recursive: true, force: true });
  }
});

test('ensureWasmPackage reports profile="unknown", stamp=null, and buildVerified=false for unstamped external --wasm-dir', () => {
  const extDir = makeTempDir('legatum-ext-wasm-');
  try {
    writeMockWasmPkg(extDir, { wasmContent: 'external-prebuilt-binary' });
    let buildCalled = false;

    const pkg = ensureWasmPackage({
      wasmDir: extDir,
      explicitWasmDir: true,
      allowAutoBuild: false,
      profile: 'release', // CLI flag must NOT be reported as the binary's profile!
      noOpt: false,
      repoRoot: extDir,
      quiet: true,
      _getGitProvenance: () => ({ gitCommit: 'abc', gitDirty: false }),
      _runWasmPack: () => {
        buildCalled = true;
      },
    });
    assert.equal(buildCalled, false);
    assert.equal(pkg.profile, 'unknown');
    assert.equal(pkg.noOpt, null);
    assert.equal(pkg.stamp, null);
    assert.equal(pkg.buildVerified, false);
    assert.ok(pkg.buildNonGatingReasons.some((r) => r.includes('unstamped')));
    assert.equal(pkg.wasmSha256, computeFileSha256(join(extDir, 'legatum_wasm_bg.wasm')));
  } finally {
    rmSync(extDir, { recursive: true, force: true });
  }
});

test('ensureWasmPackage rechecks git HEAD and cleanliness after wasm-pack before stamping', () => {
  const { repoDir, headCommit } = makeTempGitRepoWithBench();
  const outDirDirty = makeTempDir('legatum-midbuild-dirty-');
  const outDirHead = makeTempDir('legatum-midbuild-head-');

  try {
    // 1. Untracked file created DURING wasm-pack marks the build dirty and fails verified stamping.
    const midBuildFile = join(repoDir, 'mid_build_untracked.rs');
    const dirtyPkg = ensureWasmPackage({
      wasmDir: outDirDirty,
      explicitWasmDir: true,
      profile: 'wasm-release',
      noOpt: false,
      repoRoot: repoDir,
      quiet: true,
      _runWasmPack: ({ args }) => {
        const outDir = args[args.indexOf('--out-dir') + 1];
        writeMockWasmPkg(outDir, { wasmContent: 'midbuild-dirty' });
        writeFileSync(midBuildFile, '// created while wasm-pack was running\n', 'utf8');
      },
    });
    assert.equal(dirtyPkg.gitDirty, true);
    assert.equal(dirtyPkg.stamp.gitDirty, true);
    assert.equal(dirtyPkg.buildVerified, false);
    assert.ok(dirtyPkg.buildNonGatingReasons.some((r) => r.includes('dirty')));
    const diskStamp = JSON.parse(readFileSync(join(outDirDirty, BUILD_STAMP_FILENAME), 'utf8'));
    assert.equal(diskStamp.gitDirty, true);

    // Even after removing the untracked file, the tainted stamp must NEVER be reused as clean.
    rmSync(midBuildFile, { force: true });
    assert.throws(
      () =>
        ensureWasmPackage({
          wasmDir: outDirDirty,
          explicitWasmDir: true,
          allowAutoBuild: false,
          allowStale: false,
          profile: 'wasm-release',
          noOpt: false,
          repoRoot: repoDir,
          quiet: true,
        }),
      /built from dirty\/unknown tree/,
    );

    // 2. HEAD moving DURING wasm-pack invalidates the build stamp and marks buildVerified=false.
    let newCommit = null;
    const movedHeadPkg = ensureWasmPackage({
      wasmDir: outDirHead,
      explicitWasmDir: true,
      profile: 'wasm-release',
      noOpt: false,
      repoRoot: repoDir,
      quiet: true,
      _runWasmPack: ({ args }) => {
        const outDir = args[args.indexOf('--out-dir') + 1];
        writeMockWasmPkg(outDir, { wasmContent: 'midbuild-head-moved' });
        writeFileSync(join(repoDir, 'committed_mid_build.txt'), 'change\n', 'utf8');
        execFileSync('git', ['add', 'committed_mid_build.txt'], { cwd: repoDir });
        execFileSync(
          'git',
          ['-c', 'user.name=Test', '-c', 'user.email=test@example.com', '-c', 'commit.gpgsign=false', 'commit', '-q', '-m', 'mid-build commit'],
          { cwd: repoDir },
        );
        newCommit = execFileSync('git', ['rev-parse', 'HEAD'], { cwd: repoDir, encoding: 'utf8' }).trim();
      },
    });
    assert.notEqual(newCommit, headCommit);
    assert.equal(movedHeadPkg.gitCommit, newCommit);
    assert.equal(movedHeadPkg.stamp.gitCommit, headCommit);
    assert.equal(movedHeadPkg.stamp.gitDirty, true);
    assert.equal(movedHeadPkg.buildVerified, false);
    assert.ok(movedHeadPkg.buildNonGatingReasons.some((r) => r.includes('does not match HEAD')));
  } finally {
    rmSync(repoDir, { recursive: true, force: true });
    rmSync(outDirDirty, { recursive: true, force: true });
    rmSync(outDirHead, { recursive: true, force: true });
  }
});

test('buildJsonReport and formatSummaryTable emit honest baseline, SHA-256, aliveAiSeats, peakRssMb, and notes', () => {
  const sampleTurns = [
    {
      seed: 7000001,
      turn: 10,
      aiSeatsPlanned: 5,
      singleSeatPlanWallMs: [10, 12, 11, 13, 14],
      singleSeatPlanCpuMs: [9, 11, 10, 12, 13],
      wholeLobbyPlanWallMs: 60,
      wholeLobbyPlanCpuMs: 55,
      stepWallMs: 8,
      stepCpuMs: 7,
      wholeLobbyTotalWallMs: 68,
      wholeLobbyTotalCpuMs: 62,
    },
    {
      seed: 7000001,
      turn: 90,
      aiSeatsPlanned: 4,
      singleSeatPlanWallMs: [40, 45, 50, 55],
      singleSeatPlanCpuMs: [38, 42, 48, 52],
      wholeLobbyPlanWallMs: 190,
      wholeLobbyPlanCpuMs: 180,
      stepWallMs: 20,
      stepCpuMs: 18,
      wholeLobbyTotalWallMs: 210,
      wholeLobbyTotalCpuMs: 198,
    },
    ...Array.from({ length: 20 }, (_, i) => ({
      seed: 7000001,
      turn: 180 + i,
      aiSeatsPlanned: i < 10 ? 4 : 3,
      singleSeatPlanWallMs: [120, 130, 140],
      singleSeatPlanCpuMs: [115, 125, 135],
      wholeLobbyPlanWallMs: 390,
      wholeLobbyPlanCpuMs: 375,
      stepWallMs: 45,
      stepCpuMs: 42,
      wholeLobbyTotalWallMs: 435,
      wholeLobbyTotalCpuMs: 417,
    })),
  ];
  const agg = aggregateTurnRecords(sampleTurns, 2000, { deals: true, difficulty: 'Hard', players: 6, minLateTurns: 20 });
  const fakeSha = 'abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789';
  const report = buildJsonReport({
    config: {
      wasmDir: '/tmp/legatum-wasm-bench-0123456789ab',
      profile: 'wasm-release',
      playersList: [6],
      seeds: 1,
      startSeed: 7000001,
      maxTurns: 250,
      difficulty: 'Hard',
      allAiSeats: false,
      deals: true,
      barbarians: true,
      warmupTurns: 10,
      thresholdMs: 2000,
      minLateTurns: 20,
      strict: false,
    },
    environment: {
      nodeVersion: 'v26.0.0',
      platform: 'darwin',
      arch: 'arm64',
      cpuModel: 'Apple Test',
      cpuCount: 8,
      wasmBytes: 4 * 1024 * 1024,
      wasmSha256: fakeSha,
      wasmEntrySha256: fakeSha,
      wasmProfile: 'wasm-release',
      wasmNoOpt: false,
      buildStamp: {
        gitCommit: '4790467d45000000000000000000000000000000',
        gitDirty: false,
        profile: 'wasm-release',
        noOpt: false,
        wasmSha256: fakeSha,
        entrySha256: fakeSha,
        builtAt: '2026-12-26T00:00:00.000Z',
      },
      wasmStale: false,
      wasmStaleReasons: [],
      buildVerified: true,
      buildNonGatingReasons: [],
    },
    lobbies: [
      {
        players: 6,
        aiSeats: 5,
        seatMode: 'active-stand-in',
        mapSize: { width: 48, height: 32 },
        seeds: [7000001],
        seedSummaries: [
          {
            seed: 7000001,
            turnsPlayed: 250,
            finished: false,
            winner: null,
            finalHash: '12345',
            peakRssMb: 96.4,
          },
        ],
        phases: agg.phases,
        overall: agg.overall,
        gateG4: agg.gateG4,
      },
    ],
  });

  const roundTripped = JSON.parse(JSON.stringify(report));
  assert.equal(roundTripped.schemaVersion, SCHEMA_VERSION);
  assert.equal(roundTripped.profileKind, 'shipped_hard_baseline');
  assert.equal(roundTripped.profileLabel, 'Shipped Normal baseline');
  assert.equal(roundTripped.environment.wasmSha256, fakeSha);
  assert.equal(roundTripped.gateG4.verdict, 'PASS');
  assert.equal(roundTripped.lobbies[0].phases.late.aliveAiSeats.min, 3);
  assert.equal(roundTripped.lobbies[0].phases.late.aliveAiSeats.avg, 3.5);
  assert.equal(roundTripped.lobbies[0].phases.late.aliveAiSeats.max, 4);
  assert.equal(roundTripped.lobbies[0].seedSummaries[0].peakRssMb, 96.4);
  assert.equal('peakWasmMb' in roundTripped.lobbies[0].seedSummaries[0], false);
  assert.ok(roundTripped.notes.some((n) => n.includes('process.cpuUsage()')));
  assert.ok(roundTripped.notes.some((n) => n.includes('Game.save()')));

  const table = formatSummaryTable(roundTripped);
  assert.match(table, /Shipped Normal baseline/);
  assert.match(table, /profileKind=shipped_hard_baseline/);
  assert.match(table, /SearchConfig::live_normal\(\)/);
  assert.match(table, /verified=YES/);
  assert.match(table, new RegExp(`WASM SHA-256: ${fakeSha}`));
  assert.match(table, /AliveAI/);
  assert.match(table, /3\/3\.5\/4/);
  assert.match(table, /peakRss=96\.4MiB/);
  assert.doesNotMatch(table, /peakWasm/);
  assert.match(table, /process\.cpuUsage\(\)/);
  assert.match(table, /Game\.save\(\)/);
  assert.match(table, /G4 WASM Verdict \(6p\): PASS/);
  assert.match(table, /OVERALL G4 WASM VERDICT: PASS/);

  // Unverified/external WASM builds must NOT claim SearchConfig::live_normal() in the summary.
  const unverifiedReport = buildJsonReport({
    config: roundTripped.config,
    environment: { ...roundTripped.environment, buildVerified: false, buildStamp: null },
    lobbies: roundTripped.lobbies,
  });
  const unverifiedTable = formatSummaryTable(unverifiedReport);
  assert.match(unverifiedTable, /default WASM Normal \[unverified build\]/);
  assert.doesNotMatch(unverifiedTable, /SearchConfig::live_normal/);

  // Non-Normal baseline summary must NOT mislabel Very Easy/Easy runs as shipped Normal SearchConfig::live_normal().
  const normalReport = buildJsonReport({
    config: { ...roundTripped.config, difficulty: 'Normal', profileKind: undefined, profileLabel: undefined },
    environment: roundTripped.environment,
    lobbies: roundTripped.lobbies,
  });
  const normalTable = formatSummaryTable(normalReport);
  assert.match(normalTable, /Shipped Easy \(non-gating\)/);
  assert.match(normalTable, /scripted Easy AI/);
  assert.doesNotMatch(normalTable, /SearchConfig::(live_normal|experimental_full)/);
});

test('runSingleGame drives plan_ahead, advisor stand-in, end_turn, peakRssMb, and frees Game', () => {
  let freed = 0;
  let advisorCalls = 0;
  const seenEndTurnArgs = [];

  class MockGame {
    constructor(setupJson) {
      this.setup = JSON.parse(setupJson);
      this.currentTurn = 1;
      this.aiSeats = this.setup.players.filter((p) => !p.is_human).length;
      this.remainingToPlan = this.aiSeats;
    }
    turn() {
      return this.currentTurn;
    }
    hash() {
      return `hash-${this.currentTurn}`;
    }
    view(playerId) {
      return JSON.stringify({
        me: playerId,
        turn: this.currentTurn,
        players: this.setup.players.map((p, idx) => ({
          id: idx,
          alive: idx === 0 ? this.currentTurn < 3 : true,
        })),
      });
    }
    plan_ahead() {
      this.remainingToPlan = Math.max(0, this.remainingToPlan - 1);
      return this.remainingToPlan;
    }
    end_turn(humanOrdersJson) {
      seenEndTurnArgs.push(humanOrdersJson);
      const resolved = this.currentTurn;
      this.currentTurn += 1;
      this.remainingToPlan = this.aiSeats;
      const finished = resolved === 3;
      return JSON.stringify({
        turn: resolved,
        hash: `hash-${resolved}`,
        finished,
        winner: finished ? 2 : null,
      });
    }
    free() {
      freed += 1;
    }
  }

  const mockWasm = {
    Game: MockGame,
    advisor_orders(viewJson) {
      advisorCalls += 1;
      const v = JSON.parse(viewJson);
      return JSON.stringify([{ kind: 'mock', turn: v.turn }]);
    },
  };

  const setup6 = buildGameSetup({ seed: 7000001, players: 6, allAiSeats: false });
  const res6 = runSingleGame(mockWasm, setup6, 10, { timed: true });
  assert.equal(res6.turnsPlayed, 3);
  assert.equal(res6.finished, true);
  assert.equal(res6.winner, 2);
  assert.equal(res6.finalHash, 'hash-3');
  assert.equal(typeof res6.peakRssMb, 'number');
  assert.ok(res6.peakRssMb > 0);
  assert.equal('peakWasmMb' in res6, false);
  assert.equal(freed, 1);
  assert.equal(advisorCalls, 2);
  assert.deepEqual(seenEndTurnArgs, [
    '{"0":[{"kind":"mock","turn":1}]}',
    '{"0":[{"kind":"mock","turn":2}]}',
    '{}',
  ]);
  assert.equal(res6.turnRecords.length, 3);
  for (const rec of res6.turnRecords) {
    assert.equal(rec.aiSeatsPlanned, 5);
  }
});

test('CLI --strict enforces build eligibility (PASS only for verified clean wasm-release; NON_GATING for unstamped/stale/dirty/no-opt/release)', () => {
  const { repoDir, scriptPath, headCommit } = makeTempGitRepoWithBench();
  const pkgVerified = makeTempDir('legatum-cli-verified-');
  const pkgUnstamped = makeTempDir('legatum-cli-unstamped-');
  const pkgStaleCommit = makeTempDir('legatum-cli-stale-');
  const pkgNoOpt = makeTempDir('legatum-cli-noopt-');
  const pkgRelease = makeTempDir('legatum-cli-release-');
  const pkgSlow = makeTempDir('legatum-cli-slow-');
  const jsonDir = makeTempDir('legatum-cli-json-');

  try {
    writeMockWasmPkg(pkgVerified, { wasmContent: 'cli-verified', endTurnDelayMs: 0, finishOnTurn: 200 });
    writeStampForMockPkg(pkgVerified, { gitCommit: headCommit, gitDirty: false, profile: 'wasm-release', noOpt: false });

    writeMockWasmPkg(pkgUnstamped, { wasmContent: 'cli-unstamped', endTurnDelayMs: 0, finishOnTurn: 200 });

    writeMockWasmPkg(pkgStaleCommit, { wasmContent: 'cli-stale', endTurnDelayMs: 0, finishOnTurn: 200 });
    writeStampForMockPkg(pkgStaleCommit, {
      gitCommit: '0000000000000000000000000000000000000000',
      gitDirty: false,
      profile: 'wasm-release',
      noOpt: false,
    });

    writeMockWasmPkg(pkgNoOpt, { wasmContent: 'cli-noopt', endTurnDelayMs: 0, finishOnTurn: 200 });
    writeStampForMockPkg(pkgNoOpt, { gitCommit: headCommit, gitDirty: false, profile: 'wasm-release', noOpt: true });

    writeMockWasmPkg(pkgRelease, { wasmContent: 'cli-release', endTurnDelayMs: 0, finishOnTurn: 200 });
    writeStampForMockPkg(pkgRelease, { gitCommit: headCommit, gitDirty: false, profile: 'release', noOpt: false });

    writeMockWasmPkg(pkgSlow, { wasmContent: 'cli-slow', endTurnDelayMs: 3, finishOnTurn: 5 });
    writeStampForMockPkg(pkgSlow, { gitCommit: headCommit, gitDirty: false, profile: 'wasm-release', noOpt: false });

    // 1. Properly stamped, matching-commit, clean, optimized wasm-release mock -> PASS (exit 0)!
    const passJsonPath = join(jsonDir, 'pass.json');
    const passRes = runBenchCli(scriptPath, {
      wasmDir: pkgVerified,
      extraArgs: ['--json-out', passJsonPath],
    });
    assert.equal(passRes.status, 0, passRes.stderr);
    assert.match(passRes.stdout, /verified=YES/);
    assert.match(passRes.stdout, /G4 WASM Verdict \(6p\): PASS/);
    assert.match(passRes.stdout, /OVERALL G4 WASM VERDICT: PASS/);
    const passJson = JSON.parse(readFileSync(passJsonPath, 'utf8'));
    assert.equal(passJson.environment.buildVerified, true);
    assert.equal(passJson.gateG4.verdict, 'PASS');
    assert.equal(passJson.gateG4.buildVerified, true);
    assert.equal(passJson.lobbies[0].gateG4.verdict, 'PASS');

    // 2. Unstamped mock (profile=unknown) -> NON_GATING (exit 3), NEVER PASS!
    const unstampedJsonPath = join(jsonDir, 'unstamped.json');
    const unstampedRes = runBenchCli(scriptPath, {
      wasmDir: pkgUnstamped,
      extraArgs: ['--json-out', unstampedJsonPath],
    });
    assert.equal(unstampedRes.status, 3, unstampedRes.stderr);
    assert.match(unstampedRes.stdout, /profile=unknown/);
    assert.match(unstampedRes.stdout, /verified=NO \(NON_GATING\)/);
    assert.match(unstampedRes.stdout, /G4 WASM Verdict \(6p\): NON_GATING/);
    assert.match(unstampedRes.stdout, /OVERALL G4 WASM VERDICT: NON_GATING/);
    const unstampedJson = JSON.parse(readFileSync(unstampedJsonPath, 'utf8'));
    assert.equal(unstampedJson.environment.buildVerified, false);
    assert.equal(unstampedJson.gateG4.verdict, 'NON_GATING');
    assert.equal(unstampedJson.gateG4.buildVerified, false);
    assert.equal(unstampedJson.lobbies[0].gateG4.verdict, 'NON_GATING');

    // 3. Mismatched commit with --no-build --allow-stale -> NON_GATING (exit 3), NEVER PASS!
    const staleJsonPath = join(jsonDir, 'stale.json');
    const staleRes = runBenchCli(scriptPath, {
      wasmDir: pkgStaleCommit,
      extraArgs: ['--allow-stale', '--json-out', staleJsonPath],
    });
    assert.equal(staleRes.status, 3, staleRes.stderr);
    assert.match(staleRes.stdout, /OVERALL G4 WASM VERDICT: NON_GATING/);
    const staleJson = JSON.parse(readFileSync(staleJsonPath, 'utf8'));
    assert.equal(staleJson.environment.wasmStale, true);
    assert.equal(staleJson.environment.buildVerified, false);
    assert.equal(staleJson.gateG4.verdict, 'NON_GATING');
    assert.equal(staleJson.lobbies[0].gateG4.verdict, 'NON_GATING');

    // 4. --no-opt stamped build -> NON_GATING (exit 3), NEVER PASS!
    const noOptRes = runBenchCli(scriptPath, {
      wasmDir: pkgNoOpt,
      extraArgs: ['--no-opt'],
    });
    assert.equal(noOptRes.status, 3, noOptRes.stderr);
    assert.match(noOptRes.stdout, /OVERALL G4 WASM VERDICT: NON_GATING/);
    assert.match(noOptRes.stdout, /--no-opt/);

    // 5. --profile release stamped build -> NON_GATING (exit 3), NEVER PASS!
    const releaseRes = runBenchCli(scriptPath, {
      wasmDir: pkgRelease,
      extraArgs: ['--profile', 'release'],
    });
    assert.equal(releaseRes.status, 3, releaseRes.stderr);
    assert.match(releaseRes.stdout, /OVERALL G4 WASM VERDICT: NON_GATING/);
    assert.match(releaseRes.stdout, /profile is release/);

    // 6. Off-spec --no-deals on verified build -> NON_GATING (exit 3).
    const nonGatingRes = runBenchCli(scriptPath, {
      wasmDir: pkgVerified,
      extraArgs: ['--no-deals'],
    });
    assert.equal(nonGatingRes.status, 3, nonGatingRes.stderr);
    assert.match(nonGatingRes.stdout, /OVERALL G4 WASM VERDICT: NON_GATING/);

    // 7. On-spec verified build with max-turns=100 (missing Late) -> INCOMPLETE (exit 2).
    const incompleteRes = runBenchCli(scriptPath, {
      wasmDir: pkgVerified,
      maxTurns: 100,
    });
    assert.equal(incompleteRes.status, 2, incompleteRes.stderr);
    assert.match(incompleteRes.stdout, /OVERALL G4 WASM VERDICT: INCOMPLETE/);

    // 8. FAIL -> exit 1 (Early exceeds threshold-ms=1 even though Mid/Late have 0 samples -> FAIL beats INCOMPLETE).
    const failRes = runBenchCli(scriptPath, {
      wasmDir: pkgSlow,
      maxTurns: 5,
      extraArgs: ['--threshold-ms', '1'],
    });
    assert.equal(failRes.status, 1, failRes.stderr);
    assert.match(failRes.stdout, /OVERALL G4 WASM VERDICT: FAIL/);

    // 9. Without --strict, FAIL still exits 0.
    const nonStrictFail = runBenchCli(scriptPath, {
      wasmDir: pkgSlow,
      maxTurns: 5,
      strict: false,
      extraArgs: ['--threshold-ms', '1'],
    });
    assert.equal(nonStrictFail.status, 0, nonStrictFail.stderr);

    // 10. Unsafe seed / range overflow is rejected BEFORE building or running games (exit 2).
    const unsafeSeedRes = runBenchCli(scriptPath, {
      wasmDir: pkgVerified,
      seeds: 3,
      maxTurns: 160,
      extraArgs: ['--start-seed', '9007199254740993'],
    });
    assert.equal(unsafeSeedRes.status, 2);
    assert.match(unsafeSeedRes.stderr, /safe integer/);

    const overflowRangeRes = runBenchCli(scriptPath, {
      wasmDir: pkgVerified,
      seeds: 3,
      maxTurns: 160,
      extraArgs: ['--start-seed', '9007199254740990'],
    });
    assert.equal(overflowRangeRes.status, 2);
    assert.match(overflowRangeRes.stderr, /MAX_SAFE_INTEGER/);

    // 11. Dirty working tree (even an untracked Rust file, including under status.showUntrackedFiles=no):
    //     - --no-build refuses reuse of previously verified package;
    //     - --no-build --allow-stale runs diagnostically and reports NON_GATING (exit 3).
    writeFileSync(join(repoDir, 'untracked_module.rs'), '// dirty untracked file\n', 'utf8');
    for (const envOverride of [undefined, { ...process.env, ...HIDE_UNTRACKED_GIT_ENV }]) {
      const dirtyRefused = runBenchCli(scriptPath, {
        wasmDir: pkgVerified,
        env: envOverride,
      });
      assert.equal(dirtyRefused.status, 2);
      assert.match(dirtyRefused.stderr, /working tree is dirty/);

      const dirtyAllowedStale = runBenchCli(scriptPath, {
        wasmDir: pkgVerified,
        extraArgs: ['--allow-stale'],
        env: envOverride,
      });
      assert.equal(dirtyAllowedStale.status, 3, dirtyAllowedStale.stderr);
      assert.match(dirtyAllowedStale.stdout, /OVERALL G4 WASM VERDICT: NON_GATING/);
      assert.match(dirtyAllowedStale.stdout, /working tree is dirty/);
    }
  } finally {
    rmSync(repoDir, { recursive: true, force: true });
    rmSync(pkgVerified, { recursive: true, force: true });
    rmSync(pkgUnstamped, { recursive: true, force: true });
    rmSync(pkgStaleCommit, { recursive: true, force: true });
    rmSync(pkgNoOpt, { recursive: true, force: true });
    rmSync(pkgRelease, { recursive: true, force: true });
    rmSync(pkgSlow, { recursive: true, force: true });
    rmSync(jsonDir, { recursive: true, force: true });
  }
});

test('runSingleGame and CLI --search-spec apply challenger before T1, keep G4 PASS eligible, and reject invalid specs with exit 2', () => {
  let freed = 0;
  const callLog = [];

  class ChallengerMockGame {
    constructor(setupJson) {
      this.setup = JSON.parse(setupJson);
      this.currentTurn = 1;
      this.aiSeats = this.setup.players.filter((p) => !p.is_human).length;
      this.remainingToPlan = this.aiSeats;
    }
    set_hard_search_spec(spec) {
      callLog.push(`set_hard_search_spec:${spec}@T${this.currentTurn}`);
      if (spec.includes('bogus')) {
        throw new Error(`unknown search option '${spec}'`);
      }
      return 'k0h20d4-jtd2-vf-wp';
    }
    turn() {
      return this.currentTurn;
    }
    hash() {
      return `hash-${this.currentTurn}`;
    }
    view(playerId) {
      callLog.push(`view:${playerId}@T${this.currentTurn}`);
      return JSON.stringify({
        me: playerId,
        turn: this.currentTurn,
        players: this.setup.players.map((p, idx) => ({ id: idx, alive: true })),
      });
    }
    plan_ahead() {
      callLog.push(`plan_ahead@T${this.currentTurn}`);
      this.remainingToPlan = Math.max(0, this.remainingToPlan - 1);
      return this.remainingToPlan;
    }
    end_turn() {
      const resolved = this.currentTurn;
      this.currentTurn += 1;
      this.remainingToPlan = this.aiSeats;
      return JSON.stringify({ turn: resolved, hash: `hash-${resolved}`, finished: true, winner: 1 });
    }
    free() {
      freed += 1;
    }
  }

  const mockWasm = {
    Game: ChallengerMockGame,
    advisor_orders() {
      callLog.push('advisor_orders');
      return '[]';
    },
  };
  const setup6 = buildGameSetup({ seed: 7000001, players: 6, allAiSeats: false });
  const res = runSingleGame(mockWasm, setup6, 5, {
    timed: true,
    searchSpec: 'k=0,jt,jtd=2,vf,wp',
  });
  assert.equal(res.searchSpec, 'k=0,jt,jtd=2,vf,wp');
  assert.equal(res.searchSpecLabel, 'k0h20d4-jtd2-vf-wp');
  assert.equal(callLog[0], 'set_hard_search_spec:k=0,jt,jtd=2,vf,wp@T1');
  assert.ok(callLog.includes('advisor_orders'), 'stand-in seat 0 still uses advisor_orders');
  assert.equal(freed, 1);

  // Invalid spec frees Game and throws a clear error.
  assert.throws(
    () => runSingleGame(mockWasm, setup6, 5, { timed: true, searchSpec: 'bogus=1' }),
    /invalid --search-spec "bogus=1"/,
  );
  assert.equal(freed, 2, 'Game must still be freed on invalid --search-spec');

  // Missing set_hard_search_spec method on older WASM frees Game and throws clearly.
  let oldFreed = 0;
  class OldMockGame {
    hash() {
      return 'h';
    }
    free() {
      oldFreed += 1;
    }
  }
  assert.throws(
    () =>
      runSingleGame({ Game: OldMockGame, advisor_orders: () => '[]' }, setup6, 5, {
        timed: true,
        searchSpec: 'k=0,jt,jtd=2,vf,wp',
      }),
    /does not export set_hard_search_spec/,
  );
  assert.equal(oldFreed, 1);

  // CLI end-to-end: valid --search-spec on verified build -> PASS (exit 0) with live_search_challenger metadata;
  // invalid --search-spec -> exit 2 with clear error.
  const { repoDir, scriptPath, headCommit } = makeTempGitRepoWithBench();
  const pkgVerified = makeTempDir('legatum-cli-challenger-');
  const jsonDir = makeTempDir('legatum-cli-challenger-json-');
  try {
    writeMockWasmPkg(pkgVerified, { wasmContent: 'cli-challenger', endTurnDelayMs: 0, finishOnTurn: 200 });
    writeStampForMockPkg(pkgVerified, {
      gitCommit: headCommit,
      gitDirty: false,
      profile: 'wasm-release',
      noOpt: false,
    });

    const spec = 'k=0,jt,jtd=2,vf,wp';
    const jsonPath = join(jsonDir, 'challenger.json');
    const okRes = runBenchCli(scriptPath, {
      wasmDir: pkgVerified,
      extraArgs: ['--search-spec', spec, '--json-out', jsonPath],
    });
    assert.equal(okRes.status, 0, okRes.stderr);
    assert.match(okRes.stdout, /Normal search challenger \(k=0,jt,jtd=2,vf,wp\)/);
    assert.match(okRes.stdout, /profileKind=live_search_challenger/);
    assert.match(okRes.stdout, /G4 WASM Verdict \(6p\): PASS/);
    assert.match(okRes.stdout, /OVERALL G4 WASM VERDICT: PASS/);
    const report = JSON.parse(readFileSync(jsonPath, 'utf8'));
    assert.equal(report.profileKind, 'live_search_challenger');
    assert.equal(report.profileLabel, `Normal search challenger (${spec})`);
    assert.equal(report.searchSpec, spec);
    assert.equal(report.searchSpecLabel, `mock-label(${spec})`);
    assert.equal(report.config.searchSpec, spec);
    assert.equal(report.gateG4.verdict, 'PASS');

    const badRes = runBenchCli(scriptPath, {
      wasmDir: pkgVerified,
      extraArgs: ['--search-spec', 'bogus=1'],
    });
    assert.equal(badRes.status, 2);
    assert.match(badRes.stderr, /invalid --search-spec "bogus=1"/);

    const emptyRes = runBenchCli(scriptPath, {
      wasmDir: pkgVerified,
      extraArgs: ['--search-spec', ''],
    });
    assert.equal(emptyRes.status, 2);
    assert.match(emptyRes.stderr, /non-empty search spec/);
  } finally {
    rmSync(repoDir, { recursive: true, force: true });
    rmSync(pkgVerified, { recursive: true, force: true });
    rmSync(jsonDir, { recursive: true, force: true });
  }
});
