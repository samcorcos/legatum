import assert from 'node:assert/strict';
import test from 'node:test';

import {
  DEFAULT_G4_THRESHOLD_MS,
  FACTIONS,
  SCHEMA_VERSION,
  aggregateG4Verdicts,
  aggregateTurnRecords,
  buildGameSetup,
  buildJsonReport,
  defaultMapDimensions,
  evaluateG4Gate,
  formatSummaryTable,
  nearestRankPercentile,
  parseArgs,
  phaseForTurn,
  runSingleGame,
  summarizeSamples,
} from './wasm_latency_bench.mjs';

test('nearestRankPercentile uses exact nearest-rank indexing', () => {
  assert.equal(nearestRankPercentile([], 95), null);
  assert.equal(nearestRankPercentile([42], 50), 42);
  assert.equal(nearestRankPercentile([42], 95), 42);
  assert.equal(nearestRankPercentile([42], 99), 42);

  // 1..100: ceil(0.50*100)=50 -> 50; ceil(0.95*100)=95 -> 95; ceil(0.99*100)=99 -> 99.
  const hundred = Array.from({ length: 100 }, (_, i) => i + 1);
  assert.equal(nearestRankPercentile(hundred, 50), 50);
  assert.equal(nearestRankPercentile(hundred, 95), 95);
  assert.equal(nearestRankPercentile(hundred, 99), 99);

  // 10 items: ceil(0.50*10)=5 -> 50; ceil(0.95*10)=10 -> 100; ceil(0.99*10)=10 -> 100.
  const ten = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
  assert.equal(nearestRankPercentile(ten, 50), 50);
  assert.equal(nearestRankPercentile(ten, 95), 100);
  assert.equal(nearestRankPercentile(ten, 99), 100);

  // 20 items: ceil(0.95*20)=19 -> 19th element.
  const twenty = Array.from({ length: 20 }, (_, i) => (i + 1) * 5);
  assert.equal(nearestRankPercentile(twenty, 95), 95);
  assert.equal(nearestRankPercentile(twenty, 99), 100);

  assert.throws(() => nearestRankPercentile([1, 2], 0), RangeError);
  assert.throws(() => nearestRankPercentile([1, 2], 101), RangeError);
});

