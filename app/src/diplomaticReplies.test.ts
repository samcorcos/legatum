import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { replyReason, replyScore, SCORE_LINES } from './diplomaticReplies';

const reply = (accepted: boolean, score: number | null, ...reasons: string[]) => ({ accepted, proposal: { explanation: { score, reasons } } });

it('gives the heaviest part of the score that points the way the AI answered', () => {
  expect(replyReason(reply(false, -31, 'No shared enemy or coalition target', 'Base score: -10', 'Security after the exit discount: +20', 'Wars we give up: -35', 'Upkeep cost: -6', 'Final score -31; accept at zero or higher')))
    .toBe('They want to stay free to attack you.');
  expect(replyReason(reply(false, -40, 'Base score: -10', 'Left a recent Alliance early: -30', 'Final score -40; accept at zero or higher')))
    .toBe('You left an Alliance with them soon after signing it.');
  expect(replyReason(reply(true, 21, 'Base score: -10', 'Shared enemy: +25', 'Shared threat: +20', 'Upkeep cost: -14', 'Final score 21; accept at zero or higher')))
    .toBe('You are both at War with the same empire.');
});

it('blames the base score only when nothing else counted against the offer', () => {
  expect(replyReason(reply(false, -16, 'Base score: -10', 'Upkeep cost: -6'))).toBe('An Alliance would cost them too much Gold.');
  expect(replyReason(reply(false, -10, 'Base score: -10'))).toBe('They saw too little to gain.');
});

it('puts a flat refusal before the score', () => {
  expect(replyReason(reply(false, null, 'Proposer victory progress: 70%', 'The proposer is too close to victory'))).toBe('You are too close to winning.');
});

it('says nothing it cannot back', () => {
  expect(replyReason({ accepted: false, proposal: {} })).toBeNull();
  expect(replyReason(reply(false, 12, 'Base score: -10', 'Shared enemy: +25'))).toBeNull();
  expect(replyReason(reply(false, -96, 'Base score: -10', 'Upkeep cost: -6', 'Other factors: -80'))).toBeNull();
});

it('has a line for every part of the score the AI can save', () => {
  const rust = readFileSync(new URL('../../crates/ai/src/diplomacy.rs', import.meta.url), 'utf8');
  const start = rust.indexOf('("Base score", -10)');
  const block = rust.slice(start, rust.indexOf('];', start));
  const labels = [...block.matchAll(/\(\s*"([^"]+)",/g), ...rust.matchAll(/details\s*\.terms\s*\.push\(\(\s*"([^"]+)",/g)].map((m) => m[1]);
  expect([...new Set(labels)].sort()).toEqual(Object.keys(SCORE_LINES).sort());
});

it('explains the third-party betrayal score term in both the headline reason and score table', () => {
  const r = reply(false, -25, 'Base score: -10', 'betrayed another: -15', 'Final score -25; accept at zero or higher');
  expect(replyReason(r)).toBe('You betrayed another empire.');
  expect(replyScore(r)).toEqual({
    table: { total: -25, parts: [['Starting score', -10], ['You betrayed another empire', -15]] },
    note: 'They accept at 0 or more.',
  });
});

it('names every part of the score in the table and leaves out the notes', () => {
  expect(replyScore(reply(false, -31, 'Proposer victory progress: 15%', 'Wars we would join: 1', 'Base score: -10', 'Shared enemy: +25', 'Other factors: -46', 'Final score -31; accept at zero or higher'))).toEqual({
    table: { total: -31, parts: [['Starting score', -10], ['You share an enemy', 25], ['Everything else', -46]] }, note: 'They accept at 0 or more.',
  });
  // Declined on a passing score: the table must not claim the score decided it, nor call a reason given above "something else".
  expect(replyScore(reply(false, 12, 'Base score: -10', 'Shared enemy: +22'))?.note).toBe('Something else settled their answer.');
  expect(replyScore(reply(false, 12, 'The proposer is too close to victory', 'Base score: -10', 'Shared enemy: +22'))?.note).toBeNull();
  expect(replyScore(reply(false, null, 'The proposer is too close to victory'))).toBeNull();
  // A reply saved before the AI listed its score this way.
  expect(replyScore(reply(true, 19, 'Base score: -10', 'Shared enemy: +25', 'Their army it keeps off us: +9; wars it forecloses: -60', 'Fee 0 Gold and 4 Gold/turn upkeep: score -4'))).toBeNull();
});
