import { flyersOf, middleOf } from './airFlights';
import { Board } from './view';
import { tableStandIn } from './tableStandIn';
import { describe, expect, it } from 'vitest';
import { buildCombatPlan, interceptionHex, interceptImpacts, interceptPoses, INTERCEPT_FALL_MS, INTERCEPT_LABEL_MS, type FxIntercept } from './combatFx';
import { airAt, drawInterceptLabel, interceptBad, interceptCaption, type FxView } from './combatFxDraw';
import { pixelToHex } from '../hex';
import { HEX_SIZE } from './grid';
import { battleCues } from './cues';
import { battleSoundCues } from '../feel/battleSound';
import { contextFromViews, formatEvents } from '../format';
import type { Event, Hex, PlayerView } from '../types';

// Your Jet Bomber (40) based at (3,3) is met by a rival Fighter (77) based in a city at (9,3).
const view = (over: Partial<{ air: boolean; hasAirDefence: boolean }> = {}) => ({
  me: 0, team: 0, width: 40, height: 30,
  players: [{ id: 0, team: 0, era: 7 }, { id: 2, team: 1, era: 7 }],
  units: [], tiles: Array.from({ length: 40 * 30 }, () => ({ explored: true, visible: true, terrain: 'Grassland' })),
  cities: [{ id: 1, owner: 0, pos: { q: 3, r: 3 }, hp: 200, max_hp: 200, name: 'Bern' }, { id: 2, owner: 2, pos: { q: 9, r: 3 }, hp: 200, max_hp: 200, name: 'Khanbaliq', has_air_defence: !!over.hasAirDefence }],
  aircraft: over.air === false ? [] : [{ id: 40, owner: 0, kind: 'JetBomber', city: 1, hp: 100 }],
}) as unknown as PlayerView;

const intercept = (over: Partial<Extract<Event, { type: 'Battle' }>> = {}) => ({
  type: 'Battle', attacker: 40, attacker_owner: 0, defender: { kind: 'Unit', unit: 77, owner: 2, unit_kind: 'Fighter' },
  at: { q: 9, r: 3 }, attacker_at: { q: 3, r: 3 }, damage_to_attacker: 100, damage_to_defender: 20,
  attacker_hp_after: 0, defender_hp_after: 80, ranged: false, air_strike: true, meeting: false,
  attacker_strength: { total: 70, parts: [] }, defender_strength: { total: 40, parts: [] }, ...over,
}) as Event;
const destroyed = (unit: number, owner: number, kind: string, at: Hex) => ({ type: 'UnitDestroyed', unit, owner, unit_kind: kind, at }) as Event;