test('summarizeSamples handles unsorted input, empty input, and invalid values', () => {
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

test('evaluateG4Gate enforces PASS, FAIL, and INCOMPLETE semantics', () => {
  // PASS: all three phases have samples and p95 <= 2000 (including exact boundary 2000.0).
  const pass = evaluateG4Gate(
    {
      early: { count: 60, p95: 120.5 },
      mid: { count: 80, p95: 850.0 },
      late: { count: 110, p95: 2000.0 },
    },
    DEFAULT_G4_THRESHOLD_MS,
  );
  assert.equal(pass.verdict, 'PASS');
  assert.deepEqual(pass.missingPhases, []);
  assert.deepEqual(pass.failingPhases, []);
  assert.equal(pass.worstP95Ms, 2000.0);

  // FAIL: all three phases have samples, but Late exceeds 2000 ms.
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

  // INCOMPLETE: missing Late samples even when Early & Mid pass.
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

  // INCOMPLETE takes precedence if any phase has 0 samples (per Gate G4 definition).
  const incompleteDespiteMidOver = evaluateG4Gate(
    {
      early: { count: 60, p95: 100 },
      mid: { count: 80, p95: 2500 },
      late: { count: 0, p95: null },
    },
    DEFAULT_G4_THRESHOLD_MS,
  );
  assert.equal(incompleteDespiteMidOver.verdict, 'INCOMPLETE');
  assert.deepEqual(incompleteDespiteMidOver.missingPhases, ['late']);
  assert.deepEqual(incompleteDespiteMidOver.failingPhases, ['mid']);
});

test('aggregateG4Verdicts combines multi-lobby verdicts conservatively', () => {
  assert.equal(aggregateG4Verdicts([]).verdict, 'INCOMPLETE');
  assert.equal(
    aggregateG4Verdicts([
      { players: 6, verdict: 'PASS', worstP95Ms: 800, missingPhases: [], failingPhases: [] },
      { players: 8, verdict: 'PASS', worstP95Ms: 1450, missingPhases: [], failingPhases: [] },
    ]).verdict,
    'PASS',
  );
  assert.equal(
    aggregateG4Verdicts([
      { players: 6, verdict: 'PASS', worstP95Ms: 800, missingPhases: [], failingPhases: [] },
      { players: 8, verdict: 'INCOMPLETE', worstP95Ms: 400, missingPhases: ['late'], failingPhases: [] },
    ]).verdict,
    'INCOMPLETE',
  );
  assert.equal(
    aggregateG4Verdicts([
      { players: 6, verdict: 'INCOMPLETE', worstP95Ms: 400, missingPhases: ['late'], failingPhases: [] },
      { players: 8, verdict: 'FAIL', worstP95Ms: 2500, missingPhases: [], failingPhases: ['late'] },
    ]).verdict,
    'FAIL',
  );
});

test('aggregateTurnRecords buckets Early/Mid/Late/Overall and computes G4 correctly', () => {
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
    mkTurn(1, [10, 20, 30], 5), // early total = 65
    mkTurn(60, [20, 20, 20], 10), // early total = 70
    mkTurn(61, [100, 120, 130], 20), // mid total = 370
    mkTurn(140, [150, 150, 150], 30), // mid total = 480
    mkTurn(141, [300, 350, 400], 50), // late total = 1100
    mkTurn(250, [500, 500, 500], 100), // late total = 1600
    mkTurn(255, [10, 10, 10], 5), // beyond T250 -> overall only
  ];

  const agg = aggregateTurnRecords(records, 2000);
  assert.equal(agg.phases.early.turns, 2);
  assert.equal(agg.phases.early.seatPlans, 6);
  assert.equal(agg.phases.early.wholeLobbyTotal.wall.max, 70);
  assert.equal(agg.phases.mid.turns, 2);
  assert.equal(agg.phases.mid.wholeLobbyTotal.wall.p95, 480);
  assert.equal(agg.phases.late.turns, 2);
  assert.equal(agg.phases.late.wholeLobbyTotal.wall.p95, 1600);
  assert.equal(agg.overall.turns, 7);
  assert.equal(agg.overall.seatPlans, 21);
  assert.equal(agg.gateG4.verdict, 'PASS');
  assert.equal(agg.gateG4.worstP95Ms, 1600);

  // Tighter threshold triggers FAIL on Late.
  const aggFail = aggregateTurnRecords(records, 1500);
  assert.equal(aggFail.gateG4.verdict, 'FAIL');
  assert.deepEqual(aggFail.gateG4.failingPhases, ['late']);

  // Without Late turns -> INCOMPLETE.
  const aggIncomplete = aggregateTurnRecords(records.slice(0, 4), 2000);
  assert.equal(aggIncomplete.gateG4.verdict, 'INCOMPLETE');
  assert.deepEqual(aggIncomplete.gateG4.missingPhases, ['late']);
});

test('buildGameSetup creates live-matching deterministic setups', () => {
  assert.deepEqual(defaultMapDimensions(4), { width: 40, height: 26 });
  assert.deepEqual(defaultMapDimensions(6), { width: 48, height: 32 });
  assert.deepEqual(defaultMapDimensions(8), { width: 48, height: 32 });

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

  const s8AllAi = buildGameSetup({ seed: 7000001, players: 8, allAiSeats: true, deals: false });
  assert.equal(s8AllAi.deals, false);
  assert.equal(s8AllAi.players.length, 8);
  assert.equal(s8AllAi.players.filter((p) => !p.is_human).length, 8);
});

test('parseArgs parses defaults and overrides cleanly', () => {
  const defaults = parseArgs([]);
  assert.deepEqual(defaults.playersList, [6]);
  assert.equal(defaults.maxTurns, 250);
  assert.equal(defaults.seeds, 3);
  assert.equal(defaults.startSeed, 7000001);
  assert.equal(defaults.deals, true);
  assert.equal(defaults.allAiSeats, false);
  assert.equal(defaults.thresholdMs, 2000);

  const custom = parseArgs([
    '--players', '6,8',
    '--seeds=2',
    '--max-turns', '150',
    '--start-seed', '8000001',
    '--all-ai-seats',
    '--no-deals',
    '--warmup-turns', '0',
    '--json-out', '/tmp/out.json',
    '--profile', 'wasm-release',
  ]);
  assert.deepEqual(custom.playersList, [6, 8]);
  assert.equal(custom.seeds, 2);
  assert.equal(custom.maxTurns, 150);
  assert.equal(custom.startSeed, 8000001);
  assert.equal(custom.allAiSeats, true);
  assert.equal(custom.deals, false);
  assert.equal(custom.warmupTurns, 0);
  assert.equal(custom.jsonOut, '/tmp/out.json');
  assert.equal(custom.profile, 'wasm-release');

  assert.throws(() => parseArgs(['--unknown-flag']));
  assert.throws(() => parseArgs(['--players', '1']));
  assert.throws(() => parseArgs(['--profile', 'bogus']));
});

test('buildJsonReport and formatSummaryTable emit valid schema and readable output', () => {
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
      aiSeatsPlanned: 5,
      singleSeatPlanWallMs: [40, 45, 50, 55, 60],
      singleSeatPlanCpuMs: [38, 42, 48, 52, 57],
      wholeLobbyPlanWallMs: 250,
      wholeLobbyPlanCpuMs: 237,
      stepWallMs: 20,
      stepCpuMs: 18,
      wholeLobbyTotalWallMs: 270,
      wholeLobbyTotalCpuMs: 255,
    },
    {
      seed: 7000001,
      turn: 200,
      aiSeatsPlanned: 5,
      singleSeatPlanWallMs: [120, 130, 140, 150, 160],
      singleSeatPlanCpuMs: [115, 125, 135, 145, 155],
      wholeLobbyPlanWallMs: 700,
      wholeLobbyPlanCpuMs: 675,
      stepWallMs: 45,
      stepCpuMs: 42,
      wholeLobbyTotalWallMs: 745,
      wholeLobbyTotalCpuMs: 717,
    },
  ];
  const agg = aggregateTurnRecords(sampleTurns, 2000);
  const report = buildJsonReport({
    config: {
      wasmDir: '/tmp/legatum-wasm-bench-pkg',
      profile: 'release',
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
    },
    environment: {
      nodeVersion: 'v26.0.0',
      platform: 'darwin',
      arch: 'arm64',
      cpuModel: 'Apple Test',
      cpuCount: 8,
      wasmBytes: 4 * 1024 * 1024,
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
            peakWasmMb: 32.5,
          },
        ],
        phases: agg.phases,
        overall: agg.overall,
        gateG4: agg.gateG4,
      },
    ],
  });

  // JSON round-trip and required schema keys.
  const roundTripped = JSON.parse(JSON.stringify(report));
  assert.equal(roundTripped.schemaVersion, SCHEMA_VERSION);
  assert.equal(typeof roundTripped.generatedAt, 'string');
  assert.equal(roundTripped.gateG4.verdict, 'PASS');
  assert.equal(roundTripped.gateG4.worstP95Ms, 745);
  assert.equal(roundTripped.lobbies.length, 1);
  assert.equal(roundTripped.lobbies[0].gateG4.verdict, 'PASS');
  assert.equal(roundTripped.lobbies[0].phases.late.wholeLobbyTotal.wall.p95, 745);
  assert.equal(roundTripped.lobbies[0].phases.late.wholeLobbyTotal.cpu.p95, 717);

  const table = formatSummaryTable(roundTripped);
  assert.match(table, /Real WASM Whole-Lobby Latency Benchmark/);
  assert.match(table, /6p Lobby/);
  assert.match(table, /Early \(T1-T60\)/);
  assert.match(table, /Mid \(T61-T140\)/);
  assert.match(table, /Late \(T141-T250\)/);
  assert.match(table, /G4 WASM Verdict \(6p\): PASS/);
  assert.match(table, /OVERALL G4 WASM VERDICT: PASS/);
});

