import { beforeAll, describe, expect, it } from 'vitest';
import { contextFromViews, victoryNearLine, type HoldCard } from './format';
import { FixtureClient } from './test/fixtureEngine';
import { empireTitle, headNameIfMet } from './empires';
import { upperFirst } from './plural';
import { withThe } from './resources';
import type { DiplomaticAction, PlayerView } from './types';
import { allianceCost, andList, atWarLine, COALITION_LEAD, coalitionLine, coalitionTarget, declareBlockedLine, declareWithAlliesHint, joinButtonLabel, nearestRival, pactAgainst, pactAgainstYouLine, pactBetrayal, pactBreakdown, pactLaunchLine, pactLine, pactRule, PACT_AGAINST_YOU_RULE, PACT_UNKNOWN_LEADER, PACT_UNKNOWN_MEMBER, pactTwoNote, rivalLine, rivalWin, waiverNote } from './rivalWin';
import { allianceOfferLines } from './warPlate';
import { meetEveryone } from './test/meetEveryone';

let view: PlayerView;
beforeAll(async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  view = meetEveryone(client.view(0));
});

const at = (team: number, vp: number, fought = true): PlayerView => ({ ...view, standings: view.standings.map((s) => (s.team === team ? { ...s, vp, target: 10, fought } : s)) });