describe('an air strike met in the air', () => {
  it('meets out from the Fighter’s base toward the striker, or over the base when the striker’s base is unseen', () => {
    expect(interceptionHex(intercept() as Extract<Event, { type: 'Battle' }>)).toEqual({ q: 7, r: 3 });
    expect(interceptionHex(intercept({ attacker_at: { q: 6, r: 3 } }) as Extract<Event, { type: 'Battle' }>)).toEqual({ q: 8, r: 3 });
    expect(interceptionHex(intercept({ attacker_at: undefined }) as Extract<Event, { type: 'Battle' }>)).toEqual({ q: 9, r: 3 });
  });

  it('is an interception, never a melee clash, and the shot-down bomber never topples like a soldier at its base', () => {
    const plan = buildCombatPlan([intercept(), destroyed(40, 0, 'JetBomber', { q: 3, r: 3 })], view(), view({ air: false }))!;
    expect(plan.clashes).toEqual([]);
    expect(plan.deaths).toEqual([]);
    expect(plan.ghosts.size).toBe(0);
    expect(plan.intercepts).toHaveLength(1);
    const x = plan.intercepts[0];
    expect([x.striker, x.fighter, x.strikerDown, x.fighterDown]).toEqual(['JetBomber', 'Fighter', true, false]);
    expect(plan.total).toBeGreaterThan(x.tOut + INTERCEPT_FALL_MS);
    // The movement rounds wait for the exchange of fire, not for the fall.
    expect(plan.volley).toBeGreaterThan(x.tOut);
    expect(plan.volley).toBeLessThan(x.tOut + INTERCEPT_FALL_MS);
  });

  it('flies the striker in, sends the Fighter up from its base to sit behind it, and brings the loser down', () => {
    const x = buildCombatPlan([intercept()], view(), view())!.intercepts[0];
    const at = (t: number) => interceptPoses(x, t);
    expect(at(x.t0 - 1).striker).toBeNull();
    expect(at(x.tMeet - 1200).fighter).toBeNull();
    // The Fighter leaves from its base, low, and climbs.
    const climb = at(x.tMeet - 1000).fighter!;
    expect(Math.hypot(climb.x - x.base.x, climb.y - x.base.y)).toBeLessThan(40);
    expect(climb.alt).toBeLessThan(0.6);
    // In the exchange it sits behind the striker (the striker flies west to east here).
    const mid = at(x.tMeet + 400);
    expect(mid.fighter!.x).toBeLessThan(mid.striker!.x);
    expect(mid.striker!.alt).toBe(1);
    // The bomber falls, trailing smoke, and is gone once it hits the ground; the Fighter breaks off for home.
    const falling = at(x.tOut + INTERCEPT_FALL_MS / 2).striker!;
    expect(falling.alt).toBeLessThan(1);
    expect(falling.smoke).toBe(1);
    expect(at(x.tOut + INTERCEPT_FALL_MS + 10).striker).toBeNull();
    // The Fighter took a few hits: it smokes a little but flies on.
    expect(at(x.tOut + 300).fighter!.smoke).toBeGreaterThan(0);
    expect(at(x.tOut + 300).fighter!.alt).toBeGreaterThan(0.9);
    expect(interceptImpacts(x)).toHaveLength(1);
    // It comes down short of the target, on open ground: never on the Fighter's city it was striking.
    const crash = pixelToHex(interceptImpacts(x)[0].at.x, interceptImpacts(x)[0].at.y, HEX_SIZE);
    expect(crash).not.toEqual({ q: 9, r: 3 });
    expect(Math.abs(crash.q - 9) + Math.abs(crash.r - 3) + Math.abs(crash.q + crash.r - 12)).toBeGreaterThanOrEqual(4);
    // The Fighter flies home to its own city.
    const home = at(x.tOut + 1400).fighter!;
    expect(Math.hypot(home.x - x.base.x, home.y - x.base.y)).toBeLessThan(HEX_SIZE * 0.5);
    expect(interceptCaption(x)).toBe('Your Jet Bomber shot down');
    expect(interceptBad(x)).toBe(true);
  });

  it('turns a surviving striker back, its strike not landed', () => {
    const x = buildCombatPlan([intercept({ attacker_hp_after: 40, damage_to_attacker: 60 })], view(), view())!.intercepts[0];
    expect(x.strikerDown).toBe(false);
    const late = interceptPoses(x, x.tOut + 900).striker!;
    expect(late.alt).toBe(1);
    // Heading back the way it came, smoking from its wounds.
    expect(Math.cos(late.ang)).toBeLessThan(0);
    expect(late.smoke).toBeGreaterThan(0);
    expect(interceptImpacts(x)).toEqual([]);
    expect(interceptCaption(x)).toBe('The strike did not land');
    expect(interceptBad(x)).toBe(true);
  });

  it('shows the Fighter going down when it loses, and a city’s Air Defence as guns from the ground', () => {
    const lost = buildCombatPlan([intercept({ attacker_hp_after: 60, defender_hp_after: 0, damage_to_defender: 100 })], view(), view())!.intercepts[0];
    expect([lost.strikerDown, lost.fighterDown]).toEqual([false, true]);
    expect(interceptCaption(lost)).toBe('Fighter shot down');
    // The rival's Fighter lost is good news for you.
    expect(interceptBad(lost)).toBe(false);
    const aa = buildCombatPlan([intercept({ defender: { kind: 'Unit', unit: 90, owner: 2, unit_kind: 'JetFighter' }, damage_to_defender: 0, defender_hp_after: 100 })], view({ hasAirDefence: true }), view({ hasAirDefence: true }))!.intercepts[0];
    expect(aa.fighter).toBeNull();
    expect(interceptPoses(aa, aa.tMeet).fighter).toBeNull();
  });

  it('places a dogfight over the raid and leaves its Bomber result open', () => {
    const v = view();
    v.aircraft![0].kind = 'Fighter';
    const duel = intercept({ meeting: true, attacker_hp_after: 50, defender_hp_after: 50, damage_to_attacker: 50, damage_to_defender: 50 });
    const scene = buildCombatPlan([duel], v, v)!.intercepts[0];
    expect(scene.meetHex).toEqual({ q: 9, r: 3 });
    expect(interceptCaption(scene)).toBe('Both Fighters engaged');
    expect(interceptBad(scene)).toBe(false);
    expect(battleCues([duel], v)).toMatchObject([{ text: 'Dogfight', tone: 'neutral' }]);
  });

  it('sounds engines, machine guns and a blast, never a sword clash or a soldier’s fall', () => {
    const plan = buildCombatPlan([intercept(), destroyed(40, 0, 'JetBomber', { q: 3, r: 3 })], view(), view({ air: false }))!;
    const sounds = battleSoundCues(plan, view()).map((c) => c.sound);
    expect(sounds).toEqual(['jet', 'aircraft', 'airGuns', 'airGuns', 'airGuns', 'explosion']);
    const x: FxIntercept = { ...plan.intercepts[0], fighter: null };
    expect(battleSoundCues({ ...plan, intercepts: [x] }, view()).map((c) => c.sound)).toContain('shellFire');
  });

  it('marks the map where they met, not the bases: "Shot down" for the bomber, "Intercepted" when it survived', () => {
    const me = view();
    expect(battleCues([intercept(), destroyed(40, 0, 'JetBomber', { q: 3, r: 3 })], me).map((c) => [c.hex, c.text, c.tone, c.air]))
      .toEqual([[{ q: 7, r: 3 }, 'Shot down', 'bad', true]]);
    expect(battleCues([intercept({ attacker_hp_after: 40 })], me).map((c) => [c.text, c.tone])).toEqual([['Intercepted', 'bad']]);
  });

  it('reports the loss once, as shot down in the interception, not as "destroyed at" the bomber’s base', () => {
    const v = { ...view(), players: [{ id: 0, team: 0, era: 7, faction: 'Switzerland' }, { id: 2, team: 1, era: 7, faction: 'Byzantium' }] } as unknown as PlayerView;
    const lines = formatEvents([intercept(), destroyed(40, 0, 'JetBomber', { q: 3, r: 3 })], contextFromViews(v, v)).map((l) => l.text);
    expect(lines).toHaveLength(1);
    expect(lines[0]).toMatch(/intercepted by .*The Jet Bomber was shot down\.$/);
  });
});