test('runSingleGame drives plan_ahead, advisor stand-in, end_turn, and frees Game', () => {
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
      // Simulate human seat 0 dying on turn 3.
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
    __wasm: { memory: { buffer: new ArrayBuffer(16 * 1024 * 1024) } },
  };

  // Active stand-in mode (6p -> 5 AI seats + 1 human stand-in).
  const setup6 = buildGameSetup({ seed: 7000001, players: 6, allAiSeats: false });
  const res6 = runSingleGame(mockWasm, setup6, 10, { timed: true });
  assert.equal(res6.turnsPlayed, 3);
  assert.equal(res6.finished, true);
  assert.equal(res6.winner, 2);
  assert.equal(res6.finalHash, 'hash-3');
  assert.equal(res6.peakWasmMb, 16);
  assert.equal(freed, 1);
  assert.equal(advisorCalls, 2, 'advisor called on turns 1-2, skipped on turn 3 after death');
  assert.deepEqual(seenEndTurnArgs, [
    '{"0":[{"kind":"mock","turn":1}]}',
    '{"0":[{"kind":"mock","turn":2}]}',
    '{}',
  ]);
  assert.equal(res6.turnRecords.length, 3);
  for (const rec of res6.turnRecords) {
    assert.equal(rec.aiSeatsPlanned, 5);
    assert.equal(rec.singleSeatPlanWallMs.length, 5);
    assert.equal(rec.singleSeatPlanCpuMs.length, 5);
    assert.ok(
      Math.abs(rec.wholeLobbyTotalWallMs - (rec.wholeLobbyPlanWallMs + rec.stepWallMs)) < 1e-9,
    );
    assert.ok(
      Math.abs(rec.wholeLobbyTotalCpuMs - (rec.wholeLobbyPlanCpuMs + rec.stepCpuMs)) < 1e-9,
    );
  }

  // All-AI mode (4p -> 4 AI seats, empty string to end_turn, advisor not called).
  seenEndTurnArgs.length = 0;
  const setup4 = buildGameSetup({ seed: 7000002, players: 4, allAiSeats: true });
  const res4 = runSingleGame(mockWasm, setup4, 2, { timed: true });
  assert.equal(res4.turnsPlayed, 2);
  assert.equal(res4.finished, false);
  assert.equal(freed, 2);
  assert.equal(advisorCalls, 2);
  assert.deepEqual(seenEndTurnArgs, ['', '']);
  assert.equal(res4.turnRecords[0].aiSeatsPlanned, 4);
});
