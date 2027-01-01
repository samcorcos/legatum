import { describe, expect, it } from 'vitest';
import { BANNER_FOCUS_ALPHA, BANNER_OVERLAP_ALPHA, bannerLift, bannerUnitOverlapAlpha, neutralBarbarianCue, tokenAnchor, unitOverlapRect } from './render';
import { CITY_UNIT_DROP, sealRadius, stackOffset, stackSpacing, tokenHalf } from './grid';
import { BARBARIAN } from '../barbarians';

describe('banner legibility', () => {
  it('uses the resting stack, garrison, lift and pip positions for air labels', () => {
    const center = { x: 100, y: 75 }, cover = [{ x: 0, y: 65, w: 120, h: 40 }];
    const at = (px: number, city = false, moving = false) => tokenAnchor(center, 1000, 600, px, undefined, 1, city, cover, moving);
    expect(at(36)).toEqual({ x: 100, y: 65, lift: 10 });
    expect(at(36, false, true)?.y).toBe(75);
    expect(at(36, true)?.y).toBe(75 + 36 * CITY_UNIT_DROP);
    expect(at(20, true)).toEqual({ x: 100 + (sealRadius(20) + tokenHalf(20)) * 0.75, y: 75 + (sealRadius(20) + tokenHalf(20)) * 0.75, lift: 0 });
    const o = stackOffset(1, 36, stackSpacing(36));
    expect(tokenAnchor(center, 1000, 600, 36, [{ id: 2 }, { id: 1 }], 1, false, [], false))
      .toEqual({ x: 100 + o.x, y: 75 + o.y, lift: 0 });
    expect(tokenAnchor(center, 39, 600, 36, undefined, 1, false, [], false)).toBeNull();
  });

  it('raises a token behind a banner to the banner top, at most 0.8 of a hex, and leaves others alone', () => {
    const cover = [{ x: 0, y: 50, w: 120, h: 40 }];
    expect(bannerLift(100, 75, 10, 22, cover)).toBeCloseTo(17.6); // the hex above at zoom 0.62: capped at 0.8 of a hex
    expect(bannerLift(100, 66, 10, 22, cover)).toBe(16); // the hex above, banner top within reach
    expect(bannerLift(100, 56, 10, 40, cover)).toBe(6); // its centre goes to the banner's top edge
    expect(bannerLift(100, 95, 10, 22, cover)).toBe(0); // below the banner (a garrison, a hex beside it)
    expect(bannerLift(200, 66, 10, 22, cover)).toBe(0); // clear of it sideways
    expect(bannerLift(100, 30, 10, 22, cover)).toBe(0); // wholly above it
  });

  it('fades a zoomed-in banner when a unit on another tile overlaps behind it, and fades further on hover or selection', () => {
    const cover = { x: 100, y: 50, w: 120, h: 40 };
    const cityPos = { q: 5, r: 5 };
    const north = { id: 7, pos: { q: 5, r: 4 }, rect: { x: 140, y: 60, w: 28, h: 32 } };
    const garrison = { id: 8, pos: { q: 5, r: 5 }, rect: { x: 140, y: 60, w: 28, h: 32 } };
    const farAway = { id: 9, pos: { q: 2, r: 2 }, rect: { x: 10, y: 10, w: 28, h: 32 } };

    expect(bannerUnitOverlapAlpha(cover, cityPos, false, [farAway], null, null)).toBe(1);
    expect(bannerUnitOverlapAlpha(cover, cityPos, false, [garrison], null, null)).toBe(1);
    expect(bannerUnitOverlapAlpha(cover, cityPos, false, [north], null, null)).toBe(BANNER_OVERLAP_ALPHA);
    expect(bannerUnitOverlapAlpha(cover, cityPos, true, [north], null, null)).toBe(1);
    expect(bannerUnitOverlapAlpha(cover, cityPos, false, [north], { q: 5, r: 4 }, null)).toBe(BANNER_FOCUS_ALPHA);
    expect(bannerUnitOverlapAlpha(cover, cityPos, true, [north], { q: 5, r: 4 }, null)).toBe(BANNER_FOCUS_ALPHA);
    expect(bannerUnitOverlapAlpha(cover, cityPos, false, [north], null, 7)).toBe(BANNER_FOCUS_ALPHA);
  });

  it('keeps a banner whole on a touch screen unless a selected unit stands behind it', () => {
    const cover = { x: 100, y: 50, w: 120, h: 40 };
    const north = { id: 7, pos: { q: 5, r: 4 }, rect: { x: 140, y: 60, w: 28, h: 32 } };
    expect(bannerUnitOverlapAlpha(cover, { q: 5, r: 5 }, false, [north], null, null, true)).toBe(1);
    // A tap leaves no hover to lift a fade, so the last tapped tile does not fade it either.
    expect(bannerUnitOverlapAlpha(cover, { q: 5, r: 5 }, false, [north], { q: 5, r: 4 }, null, true)).toBe(1);
    expect(bannerUnitOverlapAlpha(cover, { q: 5, r: 5 }, false, [north], null, 7, true)).toBe(BANNER_FOCUS_ALPHA);
  });

  it('includes the health bar of a wounded unit in the unit overlap footprint', () => {
    const tw = 16;
    // Unit stands above the banner so its body clears y=100, but its health bar reaches below y=100.
    const y = 70;
    const cover = { x: 80, y: 100, w: 120, h: 40 };
    const woundedRect = unitOverlapRect(140, y, tw, true, true);
    expect(woundedRect.y + woundedRect.h).toBeGreaterThan(100);
    expect(bannerUnitOverlapAlpha(cover, { q: 5, r: 5 }, false, [{ id: 12, pos: { q: 5, r: 4 }, rect: woundedRect }], null, null)).toBe(BANNER_OVERLAP_ALPHA);
  });

  it('uses neutral strength marks only for barbarians seen by the Celts', () => {
    const view = { me: 0, players: [{ id: 0, faction: 'Celts' }] } as Parameters<typeof neutralBarbarianCue>[0];
    expect(neutralBarbarianCue(view, BARBARIAN)).toBe(true);
    expect(neutralBarbarianCue(view, 1)).toBe(false);
    expect(neutralBarbarianCue({ ...view, players: [{ ...view.players[0], faction: 'India' }] }, BARBARIAN)).toBe(false);
  });
});
