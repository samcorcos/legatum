import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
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
  SCHEMA_VERSION,
  aggregateG4Verdicts,
  aggregateTurnRecords,
  buildGameSetup,
  buildJsonReport,
  computeFileSha256,
  defaultMapDimensions,
  defaultWasmDir,
  ensureWasmPackage,
  evaluateG4Gate,
  exitCodeForVerdict,
  formatSummaryTable,
  nearestRankPercentile,
  parseArgs,
  phaseForTurn,
  profileMetadataForDifficulty,
  runSingleGame,
  summarizeDistribution,
  summarizeSamples,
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

test('defaultWasmDir is deterministic and worktree-specific', () => {
  const dirA = defaultWasmDir('/tmp/worktree-alpha');
  const dirB = defaultWasmDir('/tmp/worktree-beta');
  assert.match(dirA, /^\/tmp\/legatum-wasm-bench-[0-9a-f]{12}$/);
  assert.match(dirB, /^\/tmp\/legatum-wasm-bench-[0-9a-f]{12}$/);
  assert.notEqual(dirA, dirB);
  assert.equal(dirA, defaultWasmDir('/tmp/worktree-alpha'));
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

  // NON_GATING: off-spec runs (deals=false, difficulty!=Hard, players<6, thresholdMs!=2000, late.turns<minLateTurns).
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
    profileLabel: 'Shipped Hard baseline',
  });
  assert.deepEqual(profileMetadataForDifficulty('Normal'), {
    profileKind: 'shipped_normal',
    profileLabel: 'Shipped Normal (non-gating)',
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
});

