import { describe, expect, it } from 'vitest';
import { bannerLift, neutralBarbarianCue } from './render';
import { BARBARIAN } from '../barbarians';

describe('banner legibility', () => {
  it('raises a token behind a banner to the banner top, at most 0.8 of a hex, and leaves others alone', () => {
    const cover = [{ x: 0, y: 50, w: 120, h: 40 }];
    expect(bannerLift(100, 75, 10, 22, cover)).toBeCloseTo(17.6); // the hex above at zoom 0.62: capped at 0.8 of a hex
    expect(bannerLift(100, 66, 10, 22, cover)).toBe(16); // the hex above, banner top within reach
    expect(bannerLift(100, 56, 10, 40, cover)).toBe(6); // its centre goes to the banner's top edge
    expect(bannerLift(100, 95, 10, 22, cover)).toBe(0); // below the banner (a garrison, a hex beside it)
    expect(bannerLift(200, 66, 10, 22, cover)).toBe(0); // clear of it sideways
    expect(bannerLift(100, 30, 10, 22, cover)).toBe(0); // wholly above it
  });

  it('uses neutral strength marks only for barbarians seen by the Celts', () => {
    const view = { me: 0, players: [{ id: 0, faction: 'Celts' }] } as Parameters<typeof neutralBarbarianCue>[0];
    expect(neutralBarbarianCue(view, BARBARIAN)).toBe(true);
    expect(neutralBarbarianCue(view, 1)).toBe(false);
    expect(neutralBarbarianCue({ ...view, players: [{ ...view.players[0], faction: 'India' }] }, BARBARIAN)).toBe(false);
  });
});