describe('the "Intercepted" slip keeps clear (#2428)', () => {
  type Box = { x: number; y: number; w: number; h: number };
  const HEX_PX = 72;
  const seen = (over: Partial<FxView> = {}): FxView => ({ toScreen: (p) => ({ x: p.x * HEX_PX / HEX_SIZE, y: p.y * HEX_PX / HEX_SIZE }), hexPx: HEX_PX, far: false, w: 1000, h: 600, colorOf: () => '#000', ...over });
  /** A strike flying in along `course` (radians), met `home` from the Fighter's base, both sides living. */
  const met = (course: number, home: { x: number; y: number }): FxIntercept => ({
    ...buildCombatPlan([intercept({ attacker_hp_after: 40, damage_to_attacker: 60 })], view(), view())!.intercepts[0],
    meet: { x: 500, y: 500 }, strikerFrom: { x: 500 - Math.cos(course) * 300, y: 500 - Math.sin(course) * 300 }, base: { x: 500 + home.x, y: 500 + home.y },
  });
  /** The slip as drawn at `t`: 9 px a letter wide. */
  const slip = (x: FxIntercept, t: number, v: FxView, resultWidth?: number): Box => {
    let box: Box | null = null;
    const ctx = new Proxy({} as Record<string, unknown>, {
      get: (o, k: string) => k === 'measureText' ? (s: string) => ({ width: resultWidth != null && s === interceptCaption(x) ? resultWidth : s.length * 9 }) : k === 'fillRect' ? (bx: number, y: number, w: number, h: number) => { box ??= { x: bx, y, w, h }; } : o[k] ?? (() => undefined),
      set: (o, k: string, value) => { o[k] = value; return true; },
    });
    drawInterceptLabel(ctx as unknown as CanvasRenderingContext2D, x, t, v);
    return box!;
  };
  const meets = (a: Box, b: Box) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
  const times = (x: FxIntercept) => Array.from({ length: Math.floor((INTERCEPT_LABEL_MS - 500) / 100) }, (_, i) => x.tMeet + 300 + i * 100);
  /** The middle of each aircraft still in plain sight. */
  const hidden = (x: FxIntercept, v: FxView) => times(x).filter((t) => {
    const { striker, fighter } = interceptPoses(x, t), box = slip(x, t, v);
    return [striker, fighter].some((p) => { if (!p || p.alpha < 0.3) return false; const at = airAt(p, v); return meets(box, { x: at.x - 6, y: at.y - 6, w: 12, h: 12 }); });
  });

  const pan = (cx: number, cy: number, hexPx = HEX_PX) => seen({ hexPx, far: hexPx === 14, toScreen: (p) => ({
    x: cx + (p.x - 500) * hexPx / HEX_SIZE, y: cy + (p.y - 500) * hexPx / HEX_SIZE,
  }) });

  /** Project the actual flight tracks through the renderer's lens, with the ground meeting at screen y. */
  const table = (x: FxIntercept, y: number) => {
    const board = new Board(tableStandIn(20, 20, 0, undefined, true));
    const cam = { ...x.meet, zoom: HEX_PX / HEX_SIZE, table: { lean: 50, turn: 0, board } };
    cam.y += x.meet.y - board.level(cam, 1000, 600, 500, y).y;
    const plan = buildCombatPlan([intercept()], view(), view())!;
    const flights = flyersOf({ ...plan, intercepts: [x] });
    return seen({ toScreen: (p) => board.at(cam, 1000, 600, p.x, p.y, 0),
      plane: (_, role, t) => {
        const spot = flights.find((f) => f.role === role)!.at(t);
        return { solid: true, share: 1, at: spot && middleOf(cam, 1000, 600, spot) };
      } });
  };

  it.each([300, 400])('clears solid aircraft through the caption at 50°, 72 px and meeting y=%i', (y) => {
    let overlaps = 0;
    for (let a = 0; a < 12; a++) for (let b = 0; b < 12; b++) {
      const x = met(a * Math.PI / 6, { x: Math.cos(b * Math.PI / 6) * 120, y: Math.sin(b * Math.PI / 6) * 120 });
      const v = table(x, y);
      for (let t = x.tMeet + 50; t < x.tMeet + INTERCEPT_LABEL_MS; t += 100) {
        const box = slip(x, t, v), poses = interceptPoses(x, t);
        for (const role of ['striker', 'fighter'] as const) {
          const at = v.plane!(x, role, t).at;
          if (at && (poses[role]?.alpha ?? 0) >= 0.3 && meets(box, { x: at.x - 6, y: at.y - 6, w: 12, h: 12 })) overlaps++;
        }
      }
    }
    expect(overlaps).toBe(0);
  });

  it('only captions a 3D meeting while an aircraft at the exchange is in the viewport', () => {
    const x = { ...met(0, { x: 0, y: 0 }), dogfight: true }, end = x.tOut + 500;
    for (const at of [{ x: 1010, y: 220 }, { x: -10, y: 220 }, { x: 500, y: -10 }, { x: 500, y: 610 }]) {
      const v = { ...pan(500, 300), plane: () => ({ solid: true, share: 1, at }) };
      expect(slip(x, end, v)).toBeNull();
      expect(slip(x, end, { ...v, plane: () => ({ solid: true, share: 1, at: { x: 500, y: 220 } }) })).toBeTruthy();
    }
    const fighter = { x: 810, y: 310 };
    const b = slip(x, end, { ...pan(1100, 400), plane: (_, role) => ({
      solid: true, share: 1, at: role === 'fighter' ? fighter : { x: 1090, y: 200 },
    }) });
    expect(Math.abs(b.x + b.w / 2 - fighter.x)).toBeLessThan(HEX_PX);
    expect(slip(x, end, { ...pan(1100, 400, 14), plane: () => ({ solid: false, share: 1, at: null }) })).toBeNull();
  });

  it('uses only the visible track for the row and side, even when the meeting is below the screen', () => {
    const x = met(0, { x: 120, y: 0 }), end = x.tOut + 500;
    const visible = { x: 500, y: 460 };
    for (const role of ['striker', 'fighter'] as const) {
      const place = (side: number, share: number) => slip({ ...x, base: { x: 500 + side * 120, y: 500 } }, end, {
        ...pan(500, 820), plane: (_, which) => which === role ? { solid: true, share: 1, at: visible }
          : { solid: true, share, at: share ? null : { x: 500 + side * 60, y: 120 } },
      });
      const b = place(1, 0);
      expect(b.y).toBeCloseTo(visible.y - HEX_PX * 1.45 - 22 * 0.9);
      expect(place(-1, 0)).toEqual(b);
      expect(place(-1, 1)).toEqual(b);
    }
  });

  it('rescans the same meeting as a pack loads, the projection moves and a fighter crosses into sight', () => {
    const x = met(0, { x: 120, y: 0 }), end = x.tOut + 500;
    let solid = false, share = 0, at = { x: 0, y: 0 };
    const v: FxView = { ...pan(500, 450), plane: (_, role, t) => role === 'striker'
      ? { solid: false, share: 1, at: null }
      : { solid, share: t > x.tOut ? share : 0, at } };
    const before = slip(x, end, v);
    const middle = (b: Box) => ({ x: b.x + b.w / 2, y: b.y + b.h / 2 });
    at = middle(before);
    share = 1;
    expect(slip(x, end, v)).toEqual(before); // The missing pack still flies at the painted point.
    solid = true;
    const after = slip(x, end, v);
    expect(meets(after, { ...at, w: 1, h: 1 })).toBe(false);
    at = middle(after);
    expect(meets(slip(x, end, v), { ...at, w: 1, h: 1 })).toBe(false);
  });

  it('keeps clear after panning back, crosses the edge smoothly and fits above an offscreen meeting', () => {
    let overlaps = 0, jumps = 0, clipped = 0;
    for (let a = 0; a < 12; a++) for (let b = 0; b < 12; b++) {
      const x = met(a * Math.PI / 6, { x: Math.cos(b * Math.PI / 6) * 120, y: Math.sin(b * Math.PI / 6) * 120 });
      const end = x.tOut + 600;
      slip(x, end, pan(500, 150));
      if (hidden(x, pan(500, 400)).length) overlaps++;
      const inside = slip(x, end, pan(1, 400)), outside = slip(x, end, pan(-1, 400));
      if (Math.hypot(inside.x - outside.x, inside.y - outside.y) > 2.001) jumps++;
      const low = slip(x, end, pan(20, 620));
      if (low.x < -0.001 || low.y + low.h > 600.001) clipped++;
    }
    expect({ overlaps, jumps, clipped }).toEqual({ overlaps: 0, jumps: 0, clipped: 0 });
  });

  it('uses the wider spots at the top edge only when the nearer rows cannot clear the aircraft', () => {
    let overlaps = 0, wideInside = 0;
    for (let a = 0; a < 12; a++) for (let b = 0; b < 12; b++) {
      const x = met(a * Math.PI / 6, { x: Math.cos(b * Math.PI / 6) * 120, y: Math.sin(b * Math.PI / 6) * 120 });
      const inside = slip(x, x.tOut + 600, pan(500, 400));
      if (Math.abs(inside.x + inside.w / 2 - 500) > 2.2 * HEX_PX + 0.001) wideInside++;
      if (hidden({ ...x }, pan(500, 150)).length) overlaps++;
    }
    expect({ overlaps, wideInside }).toEqual({ overlaps: 0, wideInside: 0 });
  });

  it.each([
    { steps: 4, from: 72, to: 56, pointerY: 590 },
    { steps: 20, from: 72, to: 56, pointerY: 590 },
    { steps: 20, from: 110, to: 60, pointerY: 550 },
    { steps: 20, from: 72, to: 66, pointerY: null },
  ])('stays clear and steady over $steps steps from $from to $to px', ({ steps, from, to, pointerY }) => {
    let overlaps = 0, moved = 0, mostHops = 0;
    for (let a = 0; a < 12; a++) for (let b = 0; b < 12; b++) {
      const x = met(a * Math.PI / 6, { x: Math.cos(b * Math.PI / 6) * 120, y: Math.sin(b * Math.PI / 6) * 120 });
      const frame = (f: number) => {
        const r = from + (to - from) * f;
        return pan(500, pointerY == null ? 150 + 250 * f : pointerY + (150 - pointerY) * r / from, r);
      };
      let previous = 0, hops = 0;
      for (let i = 0; i <= steps; i++) {
        const v = frame(i / steps), box = slip(x, x.tOut + 600, v);
        // Measure horizontal changes in hex radii so zoom alone never counts as a hop.
        const side = Math.round((box.x + box.w / 2 - 500) / v.hexPx * 10);
        if (i && side !== previous) hops++;
        previous = side;
      }
      if (hops) moved++;
      mostHops = Math.max(mostHops, hops);
      if (hidden(x, frame(1)).length) overlaps++;
    }
    expect(overlaps).toBe(0);
    expect(mostHops).toBeLessThanOrEqual(pointerY == null ? 1 : 2);
    if (pointerY == null) expect(moved).toBeLessThanOrEqual(5);
  });

  it('keeps a crowded far-corner result on screen near its fight despite contact with a seal margin', () => {
    // Live 1440×900 view at 0.4×, with Waypost Seven and Berea by the upper right corner.
    const x = met(0, { x: 120, y: 0 }), cx = 1374.87, cy = 30.4;
    const v = { ...pan(cx, cy, 14.4), far: true, w: 1440, h: 900, plates: [
      { x: 1218.7, y: 31.56, w: 124, h: 38 }, { x: 1355.87, y: 9.96, w: 74, h: 38 },
    ], figures: [{ x: 1351.6, y: 60, w: 21.6, h: 28 }] };
    const box = slip(x, x.tOut + 600, v, 106);
    expect(Math.min(box.x, box.y, v.w - box.x - box.w, v.h - box.y - box.h)).toBeGreaterThanOrEqual(0);
    expect(Math.hypot(box.x + box.w / 2 - cx, box.y + box.h / 2 - cy)).toBeLessThan(6.1 * v.hexPx);
    expect(box.y + box.h - v.plates[0].y).toBeLessThanOrEqual(3);
  });

  it('keeps the whole slip in view when the same fight pans into a corner, then lets it leave', () => {
    for (const hexPx of [14, 72]) {
      const x = met(0, { x: 120, y: 0 });
      for (const cx of [500, 2, 998]) for (const cy of [400, 2, 598]) {
        const v = pan(cx, cy, hexPx);
        for (const t of [x.tMeet + 50, x.tOut + 600]) {
          const b = slip(x, t, v);
          expect(Math.min(b.x, b.y, v.w - b.x - b.w, v.h - b.y - b.h)).toBeGreaterThanOrEqual(-0.001);
        }
      }
      expect(slip(x, x.tOut + 600, pan(1600, 400, hexPx)).x).toBeGreaterThan(1000);
    }
  });

  it('is never over an aircraft, whichever way the strike came and the Fighter goes home', () => {
    const over: string[] = [];
    for (let a = 0; a < 12; a++) for (let b = 0; b < 12; b++) {
      const x = met(a * Math.PI / 6, { x: Math.cos(b * Math.PI / 6) * 120, y: Math.sin(b * Math.PI / 6) * 120 });
      const n = hidden(x, seen()).length;
      if (n) over.push(`strike ${a * 30}, home ${b * 30}: ${n}`);
    }
    expect(over).toEqual([]);
  });

  it("gives way to a city's banner, and stays where it went for the whole fight", () => {
    const x = met(0, { x: 120, y: 0 }), end = x.tOut + 600, usual = slip(x, end, seen());
    const plate = { x: usual.x, y: usual.y, w: usual.w, h: usual.h };
    const y = met(0, { x: 120, y: 0 }), v = seen({ plates: [plate] });
    expect(times(y).filter((t) => meets(slip(y, t, v), plate))).toEqual([]);
    expect(new Set(times(y).map((t) => { const b = slip(y, t, v); return Math.round(b.x + b.w / 2); })).size).toBe(1);
    const far = met(0, { x: 120, y: 0 }), out = seen({ far: true, hexPx: 14 }), at = slip(far, end, out);
    expect(meets(slip(met(0, { x: 120, y: 0 }), end, { ...out, plates: [at] }), at)).toBe(false);
  });

  it('zoomed out, keeps clear of a damage figure under the meeting and of the seal over it, not yet showing or not', () => {
    const x = () => met(0, { x: 120, y: 0 }), end = x().tOut + 600;
    for (const hexPx of [12.6, 14.4, 18]) {
      const far = { far: true, hexPx, toScreen: (p: { x: number; y: number }) => ({ x: p.x * hexPx / HEX_SIZE, y: p.y * hexPx / HEX_SIZE }) };
      const usual = slip(x(), end, seen(far)), seal = { x: usual.x + 40, y: usual.y + 8, w: 60, h: 40 };
      const second = slip(x(), end, seen({ ...far, plates: [seal] }));
      const figure = { x: second.x + 60, y: second.y + 10, w: 24, h: 28 };
      const box = slip(x(), end, seen({ ...far, plates: [seal], figures: [figure] }));
      expect([meets(box, seal), meets(box, figure)]).toEqual([false, false]);
    }
  });

  it('stays put while the view zooms, unless it comes to cover a banner', () => {
    const x = met(0, { x: 0, y: -120 }), end = x.tOut + 600;
    const zoomed = (hexPx: number, over: Partial<FxView> = {}) => seen({ w: 3000, h: 3000, hexPx, toScreen: (p) => ({ x: p.x * hexPx / HEX_SIZE, y: p.y * hexPx / HEX_SIZE }), ...over });
    /** Its middle, in hexes from the meeting. */
    const aside = (v: FxView, of = x) => { const b = slip(of, end, v); return Math.round((b.x + b.w / 2 - v.toScreen(of.meet).x) / v.hexPx * 10) / 10; };
    const first = aside(zoomed(72));
    for (let hexPx = 70; hexPx >= 46; hexPx -= 2) expect(aside(zoomed(hexPx))).toBe(first);
    const plate = slip(x, end, zoomed(60));
    expect(meets(slip(x, end, zoomed(61, { plates: [plate] })), plate)).toBe(false);
  });
});