describe('rivalWin', () => {
  it('says once that War cannot be declared', () => {
    const inside = "You can't declare War on the Celts inside your Alliance: leave it first";
    expect(declareBlockedLine('the Celts', inside)).toBe(inside);
    expect(declareBlockedLine('the Celts', 'Already at War')).toBe('You cannot declare War on the Celts now: Already at War');
  });

  it('never names a close rival you have not met, unless you are at War with it', () => {
    const v = at(1, 8);
    const hidden = { ...v, diplomacy: { ...v.diplomacy, met: v.diplomacy.met!.filter((t) => t !== 1), relations: v.diplomacy.relations.filter((r) => r.state !== 'War') } };
    expect(rivalLine(hidden, rivalWin(hidden, 1)!)).toBe('An unknown empire is 2 VP from winning.');
  });

  it('says how far a rival is from winning and nothing for your own team', () => {
    const v = at(1, 8);
    expect(rivalWin(v, v.team)).toBeNull();
    const r = rivalWin(v, 1)!;
    expect(r).toMatchObject({ team: 1, vp: 8, target: 10, left: 2 });
    expect(rivalLine(v, r)).toMatch(/ are 2 VP from winning\.$/);
    expect(rivalLine(at(1, 10), rivalWin(at(1, 10), 1)!)).toMatch(/ have 10 VP and are holding it\.$/);
    // Past its target, the line names the VP it has, not the target.
    expect(rivalLine(at(1, 12), rivalWin(at(1, 12), 1)!)).toMatch(/ have 12 VP and are holding it\.$/);
  });

  it('never says a rival that has not fought is winning or holding', () => {
    for (const vp of [8, 10]) {
      const v = at(1, vp, false);
      expect(rivalLine(v, rivalWin(v, 1)!)).toMatch(new RegExp(` have ${vp} VP\\. They can’t win yet: they have not fought a rival\\.$`));
      const hidden = { ...v, diplomacy: { ...v.diplomacy, met: v.diplomacy.met!.filter((t) => t !== 1), relations: v.diplomacy.relations.filter((r) => r.state !== 'War') } };
      expect(rivalLine(hidden, rivalWin(hidden, 1)!)).toBe(`An unknown empire has ${vp} VP. It can’t win yet: it has not fought a rival.`);
    }
  });

  it('says which empire when another team plays the same people', () => {
    const v = at(1, 10);
    const rival = v.players.find((p) => p.team === 1)!, other = v.players.find((p) => p.team === 2)!;
    const twins = { ...v, players: v.players.map((p) => (p === other ? { ...p, faction: rival.faction } : p)) };
    expect(joinButtonLabel(v, 1, [], [])).not.toContain('·');
    expect(joinButtonLabel(twins, 1, [], [])).toBe(`${joinButtonLabel(v, 1, [], [])} · ${rival.name}`);
    expect(rivalLine(twins, rivalWin(twins, 1)!)).toContain(` · ${rival.name} have 10 VP and are holding it.`);
    expect(victoryNearLine({ team: 1, vp: 8, target: 10 } as HoldCard, contextFromViews(null, twins)).text).toMatch(new RegExp(`^${upperFirst(withThe(empireTitle(twins, 1)))} (is|are) 2 VP from victory`));
  });

  it('says "the" before a people, and keeps the plural verb for a team of two', () => {
    const v = structuredClone(at(1, 8));
    const [lead, mate, ...rest] = v.players.filter((p) => p.team !== v.team);
    v.players.forEach((p) => { p.faction = 'Athens'; });
    lead.faction = 'Mongols'; lead.team = 1;
    for (const p of [mate, ...rest]) p.team = 99;
    const near = { team: 1, vp: 8, target: 10 } as HoldCard;
    expect(victoryNearLine(near, contextFromViews(null, v)).text).toBe('The Mongols are 2 VP from victory: 8 of 10');
    mate.faction = 'Rome'; mate.team = 1;
    expect(victoryNearLine(near, contextFromViews(null, v)).text).toMatch(/^(The Mongols and Rome|Rome and the Mongols) are 2 VP from victory: 8 of 10$/);
  });

  it('names who is at war with them, you first, and omits the line when nobody is', () => {
    const v = structuredClone(at(1, 8));
    v.diplomacy.relations = v.diplomacy.relations.filter((r) => r.a !== 1 && r.b !== 1);
    expect(atWarLine(v, rivalWin(v, 1)!)).toBeNull();
    const rel = (a: number, b: number) => ({ ...view.diplomacy.relations[0], a, b, state: 'War' as const });
    v.diplomacy.relations.push(rel(1, 2), rel(0, 1));
    expect(atWarLine(v, rivalWin(v, 1)!)).toMatch(/^At War with them: you, the /);
  });

  it('offers War only when it is legal and hides it when already at War', () => {
    const v = at(1, 8);
    const r = rivalWin(v, 1)!;
    expect(r.declare === null || 'action' in r.declare || 'blocked' in r.declare).toBe(true);
    const warring = structuredClone(v);
    warring.diplomacy.relations = warring.diplomacy.relations.map((x) => ((x.a === 0 && x.b === 1) || (x.a === 1 && x.b === 0) ? { ...x, state: 'War' as const } : x));
    expect(rivalWin(warring, 1)!.declare).toBeNull();
  });

  it('offers an Alliance to its enemies, but not to one whose own offer to you waits', () => {
    const v = structuredClone(at(1, 8));
    v.diplomacy.relations = [{ ...view.diplomacy.relations[0]!, a: 1, b: 2, state: 'War' }];
    v.diplomacy.actions = [{ order: { type: 'ProposeTreaty', to: 2, kind: 'Alliance' }, effective_turn: 3, cost: 0, blocked_reason: null }];
    v.diplomacy.proposals = [];
    expect(rivalWin(v, 1)!.offers.map((o) => o.team)).toEqual([2]);
    v.diplomacy.proposals = [{ id: 1, from: 2, to: 0, proposer: 2, kind: 'Alliance', created_turn: 1, respond_by: 3, relation_version: 0 }];
    expect(rivalWin(v, 1)!.offers).toEqual([]);
  });

  it('prices an Alliance against them, and says when its upkeep is waived', () => {
    const offer: DiplomaticAction = { order: { type: 'ProposeTreaty', to: 2, kind: 'Alliance' }, effective_turn: 3, cost: 60, upkeep: 3, blocked_reason: null };
    expect(allianceCost(offer, view)).toBe('60 Gold now and 3 Gold a turn');
    const waived = (partner: number): PlayerView => ({ ...view, diplomacy: { ...view.diplomacy, upkeep_waivers: [[partner, 1]] } });
    expect(allianceCost(offer, waived(2))).toBe(`60 Gold now and 3 Gold a turn (none for now: one of you is at War with ${headNameIfMet(view, 1)})`);
    // Another partner's waiver says nothing about this one.
    expect(allianceCost(offer, waived(3))).toBe('60 Gold now and 3 Gold a turn');
    // The Inca use no Gold, so no upkeep is due now or later.
    const inca: PlayerView = { ...view, players: view.players.map((p) => (p.id === view.me ? { ...p, faction: 'Inca' } : p)),
      diplomacy: { ...view.diplomacy, upkeep_waivers: [[2, 1], [3, 1]] } };
    const free = { ...offer, cost: 0 };
    expect(allianceCost(free, inca)).toBe('');
    expect(waiverNote(inca, [{ team: 2, action: free }, { team: 3, action: free }])).toBeNull();
    expect(waiverNote({ ...inca, players: view.players }, [{ team: 2, action: free }, { team: 3, action: free }])).toMatch(/Later, each Alliance costs 3 Gold a turn\.$/);
    // One waived offer gets the note too, so its line never reads "Costs 3 Gold a turn (none for now: ...)".
    expect(waiverNote(waived(2), [{ team: 2, action: free }])).toBe(`No upkeep for now: one of you is at War with ${headNameIfMet(view, 1)}. Later, the Alliance costs 3 Gold a turn.`);
    expect(allianceCost(free, waived(2), false)).toBe('');
    // One War waives both, but their prices differ: no shared note in either order, and each offer states its own.
    const [four, two] = [4, 2].map((upkeep, i) => ({ team: 2 + i, action: { ...free, order: { type: 'ProposeTreaty' as const, to: 2 + i, kind: 'Alliance' as const }, upkeep } }));
    const both: PlayerView = { ...view, diplomacy: { ...view.diplomacy, upkeep_waivers: [[2, 1], [3, 1]] } };
    for (const offers of [[four!, two!], [two!, four!]]) {
      expect(waiverNote(both, offers)).toBeNull();
      expect(offers.map((o) => /costs (\d+) Gold/.exec(waiverNote(both, [o])!)![1])).toEqual(offers.map((o) => String(o.action.upkeep)));
      const plate = allianceOfferLines({ ...both, diplomacy: { ...both.diplomacy, actions: offers.map((o) => o.action) } }, offers.map((o) => o.team));
      expect(plate.waiver).toBeNull();
      expect(plate.offers.map((o) => o.cost.split(' (')[0])).toEqual(offers.map((o) => `${o.action.upkeep} Gold a turn`));
    }
    // The engine names no enemy you have not met: the offer is still free, by "an unknown empire".
    const unnamed: PlayerView = { ...view, diplomacy: { ...view.diplomacy, upkeep_waivers: [[2, null], [3, null]] } };
    expect(allianceCost(offer, unnamed)).toBe('60 Gold now and 3 Gold a turn (none for now: one of you is at War with an unknown empire)');
    expect(waiverNote(unnamed, [{ team: 2, action: free }])).toBe('No upkeep for now: one of you is at War with an unknown empire. Later, the Alliance costs 3 Gold a turn.');
    // Two unnamed enemies may be two empires: no line for both, and each offer says its own.
    const apart = [2, 3].map((team) => ({ team, action: { ...free, order: { type: 'ProposeTreaty' as const, to: team, kind: 'Alliance' as const } } }));
    expect(waiverNote(unnamed, apart)).toBeNull();
    const each = allianceOfferLines({ ...unnamed, diplomacy: { ...unnamed.diplomacy, actions: apart.map((o) => o.action) } }, [2, 3]);
    expect(each.waiver).toBeNull();
    expect(each.offers.map((o) => o.cost)).toEqual([2, 3].map(() => '3 Gold a turn (none for now: one of you is at War with an unknown empire)'));
    // No waiver, or only some offers waived: no note, and each offer keeps its own price.
    expect(waiverNote(view, [{ team: 2, action: free }])).toBeNull();
    expect(waiverNote(waived(2), [{ team: 2, action: free }, { team: 3, action: free }])).toBeNull();
  });

  it('lists empires with a comma before "and" when one of them is a team of two', () => {
    expect(andList(['the Celts'])).toBe('the Celts');
    expect(andList(['the Celts', 'the Mongols'])).toBe('the Celts and the Mongols');
    expect(andList(['the Celts', 'the Mongols', 'the Swiss'])).toBe('the Celts, the Mongols and the Swiss');
    expect(andList(['the Swiss and the Indians', 'the Celts'])).toBe('the Swiss and the Indians, and the Celts');
    expect(andList(['the Celts', 'the Swiss and the Indians', 'the Mongols'])).toBe('the Celts, the Swiss and the Indians, and the Mongols');
  });

  it("says what the strip's Declare War button does in short sentences, never a chain of ands (#2131)", () => {
    expect(declareWithAlliesHint('the Romans', ['the Celts'], false)).toBe('Declare War on the Romans and offer an Alliance to the Celts.');
    expect(declareWithAlliesHint('the Romans', ['the Swiss and the Indians', 'the Celts'], true))
      .toBe('Declare War on the Romans and offer Alliances to the Swiss and the Indians, and the Celts. You also join the coalition.');
  });

  it('picks the leading rival within two VP of its target', () => {
    expect(nearestRival(at(1, 7))).toBeNull();
    expect(nearestRival(at(1, 8))!.team).toBe(1);
  });

  it('offers a coalition once a rival leads the next team by three VP, never against you or an ally', () => {
    // Everyone else on 2 VP of 10.
    const race = (vps: Record<number, number>): PlayerView => ({ ...view, standings: view.standings.map((s) => ({ ...s, vp: vps[s.team] ?? 2, target: 10 })) });
    expect(COALITION_LEAD).toBe(3);
    expect(coalitionTarget(race({ 1: 4 }))).toBeNull();
    const c = coalitionTarget(race({ 1: 5 }))!;
    expect(c).toMatchObject({ team: 1, lead: 3 });
    expect(coalitionLine(race({ 1: 5 }), c)).toMatch(/ lead the race by 3 VP\.$/);
    // The runner-up sets the lead, not the last place.
    expect(coalitionTarget(race({ 1: 5, 2: 3 }))).toBeNull();
    // Your own lead is not a coalition target.
    expect(coalitionTarget(race({ [view.team]: 6 }))).toBeNull();
    // Nor is an ally.
    const allied = structuredClone(race({ 1: 6 }));
    allied.diplomacy.relations = allied.diplomacy.relations.map((x) => ((x.a === view.team && x.b === 1) || (x.a === 1 && x.b === view.team) ? { ...x, state: 'Alliance' as const } : x));
    expect(coalitionTarget(allied)).toBeNull();
    // Close to winning, the near-victory line wins over the lead line.
    const near = race({ 1: 8, 2: 7 });
    near.standings = near.standings.map((s) => ({ ...s, fought: true }));
    expect(coalitionLine(near, coalitionTarget(near)!)).toMatch(/ are 2 VP from winning\.$/);
  });

  it('breaks the pact figure down by member: army points, distance and what each adds', () => {
    const pact = { target: 1, members: [view.team, 2], strength: 820, target_strength: 1160, launch_percent: 100 };
    expect(pactBreakdown(view, pact)).toBeNull();
    const b = pactBreakdown(view, { ...pact, parts: [
      { team: view.team, army: 520, reach: 100, counted: true, points: 520 },
      { team: 2, army: 600, distance: 12, reach: 50, counted: true, points: 300 },
      { team: 3, army: 400, reach: 0, counted: false, points: 0 },
      { team: 4, army: 300, reach: 0, counted: true, points: 0 },
      { team: 5, army: 200, reach: 0, no_city: 1, counted: true, points: 0 },
    ] })!;
    // No exact distance where the percent doesn't already imply it.
    expect(b.rows[0]).toEqual(['You: 520, within 8 tiles, counts in full', 520]);
    expect(b.rows[1][0]).toMatch(/^The .+: 600, 12 tiles away, counts 50%$/);
    expect(b.rows[2][0]).toMatch(/^The .+: 400, can't declare War on them yet$/);
    expect(b.rows[3][0]).toMatch(/: 300, 16 or more tiles away, too far to count$/);
    expect(b.rows[4][0]).toMatch(/: 200, they have no cities$/);
    expect([b.total, b.need]).toEqual([820, 1160]);
    expect(pactBreakdown(view, { ...pact, parts: [{ team: view.team, army: 9, reach: 0, no_city: view.team, counted: true, points: 0 }] })!.rows[0][0]).toBe('You: 9, have no cities');
    // Shown to the target, the same row speaks of you.
    const mine = pactBreakdown(view, { ...pact, target: view.team, members: [2], parts: [{ team: 2, army: 400, reach: 0, counted: false, points: 0 }] })!;
    expect(mine.rows[0][0]).toMatch(/can't declare War on you yet$/);
    // Two members, but only one can declare War: the figure waits for a second.
    expect(pactTwoNote({ ...pact, parts: [{ team: 2, army: 600, reach: 100, counted: true, points: 600 }, { team: 3, army: 1, reach: 0, counted: false, points: 0 }] })).toMatch(/two members who are fighting or can declare War/);
    expect(pactTwoNote({ ...pact, parts: [{ team: 2, army: 600, reach: 100, counted: true, points: 600 }, { team: 3, army: 1, reach: 100, counted: true, points: 1 }] })).toBe('');
  });

  it('never shows an army you cannot know: an unmet member or leader leaves out the total (#4644)', () => {
    const me = view.team;
    const meeting = (...met: number[]): PlayerView => ({ ...view, diplomacy: { ...view.diplomacy, met, relations: [] } });
    // Hidden armies are 7,777 and 8,888: neither they nor a sum with them may show.
    const parts = [
      { team: me, army: 520, reach: 100, counted: true, points: 520 },
      { team: 2, army: 600, distance: 12, reach: 50, counted: true, points: 300 },
      { team: 3, army: 7777, distance: 13, reach: 37, counted: true, points: 2877 },
    ];
    const pact = { target: 1, members: [me, 2, 3], strength: 3697, target_strength: 8888, launch_percent: 100, parts };
    const text = (v: PlayerView, p: typeof pact) => JSON.stringify([pactLine(v, p), pactAgainstYouLine(v, p), pactBreakdown(v, p)]);

    // One member unmet: the members you know, as a lower bound, and no total.
    const some = meeting(me, 1, 2);
    expect(pactLine(some, pact)).toMatch(/^Coalition: you, the .+, an unknown empire\. Pledged army points near them: at least 820\u00a0of\u00a08,888\. You haven't met every member\.$/);
    const b = pactBreakdown(some, pact)!;
    expect(b.rows.map((r) => r[1])).toEqual([520, 300, null]);
    expect(b.rows[2]![0]).toBe('An unknown empire: army strength unknown');
    expect([b.total, b.need]).toEqual([null, 8888]);
    expect(text(some, pact)).not.toMatch(/7,?777|2,?877|3,?697|13 tiles|37%/);
    // Nothing shown changes with the hidden army, so it can't be worked out.
    const other = { ...pact, strength: 821, parts: [parts[0]!, parts[1]!, { team: 3, army: 1, reach: 0, counted: false, points: 0 }] };
    expect(text(some, other as typeof pact)).toBe(text(some, pact));

    // No member met, and two of them: one row, no figure.
    const none = { ...pact, members: [2, 3], parts: parts.slice(1) };
    expect(pactLine(meeting(me, 1), none)).toBe("Coalition: 2 unknown empires. Pledged army points near them: unknown. You haven't met any member.");
    expect(pactBreakdown(meeting(me, 1), none)!.rows).toEqual([['2 unknown empires: army strength unknown', null]]);
    expect(pactLine(meeting(me, 1), { ...none, members: [3], parts: parts.slice(2) })).toMatch(/You haven't met any member\. Army points only count with two members\.$/);

    // The leader unmet: whole armies of the members you know, with no launch line and no distance to the leader.
    const leader = meeting(me, 2, 3);
    expect(pactLine(leader, pact)).toMatch(/^Coalition: you, .+\. You haven't met the leader\. Its army strength is unknown\.$/);
    const l = pactBreakdown(leader, { ...pact, members: [me, 2], parts: parts.slice(0, 2) })!;
    expect(l.rows).toEqual([['You', 520], [expect.stringMatching(/^The [^:]+$/), 600]]);
    expect([l.total, l.need]).toEqual([null, null]);
    expect(text(leader, { ...pact, target_strength: 5, strength: 9 })).toBe(text(leader, pact));

    // The coalition against you: your own army is no secret, an unmet member's is.
    const mine = { ...pact, target: me, members: [2, 3], parts: parts.slice(1), target_strength: 1160 };
    expect(pactAgainstYouLine(meeting(me, 2), mine)!.detail).toBe("Pledged army points near you: at least 300\u00a0of\u00a01,160. You haven't met every member.");
    // Everyone met: the figures are as before.
    expect(pactLine(meeting(me, 1, 2, 3), pact)).toMatch(/near them: 3,697\u00a0of\u00a08,888\.$/);
    expect(pactBreakdown(meeting(me, 1, 2, 3), pact)).toMatchObject({ total: 3697, need: 8888 });
    for (const tip of [PACT_UNKNOWN_LEADER, PACT_UNKNOWN_MEMBER]) expect(tip.split(/\s+/).length).toBeLessThanOrEqual(25);
  });

  it('states the coalition pact in one line: members and army points near the leader, or that it is at War', () => {
    const v = at(1, 5);
    const pact = { target: 1, members: [] as number[], strength: 0, target_strength: 1160, launch_percent: 100 };
    const with_ = (p: typeof pact & { launched?: number }): PlayerView => ({ ...v, diplomacy: { ...v.diplomacy, pact: p } });
    expect(pactAgainst(with_(pact), 2)).toBeNull();
    expect(pactLine(v, pact)).toBeNull();
    expect(pactLine(v, { ...pact, members: [2], strength: 410 })).toMatch(/^Coalition: .+\. Pledged army points near them: 410\u00a0of\u00a01,160\. Army points only count with two members\.$/);
    const joined = { ...pact, members: [v.team, 2], strength: 820 };
    expect(pactLine(v, joined)).toMatch(/^Coalition: you, .+\. Pledged army points near them: 820\u00a0of\u00a01,160\.$/);
    // Launched: who is at War with the target, and a member admitted since, still to declare.
    const war = (a: number, b: number) => ({ ...v.diplomacy.relations[0], a: Math.min(a, b), b: Math.max(a, b), state: 'War' as const });
    const fighting = (...pairs: [number, number][]): PlayerView => ({ ...v, diplomacy: { ...v.diplomacy, relations: [...v.diplomacy.relations.filter((r) => !pairs.some(([a, b]) => (r.a === a && r.b === b) || (r.a === b && r.b === a))), ...pairs.map(([a, b]) => war(a, b))] } });
    const launched = { ...joined, launched: 30 };
    expect(pactLine(fighting([v.team, 1], [2, 1]), launched)).toMatch(/^The coalition is at War with them: you, .+\.$/);
    expect(pactLine(fighting([2, 1]), launched)).toMatch(/^The coalition is at War with them: .+\. You declare War this turn\.$/);
    expect(pactLine({ ...fighting([2, 1]), finished: true }, launched)).toMatch(/^The coalition is at War with them: [^.]+\.$/);
    // Held back by your own units (or a truce), you aren't told that you declare; the others may be held back too.
    const held = fighting([2, 1]);
    const declareWar = { order: { type: 'DeclareWar' as const, against: 1 }, effective_turn: v.turn, cost: 0, blocked_reason: 'You have units in their territory' };
    const heldBack = { ...held, diplomacy: { ...held.diplomacy, actions: [declareWar] } };
    expect(pactLine(heldBack, launched)).toMatch(/^The coalition is at War with them: .+\. You can't declare War on them yet\.$/);
    expect(pactLine(fighting([v.team, 1]), launched)).toMatch(/^The coalition is at War with them: you\. Still to declare War: .+\.$/);
    // Two members not met are counted once, after those the viewer knows.
    const strangers = { ...v, diplomacy: { ...v.diplomacy, met: [], relations: [] } };
    expect(pactLine(strangers, { ...joined, members: [2, 3, v.team] })).toMatch(/^Coalition: you, 2 unknown empires\. /);
    expect(pactLine(strangers, joined)).toMatch(/^Coalition: you, an unknown empire\. /);
    expect(pactAgainstYouLine(strangers, { ...pact, target: v.team, members: [2, 3], launched: 30 })!.head).toBe('Coalition against you: 2 unknown empires.');
    // The leader sees the coalition against it; nobody else gets that line.
    expect(pactAgainstYouLine(v, joined)).toBeNull();
    const mine = { ...pact, target: v.team, members: [1, 2], strength: 820 };
    expect(pactAgainstYouLine(v, mine)).toEqual({ head: expect.stringMatching(/^Coalition against you: the? ?.+\.$/), detail: 'Their pledged army points near you: 820\u00a0of\u00a01,160.' });
    expect(pactAgainstYouLine(v, { ...mine, members: [1] })!.detail).toBe('Their pledged army points near you: 820\u00a0of\u00a01,160. Army points only count with two members.');
    expect(pactAgainstYouLine(fighting([1, v.team], [2, v.team]), { ...mine, launched: 30 })).toEqual({ head: expect.stringMatching(/^The coalition is at War with you: .+\.$/), detail: null });
    expect(pactAgainstYouLine(fighting([1, v.team]), { ...mine, launched: 30 })!.detail).toMatch(/^Still to declare War: .+\.$/);
    // Launched with nobody at War yet: one line, the names once.
    expect(pactAgainstYouLine(v, { ...mine, launched: 30 })).toEqual({ head: expect.stringMatching(/^Coalition against you: [^:]+\.$/), detail: 'Members who can declare War will do so this turn.' });
    expect(pactAgainstYouLine({ ...v, finished: true }, { ...mine, launched: 30 })!.detail).toBeNull();
    // The leader's Declare War plate warns that War on a member brings in the rest; not once it has launched, nor on a non-member.
    const leader = { ...v, diplomacy: { ...v.diplomacy, pact: mine } };
    expect(pactLaunchLine(leader, 1)).toMatch(/^The coalition against you also includes [^,]+\. Members who can declare War will join the fight\.$/);
    expect(pactLaunchLine({ ...leader, diplomacy: { ...leader.diplomacy, pact: { ...mine, launched: 30 } } }, 1)).toBeNull();
    expect(pactLaunchLine({ ...leader, diplomacy: { ...leader.diplomacy, pact: { ...mine, members: [2] } } }, 1)).toBeNull();
    expect(pactLaunchLine({ ...leader, diplomacy: { ...leader.diplomacy, pact: { ...mine, members: [1] } } }, 1)).toBeNull();
    // A launched member still to declare gets the plain label: its War starts this turn either way.
    const joining = fighting([2, 1]);
    const asMember = { ...joining, diplomacy: { ...joining.diplomacy, pact: launched } };
    expect(joinButtonLabel(asMember, 1, [2], [])).toBe('Declare War and offer an Alliance');
    expect(joinButtonLabel({ ...asMember, diplomacy: { ...asMember.diplomacy, pact: joined } }, 1, [2], [])).toBe('Declare War and offer an Alliance');
    // A holder outranks a team with more raw VP that is only close (as the core's pact target).
    const two = view.standings.filter((x) => x.team !== view.team).map((x) => x.team);
    const ranked: PlayerView = { ...view, standings: view.standings.map((x) => (x.team === two[0] ? { ...x, vp: 19, target: 20, victory_hold: null }
      : x.team === two[1] ? { ...x, vp: 10, target: 10, victory_hold: { turns_held: 1, turns_needed: 10 } } : x)) };
    expect(nearestRival(ranked)?.team).toBe(two[1]);
    const warning = { ...pact, members: [], betrayal_through: 35 };
    expect(pactBetrayal(v, warning)).toMatch(/^If you join, War on .+ by turn 35 is a betrayal\.$/);
    expect(pactBetrayal(v, { ...warning, members: [v.team] })).toMatch(/^War on .+ by turn 35 is a betrayal\.$/);
    expect(pactBetrayal(v, warning, true)).toMatch(/^War on /);
    expect(pactRule(pact)).toMatch(/^Joining is free\. Members/);
    expect(pactRule(warning)).toMatch(/^Members who can/);
    // A tooltip line is at most 25 words, whatever the target's name.
    for (const tip of [pactRule(pact), PACT_AGAINST_YOU_RULE]) {
      expect(tip).toMatch(/Members who can declare War do so together /);
      expect(tip.split(/\s+/).length).toBeLessThanOrEqual(25);
    }
  });
});
