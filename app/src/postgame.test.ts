import { describe, expect, it } from 'vitest';
import { GROWTH_METRICS, drawnLength, eraAt, eraBands, growthMetrics, postGame, timelineByEra } from './postgame';
import type { Chronicle, EmpireHistory, GameHistory, PlayerPublic, PlayerView } from './types';

const empire = (vp: number[], extra: Partial<EmpireHistory> = {}): EmpireHistory => ({
  vp, cities: vp.map(() => 2), population: vp.map(() => 5), science: vp.map(() => 3), gold: vp.map(() => 50), army: vp.map((_, i) => 10 + i), techs: vp.map(() => 4), ...extra,
});

function view(history: GameHistory, over: Partial<PlayerView> = {}): PlayerView {
  const players = [
    { id: 0, name: 'Player 1', faction: 'Switzerland', team: 0, alive: true, era: 3 },
    { id: 1, name: 'AI 2', faction: 'Mongols', team: 1, alive: true, era: 3 },
    { id: 2, name: 'AI 3', faction: 'Sparta', team: 2, alive: false, era: 2 },
  ] as PlayerPublic[];
  return {
    me: 0, team: 0, players, winner: 0, finished: true, history,
    standings: players.map((p) => ({ team: p.team, members: [p.id], vp: 0, target: 10 })),
    ...over,
  } as unknown as PlayerView;
}

const chronicle: Chronicle[] = [
  { kind: 'Founded', turn: 1, player: 0, city: 'Bern' },
  { kind: 'Founded', turn: 1, player: 1, city: 'Karakorum' },
  { kind: 'War', turn: 3, a: 1, b: 2, by: 1 },
  { kind: 'Era', turn: 3, player: 0, era: 2, first: true },
  { kind: 'Captured', turn: 4, by: 1, from: 2, city: 'Sparta' },
  { kind: 'Eliminated', turn: 4, player: 2 },
  { kind: 'War', turn: 5, a: 0, b: 1, by: 1 },
  { kind: 'Won', turn: 6, team: 0, reason: 'Player 1 held 10 of 10 VP for 10 turns' },
];

const history: GameHistory = {
  first_turn: 1,
  empires: [
    empire([0, 1, 2, 4, 8, 10], { era: [1, 1, 2, 2, 3, 3] }),
    empire([0, 1, 2, 3, 3, 4], { era: [1, 1, 1, 2, 2, 3] }),
    empire([0, 0, 1, 1, 0, 0], { era: [1, 1, 1, 2, 2, 2], cities: [1, 1, 1, 1, 0, 0] }),
  ],
  chronicle,
};

