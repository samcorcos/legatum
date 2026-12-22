import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { replyReason, SCORE_LINES } from './diplomaticReplies';

const reply = (accepted: boolean, score: number | null, ...reasons: string[]) => ({ accepted, proposal: { explanation: { score, reasons } } });

it('gives the heaviest part of the score that points the way the AI answered', () => {
  expect(replyReason(reply(false, -31, 'No shared enemy or coalition target', 'Base score: -10', 'Security after the exit discount: +20', 'Wars we give up: -35', 'Upkeep cost: -6', 'Final score -31; accept at zero or higher')))
    .toBe('They want to stay free to attack you.');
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