test('parseArgs defaults profile to wasm-release and parses new flags cleanly', () => {
  assert.equal(DEFAULT_PROFILE, 'wasm-release');
  const defaults = parseArgs([]);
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

  const custom = parseArgs([
    '--wasm-dir', '/tmp/custom-wasm',
    '--no-build',
    '--allow-stale',
    '--players', '6,8',
    '--seeds=2',
    '--max-turns', '150',
    '--start-seed', '8000001',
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
  assert.equal(custom.allAiSeats, true);
  assert.equal(custom.deals, false);
  assert.equal(custom.warmupTurns, 0);
  assert.equal(custom.minLateTurns, 30);
  assert.equal(custom.strict, true);
  assert.equal(custom.jsonOut, '/tmp/out.json');
  assert.equal(custom.profile, 'release');

  assert.throws(() => parseArgs(['--unknown-flag']));
  assert.throws(() => parseArgs(['--players', '1']));
  assert.throws(() => parseArgs(['--profile', 'bogus']));
  assert.throws(() => parseArgs(['--min-late-turns', '0']));
});

test('validateBuildStamp detects commit, dirty, profile, noOpt, and wasmSha256 mismatches', () => {
  const base = {
    gitCommit: 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
    gitDirty: false,
    dirtyDiffSha256: null,
    profile: 'wasm-release',
    noOpt: false,
    wasmSha256: '1111111111111111111111111111111111111111111111111111111111111111',
  };
  assert.deepEqual(validateBuildStamp(base, base), { ok: true, mismatches: [] });

  const badCommit = validateBuildStamp({ ...base, gitCommit: 'bbbb' }, base);
  assert.equal(badCommit.ok, false);
  assert.ok(badCommit.mismatches.some((m) => m.includes('gitCommit')));

  const badDirty = validateBuildStamp({ ...base, gitDirty: true }, base);
  assert.equal(badDirty.ok, false);
  assert.ok(badDirty.mismatches.some((m) => m.includes('gitDirty')));

  const badProfile = validateBuildStamp({ ...base, profile: 'release' }, base);
  assert.equal(badProfile.ok, false);
  assert.ok(badProfile.mismatches.some((m) => m.includes('profile')));

  const badNoOpt = validateBuildStamp({ ...base, noOpt: true }, base);
  assert.equal(badNoOpt.ok, false);
  assert.ok(badNoOpt.mismatches.some((m) => m.includes('noOpt')));

  const badSha = validateBuildStamp({ ...base, wasmSha256: 'deadbeef' }, base);
  assert.equal(badSha.ok, false);
  assert.ok(badSha.mismatches.some((m) => m.includes('wasmSha256')));
});

test('ensureWasmPackage writes .build-stamp.json, auto-rebuilds when stale, and enforces --no-build / --allow-stale', () => {
  const tmpDir = makeTempDir();
  try {
    let buildCount = 0;
    let currentGit = { gitCommit: 'commit-1111', gitDirty: false, dirtyDiffSha256: null };
    let buildWasmBytes = 'wasm-v1';

    const mockBuild = ({ args }) => {
      buildCount += 1;
      const outIdx = args.indexOf('--out-dir');
      const outDir = args[outIdx + 1];
      writeMockWasmPkg(outDir, { wasmContent: `${buildWasmBytes}-${buildCount}` });
    };

    // 1. Fresh build creates package and writes .build-stamp.json with exact wasmSha256.
    const first = ensureWasmPackage({
      wasmDir: tmpDir,
      explicitWasmDir: false,
      profile: 'wasm-release',
      noOpt: false,
      repoRoot: tmpDir,
      quiet: true,
      _getGitProvenance: () => currentGit,
      _runWasmPack: mockBuild,
    });
    assert.equal(buildCount, 1);
    assert.equal(first.rebuilt, true);
    assert.equal(first.profile, 'wasm-release');
    assert.equal(first.stale, false);
    assert.equal(first.wasmSha256, computeFileSha256(join(tmpDir, 'legatum_wasm_bg.wasm')));
    const stampOnDisk = JSON.parse(readFileSync(join(tmpDir, BUILD_STAMP_FILENAME), 'utf8'));
    assert.equal(stampOnDisk.gitCommit, 'commit-1111');
    assert.equal(stampOnDisk.gitDirty, false);
    assert.equal(stampOnDisk.profile, 'wasm-release');
    assert.equal(stampOnDisk.noOpt, false);
    assert.equal(stampOnDisk.wasmSha256, first.wasmSha256);
    assert.equal(typeof stampOnDisk.builtAt, 'string');

    // 2. Reusing with matching git/profile/sha256 does NOT rebuild.
    const reused = ensureWasmPackage({
      wasmDir: tmpDir,
      explicitWasmDir: false,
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
    assert.equal(reused.profile, 'wasm-release');

    // 3. When gitCommit advances and --no-build is set (without --allow-stale), refuse with clear error.
    currentGit = { gitCommit: 'commit-2222', gitDirty: false, dirtyDiffSha256: null };
    assert.throws(
      () =>
        ensureWasmPackage({
          wasmDir: tmpDir,
          explicitWasmDir: false,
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
    assert.equal(buildCount, 1);

    // 4. With --no-build --allow-stale and a different CLI --profile, succeed but report the STAMP's profile (not CLI flag).
    const allowedStale = ensureWasmPackage({
      wasmDir: tmpDir,
      explicitWasmDir: false,
      allowAutoBuild: false,
      allowStale: true,
      profile: 'release', // CLI flag differs from stamped 'wasm-release'
      noOpt: false,
      repoRoot: tmpDir,
      quiet: true,
      _getGitProvenance: () => currentGit,
      _runWasmPack: mockBuild,
    });
    assert.equal(buildCount, 1);
    assert.equal(allowedStale.stale, true);
    assert.equal(allowedStale.profile, 'wasm-release', 'must report stamped profile, never CLI --profile');
    assert.ok(allowedStale.staleReasons.some((r) => r.includes('gitCommit')));
    assert.ok(allowedStale.staleReasons.some((r) => r.includes('profile')));

    // 5. When building is allowed and stamp is stale, automatically rebuild!
    const autoRebuilt = ensureWasmPackage({
      wasmDir: tmpDir,
      explicitWasmDir: false,
      allowAutoBuild: true,
      profile: 'wasm-release',
      noOpt: false,
      repoRoot: tmpDir,
      quiet: true,
      _getGitProvenance: () => currentGit,
      _runWasmPack: mockBuild,
    });
    assert.equal(buildCount, 2);
    assert.equal(autoRebuilt.rebuilt, true);
    assert.equal(autoRebuilt.stale, false);
    assert.equal(autoRebuilt.stamp.gitCommit, 'commit-2222');
    assert.notEqual(autoRebuilt.wasmSha256, first.wasmSha256);

    // 6. Tampered .wasm binary on disk mismatches stamp.wasmSha256 -> refused with --no-build!
    writeFileSync(join(tmpDir, 'legatum_wasm_bg.wasm'), Buffer.from('tampered-binary', 'utf8'));
    assert.throws(
      () =>
        ensureWasmPackage({
          wasmDir: tmpDir,
          explicitWasmDir: false,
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
  } finally {
    rmSync(tmpDir, { recursive: true, force: true });
  }
});

test('ensureWasmPackage reports profile="unknown" and stamp=null for unstamped external --wasm-dir', () => {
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
      _getGitProvenance: () => ({ gitCommit: 'abc', gitDirty: false, dirtyDiffSha256: null }),
      _runWasmPack: () => {
        buildCalled = true;
      },
    });
    assert.equal(buildCalled, false);
    assert.equal(pkg.profile, 'unknown');
    assert.equal(pkg.noOpt, null);
    assert.equal(pkg.stamp, null);
    assert.equal(pkg.wasmSha256, computeFileSha256(join(extDir, 'legatum_wasm_bg.wasm')));
  } finally {
    rmSync(extDir, { recursive: true, force: true });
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
      wasmProfile: 'wasm-release',
      wasmNoOpt: false,
      buildStamp: {
        gitCommit: '4790467d45000000000000000000000000000000',
        gitDirty: false,
        profile: 'wasm-release',
        noOpt: false,
        wasmSha256: fakeSha,
        builtAt: '2026-12-26T00:00:00.000Z',
      },
      wasmStale: false,
      wasmStaleReasons: [],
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
  assert.equal(roundTripped.profileLabel, 'Shipped Hard baseline');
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
  assert.match(table, /Shipped Hard baseline/);
  assert.match(table, /profileKind=shipped_hard_baseline/);
  assert.match(table, new RegExp(`WASM SHA-256: ${fakeSha}`));
  assert.match(table, /AliveAI/);
  assert.match(table, /3\/3\.5\/4/);
  assert.match(table, /peakRss=96\.4MiB/);
  assert.doesNotMatch(table, /peakWasm/);
  assert.match(table, /process\.cpuUsage\(\)/);
  assert.match(table, /Game\.save\(\)/);
  assert.match(table, /G4 WASM Verdict \(6p\): PASS/);
  assert.match(table, /OVERALL G4 WASM VERDICT: PASS/);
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

test('CLI --strict exits 0 on PASS, 1 on FAIL, 2 on INCOMPLETE, and 3 on NON_GATING', () => {
  const pkgFast = makeTempDir('legatum-cli-fast-');
  const pkgSlow = makeTempDir('legatum-cli-slow-');
  try {
    writeMockWasmPkg(pkgFast, { wasmContent: 'cli-fast', endTurnDelayMs: 0, finishOnTurn: 200 });
    writeMockWasmPkg(pkgSlow, { wasmContent: 'cli-slow', endTurnDelayMs: 3, finishOnTurn: 5 });

    // PASS -> exit 0 (on-spec 6p, deals ON, Hard, 2000ms, >= 20 late turns).
    const passRes = spawnSync(
      process.execPath,
      [
        BENCH_SCRIPT,
        '--wasm-dir', pkgFast,
        '--no-build',
        '--players', '6',
        '--seeds', '1',
        '--max-turns', '170',
        '--warmup-turns', '0',
        '--strict',
        '--quiet',
      ],
      { encoding: 'utf8' },
    );
    assert.equal(passRes.status, 0, passRes.stderr);
    assert.match(passRes.stdout, /OVERALL G4 WASM VERDICT: PASS/);
    assert.match(passRes.stdout, /profile=unknown/);

    // NON_GATING -> exit 3 (off-spec --no-deals, even though latency is tiny).
    const nonGatingRes = spawnSync(
      process.execPath,
      [
        BENCH_SCRIPT,
        '--wasm-dir', pkgFast,
        '--no-build',
        '--players', '6',
        '--seeds', '1',
        '--max-turns', '170',
        '--no-deals',
        '--warmup-turns', '0',
        '--strict',
        '--quiet',
      ],
      { encoding: 'utf8' },
    );
    assert.equal(nonGatingRes.status, 3, nonGatingRes.stderr);
    assert.match(nonGatingRes.stdout, /OVERALL G4 WASM VERDICT: NON_GATING/);

    // INCOMPLETE -> exit 2 (on-spec 6p, max-turns=100 so Late has 0 samples).
    const incompleteRes = spawnSync(
      process.execPath,
      [
        BENCH_SCRIPT,
        '--wasm-dir', pkgFast,
        '--no-build',
        '--players', '6',
        '--seeds', '1',
        '--max-turns', '100',
        '--warmup-turns', '0',
        '--strict',
        '--quiet',
      ],
      { encoding: 'utf8' },
    );
    assert.equal(incompleteRes.status, 2, incompleteRes.stderr);
    assert.match(incompleteRes.stdout, /OVERALL G4 WASM VERDICT: INCOMPLETE/);

    // FAIL -> exit 1 (Early exceeds threshold-ms=1 even though Mid/Late have 0 samples -> FAIL beats INCOMPLETE).
    const failRes = spawnSync(
      process.execPath,
      [
        BENCH_SCRIPT,
        '--wasm-dir', pkgSlow,
        '--no-build',
        '--players', '6',
        '--seeds', '1',
        '--max-turns', '5',
        '--threshold-ms', '1',
        '--warmup-turns', '0',
        '--strict',
        '--quiet',
      ],
      { encoding: 'utf8' },
    );
    assert.equal(failRes.status, 1, failRes.stderr);
    assert.match(failRes.stdout, /OVERALL G4 WASM VERDICT: FAIL/);

    // Without --strict, FAIL still exits 0.
    const nonStrictFail = spawnSync(
      process.execPath,
      [
        BENCH_SCRIPT,
        '--wasm-dir', pkgSlow,
        '--no-build',
        '--players', '6',
        '--seeds', '1',
        '--max-turns', '5',
        '--threshold-ms', '1',
        '--warmup-turns', '0',
        '--quiet',
      ],
      { encoding: 'utf8' },
    );
    assert.equal(nonStrictFail.status, 0, nonStrictFail.stderr);
  } finally {
    rmSync(pkgFast, { recursive: true, force: true });
    rmSync(pkgSlow, { recursive: true, force: true });
  }
});