describe('postGame', () => {
  it('calls an ordered burn Razed and does not count it as a second conquest', () => {
    const h = structuredClone(history);
    h.chronicle!.push({ kind: 'Razed', turn: 5, by: 1, from: 2, city: 'Sparta', ordered: true });
    const report = postGame(view(h))!;
    expect(report.stats.find((e) => e.empire.id === 1)).toMatchObject({ captured: 1, lost: 0 });
    expect(report.stats.find((e) => e.empire.id === 2)).toMatchObject({ captured: 0, lost: 1 });
    expect(report.timeline.some((e) => e.text === 'The Mongols razed Sparta')).toBe(true);
  });
  it('is null without a recorded history', () => {
    expect(postGame(view({ first_turn: 1, empires: [] }))).toBeNull();
    expect(postGame({ ...view(history), history: undefined })).toBeNull();
  });

  it('ranks a score game by final score on every tab, and draws no VP target', () => {
    const v = view(history, { winner: 1 });
    const score = [300, 900, 0];
    v.players = v.players.map((p, i) => ({ ...p, alive: true, score: [['Cities', 1, score[i]]] })) as PlayerPublic[];
    v.players.push({ ...v.players[0], id: 3, team: 3, faction: 'Rome', score: [['Cities', 5, 500]] } as PlayerPublic);
    v.history = { ...history, empires: [...history.empires, empire([0, 0, 0, 0, 0, 0])], chronicle: [{ kind: 'Won', turn: 6, team: 1, reason: 'AI 2 has the highest score (900) at the turn limit' }] };
    const pg = postGame(v)!;
    // Rome (500, no VP) outranks Switzerland (300, 10 VP).
    expect(pg.stats.map((r) => [r.empire.id, r.score])).toEqual([[1, 900], [3, 500], [0, 300], [2, 0]]);
    expect(pg).toMatchObject({ scored: true, decidedOnScore: true, target: null });
    expect(postGame(view(history))).toMatchObject({ scored: false, target: 10 });
  });

  it('reads from the win itself whether the score decided a score game, and breaks a tie on VP by population', () => {
    const win = (reason: string) => {
      const v = view({ ...history, chronicle: [{ kind: 'Won', turn: 6, team: 0, reason }], empires: [empire([1, 2]), empire([1, 1], { population: [5, 6] }), empire([1, 1], { population: [5, 9] })] });
      v.players = v.players.map((p) => ({ ...p, alive: true, score: [['Cities', 1, 300]] })) as PlayerPublic[];
      return postGame(v)!;
    };
    expect(win('Player 1 has the highest score (300) at the turn limit')).toMatchObject({ decidedOnScore: true, target: null });
    expect(win('Player 1 held 10 of 10 VP for 10 turns')).toMatchObject({ scored: true, decidedOnScore: false, target: 10 });
    expect(win("Player 1 holds the last capital: every rival's capital has fallen").decidedOnScore).toBe(false);
    expect(win('Player 1 has the highest score (300) at the turn limit').empires.map((e) => e.id)).toEqual([0, 2, 1]);
  });

  it('orders empires winner first, then by final VP, and names the viewer You', () => {
    const pg = postGame(view(history))!;
    expect(pg.empires.map((e) => e.id)).toEqual([0, 1, 2]);
    expect(pg.empires[0]).toMatchObject({ label: 'You', mine: true, winner: true });
    expect(pg.empires[1].label).toBe('Mongols');
    expect(pg.firstTurn).toBe(1);
    expect(pg.lastTurn).toBe(6);
    expect(pg.target).toBe(10);
    expect(pg.partial).toBe(false);
  });

  it('ends a fallen empire\'s line at the turn it fell', () => {
    const pg = postGame(view(history))!;
    expect(pg.empires.find((e) => e.id === 2)?.fell).toBe(4);
    expect(drawnLength(pg, history, 2)).toBe(4);
    expect(drawnLength(pg, history, 0)).toBe(6);
  });

  it('starts each era band at the first empire to enter it', () => {
    expect(eraBands(history, chronicle)).toEqual([
      { era: 2, name: 'Classical', turn: 3, by: 0 },
      { era: 3, name: expect.any(String), turn: 5, by: 0 },
    ]);
    // Backfilled history has no era series: the chronicle's Era entries stand in.
    const noEras = { ...history, empires: history.empires.map((e) => ({ ...e, era: undefined })) };
    expect(eraBands(noEras, chronicle)).toEqual([{ era: 2, name: 'Classical', turn: 3, by: 0 }]);
    expect(eraAt(eraBands(history, chronicle), 2)).toBe(1);
    expect(eraAt(eraBands(history, chronicle), 4)).toBe(2);
  });

  it('words the timeline in the viewer\'s terms and flags turning points', () => {
    const pg = postGame(view(history))!;
    const text = pg.timeline.map((t) => t.text);
    expect(text).toContain('You founded Bern');
    expect(text).toContain('The Mongols captured Sparta from Sparta');
    expect(text).toContain('Sparta was eliminated');
    expect(text).toContain('The Mongols declared war on you');
    expect(text).toContain('You entered the Classical era first');
    expect(text.at(-1)).toBe('You won by holding the 10 VP target for 10 turns');
    const war = pg.timeline.find((t) => t.text === 'The Mongols declared war on you')!;
    expect(war).toMatchObject({ tone: 'against', yours: true });
    expect(pg.timeline.find((t) => t.kind === 'Eliminated')).toMatchObject({ major: true, yours: false });
    expect(pg.timeline.find((t) => t.text === 'The Mongols founded Karakorum')).toMatchObject({ major: false, yours: false });
  });

  it.each([
    ['AI 2 held 21 of 10 VP for 10 turns', 'The Mongols won by holding the 10 VP target for 10 turns'],
    ['AI 2 is the last team standing', 'The Mongols won as the last team standing'],
    ["AI 2 holds the last capital: every rival's capital has fallen", 'The Mongols won by holding the last capital'],
    ['AI 2 has the most VP (8) at the turn limit', 'The Mongols won with the most VP (8) at the turn limit'],
    ['AI 2 won another way', 'The Mongols won'],
  ])('records the victory without a second name for %s', (reason, text) => {
    const pg = postGame(view({ ...history, chronicle: [{ kind: 'Won', turn: 6, team: 1, reason }] }, { winner: 1 }))!;
    expect(pg.timeline[0]).toMatchObject({ text, tone: 'against' });
  });

  it('draws no target over single empires when a team is more than one', () => {
    const v = view(history);
    v.standings = [{ team: 0, members: [0, 1], vp: 14, target: 20 }, { team: 2, members: [2], vp: 0, target: 20 }] as PlayerView['standings'];
    expect(postGame(v)!.target).toBeNull();
  });
  it('says what an Age card was worth, and calls a city yours only when it was', () => {
    const v = view({ ...history, chronicle: [
      { kind: 'Objective', turn: 5, player: 1, era: 8, objective: 'Tribute: pay 1,900 Gold' },
      { kind: 'Razed', turn: 5, by: 1, from: 2, city: 'Sparta' },
      { kind: 'Razed', turn: 5, by: 1, from: 0, city: 'Bern' },
    ] });
    v.players = v.players.map((p) => (p.id === 2 ? { ...p, team: 0 } : p));
    expect(postGame(v)!.timeline.map((t) => [t.text, t.tone])).toEqual([
      ['The Mongols scored the Modern Age with Tribute (+2 VP)', 'neutral'],
      ['The Mongols sacked Sparta, a city of Sparta', 'against'],
      ['The Mongols sacked Bern, one of your cities', 'against'],
    ]);
  });
  it('names a people with "the", and a team as its empires', () => {
    const v = view({ ...history, chronicle: [
      { kind: 'Captured', turn: 4, by: 0, from: 1, city: 'Karakorum' },
      { kind: 'Peace', turn: 5, a: 0, b: 1 },
      { kind: 'HoldStarted', turn: 5, team: 1 },
    ] });
    expect(postGame(v)!.timeline.map((t) => t.text)).toEqual([
      'You captured Karakorum from the Mongols',
      'You made peace with the Mongols',
      'The Mongols reached the VP target and started holding it',
    ]);
    v.players = v.players.map((p) => (p.id === 2 ? { ...p, team: 1 } : p));
    expect(postGame(v)!.timeline.at(-1)!.text).toBe('The Mongols and Sparta reached the VP target and started holding it');
  });
  it('keeps the two sides of a peace or an undeclared war apart', () => {
    const v = view({ ...history, chronicle: [
      { kind: 'Peace', turn: 5, a: 1, b: 4 },
      { kind: 'War', turn: 6, a: 1, b: 4 },
      { kind: 'War', turn: 6, a: 1, b: 0 },
    ] });
    v.players = [...v.players.map((p) => (p.id === 2 ? { ...p, team: 1 } : p)),
      { id: 3, name: 'AI 4', faction: 'Rome', team: 4, alive: true, era: 3 }, { id: 4, name: 'AI 5', faction: 'Athens', team: 0, alive: true, era: 3 }] as PlayerPublic[];
    expect(postGame(v)!.timeline.map((t) => t.text)).toEqual([
      'The Mongols and Sparta made peace with Rome',
      'The Mongols and Sparta went to war with Rome',
      'The Mongols and Sparta went to war with your team',
    ]);
  });
  it('keeps the draw in the timeline', () => {
    const pg = postGame(view({ ...history, chronicle: [{ kind: 'Drawn', turn: 6 }] }, { winner: null }))!;
    expect(pg.timeline[0]).toMatchObject({ text: 'The game ended in a draw', tone: 'neutral' });
  });

  it('puts wars and captures on the VP chart\'s lanes', () => {
    const pg = postGame(view(history))!;
    expect(pg.markers.map((m) => [m.lane, m.turn])).toEqual([['war', 3], ['capture', 4], ['war', 5]]);
    expect(pg.markers[0]).toMatchObject({ who: 1, mine: false });
    // The timeline's own words, after the turn.
    expect(pg.markers.map((m) => m.text)).toEqual(['Turn 3: The Mongols declared war on Sparta', 'Turn 4: The Mongols captured Sparta from Sparta', 'Turn 5: The Mongols declared war on you']);
  });

  it('offers Production and Territory only when the record kept them', () => {
    expect(growthMetrics(history)).not.toContain('production');
    expect(growthMetrics(history)).not.toContain('territory');
    expect(postGame(view(history))!.stats.every((r) => r.production === 0)).toBe(true);
    const kept: GameHistory = { ...history, empires: history.empires.map((e) => ({ ...e, production: e.vp.map(() => 4), territory: e.vp.map(() => 9) })) };
    expect(growthMetrics(kept)).toEqual(GROWTH_METRICS);
    expect(postGame(view(kept))!.stats.find((r) => r.empire.id === 0)!.production).toBe(4 * history.empires[0].vp.length);
  });

  it('sums the statistics from the record', () => {
    const pg = postGame(view(history))!;
    const you = pg.stats.find((r) => r.empire.id === 0)!;
    expect(you).toMatchObject({ vp: 10, peakVp: 10, cities: 2, science: 18, peakArmy: 15, founded: 1, captured: 0, wars: 1 });
    const mongols = pg.stats.find((r) => r.empire.id === 1)!;
    expect(mongols).toMatchObject({ captured: 1, wars: 2 });
    expect(pg.stats.find((r) => r.empire.id === 2)).toMatchObject({ lost: 1 });
  });

  it('groups the timeline by era with each era\'s turns', () => {
    const pg = postGame(view(history))!;
    const groups = timelineByEra(pg, pg.timeline);
    expect(groups.map((g) => [g.era, g.from, g.to])).toEqual([[1, 1, 2], [2, 3, 4], [3, 5, 6]]);
  });

  it('marks a record that starts mid-game', () => {
    const pg = postGame(view({ ...history, first_turn: 40 }))!;
    expect(pg.partial).toBe(true);
    expect(pg.lastTurn).toBe(45);
  });

  it('uses empire names instead of You across empires, timeline, and markers in neutral observer mode', () => {
    const pg = postGame(view(history), { neutral: true })!;
    expect(pg.neutral).toBe(true);
    expect(pg.empires.map((e) => e.label)).toEqual(['Switzerland', 'Mongols', 'Sparta']);
    expect(pg.empires.every((e) => !e.mine)).toBe(true);
    const text = pg.timeline.map((t) => t.text);
    expect(text).toContain('Switzerland founded Bern');
    expect(text).toContain('The Mongols declared war on Switzerland');
    expect(text).toContain('Switzerland entered the Classical era first');
    expect(text.at(-1)).toBe('Switzerland won by holding the 10 VP target for 10 turns');
    expect(pg.timeline.every((t) => !t.yours && t.tone === 'neutral')).toBe(true);
    expect(pg.markers.every((m) => !m.mine)).toBe(true);
  });
});
