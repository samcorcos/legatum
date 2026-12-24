// @vitest-environment happy-dom
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, render, screen } from '@testing-library/react';
import { CombinedForecastCard, ForecastCard, ForecastSummary, combinedSummary } from './ForecastCard';
import { combinedAttacksAt, departingFriendlyUnits } from '../map/battlePreview';
import { advisorWhy } from './advisorModel';
import type { BattleForecast, CombinedUnitForecast, Order, PlayerView, UnitView } from '../types';

afterEach(cleanup);

const makeUnit = (id: number, owner: number, kind: UnitView['kind'], q: number, r: number, over: Partial<UnitView> = {}): UnitView => ({
  id,
  owner,
  kind,
  pos: { q, r },
  hp: 100,
  moves_left: 2,
  max_moves: 2,
  fortify: 0,
  strength: 30,
  ranged: kind === 'Archer' || kind === 'Cataphract' ? 28 : 0,
  range: kind === 'Archer' ? 2 : kind === 'Cataphract' ? 1 : 0,
  military: true,
  level: 0,
  goto: null,
  ...over,
} as UnitView);

function makeView(units: UnitView[]): PlayerView {
  const tiles = Array.from({ length: 12 * 12 }, () => ({
    explored: true,
    visible: true,
    terrain: 'Plains' as const,
    ruin: false,
    owner: null,
  }));
  return {
    me: 0,
    team: 0,
    turn: 12,
    width: 12,
    height: 12,
    tiles,
    units,
    aircraft: [],
    cities: [],
    players: [
      { id: 0, name: 'You', faction: 'Mongols', team: 0, is_human: true, alive: true, era: 2, vp: 0, score: 10, cities: 1, army: 10 },
      { id: 1, name: 'Germany', faction: 'Germany', team: 1, is_human: false, alive: true, era: 2, vp: 0, score: 10, cities: 1, army: 10 },
    ],
    diplomacy: {
      met: [0, 1],
      relations: [{ a: 0, b: 1, state: 'War', since_turn: 1 }],
    },
    research: { known: [], current: null, progress: 0 },
  } as unknown as PlayerView;
}

const singleShot: BattleForecast = {
  attacker_strength: { parts: [['Base', 28]], total: 28 },
  defender_strength: { parts: [['Base', 36]], total: 36 },
  win_chance: 0,
  loss_chance: 0,
  expected_damage_to_attacker: 0,
  expected_damage_to_defender: 22,
  attacker_hp: 100,
  defender_hp: 31,
  ranged: true,
};

describe('Combined combat forecast UI (#953)', () => {
  it('renders 4-Keshig 31-HP single ranged wave inside ForecastCard and ForecastSummary', () => {
    const k1 = makeUnit(1, 0, 'Cataphract', 5, 6);
    const enemy = makeUnit(10, 1, 'Musketman', 6, 6, { hp: 31 });
    const view = makeView([k1, enemy]);
    const combined: CombinedUnitForecast = {
      defender: enemy.id,
      defender_owner: 1,
      defender_kind: 'Musketman',
      defender_hp: 31,
      hp_after_ranged: 0,
      hp_after: 0,
      ranged_damage: 88,
      city_fire_damage: 0,
      melee_damage: 0,
      killed_in_ranged: true,
      killed: true,
      total_reply: 0,
      attacks: [1, 2, 3, 4].map((unit) => ({
        unit,
        kind: 'Cataphract',
        attack_kind: 'Ranged',
        hp: 100,
        damage_to_defender: 22,
        damage_to_attacker: 0,
      })),
    };

    render(<ForecastCard forecast={singleShot} ranged view={view} unit={k1} target={enemy.pos} combined={combined} />);
    const block = screen.getByTestId('forecast-combined');
    expect(block.textContent).toContain('Combined (4 attacks)');
    expect(block.textContent).toContain('31 → 0');
    expect(screen.getByTestId('forecast-combined-ranged').textContent).toContain('Ranged wave (4)');
    expect(screen.getByTestId('forecast-combined-outcome').textContent).toContain('Destroyed in ranged wave if it stays in reach');

    cleanup();
    render(<ForecastSummary forecast={singleShot} ranged view={view} unit={k1} target={enemy.pos} combined={combined} />);
    expect(screen.getByTestId('forecast-combined-summary').textContent).toContain('Combined (4 attacks)');
    expect(screen.getByTestId('forecast-combined-summary').textContent).toContain('31 → 0');
  });

  it('shows separate automatic city fire and lethal-volley melee skip cleanly', () => {
    const combined: CombinedUnitForecast = {
      defender: 10,
      defender_owner: 1,
      defender_kind: 'Archer',
      defender_hp: 40,
      hp_after_ranged: 0,
      hp_after: 0,
      ranged_damage: 25,
      city_fire_damage: 20,
      melee_damage: 0,
      killed_in_ranged: true,
      killed: true,
      total_reply: 0,
      attacks: [
        { unit: 1, kind: 'Archer', attack_kind: 'Ranged', hp: 100, damage_to_defender: 25, damage_to_attacker: 0 },
        { unit: 2, kind: 'Spearman', attack_kind: 'Melee', hp: 100, damage_to_defender: 0, damage_to_attacker: 0, skipped_after_lethal_volley: true },
      ],
      city_fire: [{ city: 9, city_name: 'Roma', damage: 20 }],
    };

    const s = combinedSummary(combined);
    expect(s.totalCount).toBe(3);
    expect(s.rows.map((r) => r.key)).toEqual(['ranged', 'city-fire', 'melee']);
    expect(s.rows[1].label).toContain('Roma city fire');
    expect(s.rows[1].note).toBe('(least health in range)');
    expect(s.rows[2].detail).toBe('0 damage');
    expect(s.rows[2].note).toContain('ranged wave already destroys target');
  });

  it('renders standalone CombinedForecastCard when hovering without a selected unit', () => {
    const enemy = makeUnit(10, 1, 'Spearman', 6, 6, { hp: 80 });
    const view = makeView([enemy]);
    const combined: CombinedUnitForecast = {
      defender: 10,
      defender_owner: 1,
      defender_kind: 'Spearman',
      defender_hp: 80,
      hp_after_ranged: 55,
      hp_after: 12,
      ranged_damage: 25,
      city_fire_damage: 0,
      melee_damage: 43,
      killed_in_ranged: false,
      killed: false,
      total_reply: 18,
      attacks: [
        { unit: 1, kind: 'Archer', attack_kind: 'Ranged', hp: 100, damage_to_defender: 25, damage_to_attacker: 0 },
        { unit: 2, kind: 'Spearman', attack_kind: 'Melee', hp: 100, damage_to_defender: 22, damage_to_attacker: 9 },
        { unit: 3, kind: 'Spearman', attack_kind: 'Melee', hp: 100, damage_to_defender: 21, damage_to_attacker: 9 },
      ],
    };

    const shown = render(<CombinedForecastCard combined={combined} view={view} />);
    expect(screen.getByTestId('forecast-combined-card')).toBeTruthy();
    expect(screen.getByTestId('forecast-combined-hp').textContent).toBe('Spearman (Germany): health 80 → 12');
    expect(screen.getByTestId('forecast-combined-headline').textContent).toContain('survives');
    expect(screen.getByTestId('forecast-combined-melee').textContent).toContain('reply −18 split');
    // An empire you haven't met (#2805).
    const stranger = { ...view, diplomacy: { ...view.diplomacy, met: [0], relations: [] } };
    shown.rerender(<CombinedForecastCard combined={combined} view={stranger} />);
    expect(screen.getByTestId('forecast-combined-hp').textContent).toBe('Spearman (Unknown empire): health 80 → 12');
  });

  it('collects queued air/ranged/reachable melee attacks and reuses attack advisor lesson for a second attack', () => {
    const u1 = makeUnit(1, 0, 'Archer', 4, 6);
    const u2 = makeUnit(2, 0, 'Spearman', 5, 6);
    const far = makeUnit(3, 0, 'Spearman', 0, 0);
    const enemy = makeUnit(10, 1, 'Spearman', 6, 6);
    const view = makeView([u1, u2, far, enemy]);
    const orders: Order[] = [
      { type: 'RangedAttack', unit: u1.id, target: enemy.pos },
      { type: 'MoveUnit', unit: far.id, to: enemy.pos },
    ];

    const collected = combinedAttacksAt(view, enemy.pos, orders, { unit: u2.id, kind: 'Melee' });
    expect(collected).toEqual([
      { unit: u1.id, kind: 'Ranged' },
      { unit: u2.id, kind: 'Melee' },
    ]);

    const whySurvive = advisorWhy(
      { type: 'MoveUnit', unit: u2.id, to: enemy.pos },
      view,
      undefined,
      u2,
      () => ({ ...singleShot, win_chance: 0 }),
      orders,
    );
    expect(whySurvive).toContain('survives this attack alone');
    expect(whySurvive).toContain('combined forecast');
    expect(whySurvive).not.toMatch(/hover/i);

    const whyKill = advisorWhy(
      { type: 'MoveUnit', unit: u2.id, to: enemy.pos },
      view,
      undefined,
      u2,
      () => ({ ...singleShot, win_chance: 100 }),
      orders,
    );
    expect(whyKill).toContain('This attack alone destroys the target');
    expect(whyKill).toContain('combined forecast');
    expect(whyKill).not.toMatch(/hover/i);

    const whyNoOdds = advisorWhy(
      { type: 'MoveUnit', unit: u2.id, to: enemy.pos },
      view,
      undefined,
      u2,
      undefined,
      orders,
    );
    expect(whyNoOdds).toContain('combined forecast');
    expect(whyNoOdds).not.toMatch(/hover/i);
  });

  it('qualifies air-supported combined forecasts as assuming the air strikes get through', () => {
    const combined: CombinedUnitForecast = {
      defender: 10,
      defender_owner: 1,
      defender_kind: 'Tank',
      defender_hp: 90,
      hp_after_ranged: 30,
      hp_after: 0,
      ranged_damage: 60,
      city_fire_damage: 0,
      melee_damage: 35,
      killed_in_ranged: false,
      killed: true,
      total_reply: 14,
      attacks: [
        { unit: 1, kind: 'Bomber', attack_kind: 'Air', hp: 100, damage_to_defender: 30, damage_to_attacker: 0 },
        { unit: 2, kind: 'Bomber', attack_kind: 'Air', hp: 100, damage_to_defender: 30, damage_to_attacker: 0 },
        { unit: 3, kind: 'Tank', attack_kind: 'Melee', hp: 100, damage_to_defender: 35, damage_to_attacker: 14 },
      ],
    };
    const s = combinedSummary(combined);
    expect(s.outcome).toContain('if the air strikes get through');
    expect(s.rows[0].label).toBe('Air strike wave (2)');
    expect(s.rows[1].note).toBe('(reply −14)');
  });

  it('forwards confirmed MoveUnitPath detour waypoints and excludes multi-turn adjacent detours', () => {
    const horse = makeUnit(1, 0, 'Horseman', 7, 6, { moves_left: 0, max_moves: 3 });
    const slow = makeUnit(2, 0, 'Spearman', 5, 6, { moves_left: 0, max_moves: 2 });
    const enemy = makeUnit(10, 1, 'Spearman', 6, 6);
    const view = makeView([horse, slow, enemy]);
    const detourPath = [{ q: 7, r: 5 }, enemy.pos];
    const orders: Order[] = [
      { type: 'MoveUnitPath', unit: horse.id, to: enemy.pos, path: detourPath },
      // Adjacent 2-move unit taking a 3-step detour cannot finish on the coming turn.
      { type: 'MoveUnitPath', unit: slow.id, to: enemy.pos, path: [{ q: 5, r: 7 }, { q: 6, r: 7 }, enemy.pos] },
    ];

    const collected = combinedAttacksAt(view, enemy.pos, orders);
    expect(collected).toEqual([{ unit: horse.id, kind: 'Melee', path: detourPath }]);

    // Hovering the same unit on its already-confirmed detour target preserves the stored path.
    const hoveredSame = combinedAttacksAt(view, enemy.pos, orders, { unit: horse.id, kind: 'Melee' });
    expect(hoveredSame[hoveredSame.length - 1]).toEqual({ unit: horse.id, kind: 'Melee', path: detourPath });

    // Hovering an adjacent unit whose confirmed MoveUnitPath detour cannot reach this turn must
    // not re-inject a pathless direct melee attack.
    const hoveredUnreachableDetour = combinedAttacksAt(view, enemy.pos, orders, { unit: slow.id, kind: 'Melee' });
    expect(hoveredUnreachableDetour).toEqual([{ unit: horse.id, kind: 'Melee', path: detourPath }]);

    // Switching attack mode (e.g. Ranged hover over a queued Melee detour) still replaces without path.
    const hoveredRanged = combinedAttacksAt(view, enemy.pos, orders, { unit: horse.id, kind: 'Ranged' });
    expect(hoveredRanged[hoveredRanged.length - 1]).toEqual({ unit: horse.id, kind: 'Ranged' });
  });

  it('aligns selected unit headline retaliation with combined contact rounds instead of splitting across staggered partners', () => {
    const r1 = makeUnit(1, 0, 'Spearman', 5, 6, { hp: 100 });
    const r2 = makeUnit(2, 0, 'Horseman', 8, 6, { hp: 15, moves_left: 3, max_moves: 3 });
    const enemy = makeUnit(10, 1, 'Spearman', 6, 6, { hp: 100 });
    const view = makeView([r1, r2, enemy]);
    const meleeForecast: BattleForecast = {
      ...singleShot,
      ranged: false,
      attacker_hp: 15,
      defender_hp: 100,
      expected_damage_to_defender: 28,
      expected_damage_to_attacker: 30,
      loss_chance: 100,
    };
    const partnerForecast: BattleForecast = {
      ...singleShot,
      ranged: false,
      attacker_hp: 100,
      defender_hp: 100,
      expected_damage_to_defender: 30,
      expected_damage_to_attacker: 30,
      loss_chance: 0,
    };
    const combined: CombinedUnitForecast = {
      defender: enemy.id,
      defender_owner: 1,
      defender_kind: 'Spearman',
      defender_hp: 100,
      hp_after_ranged: 100,
      hp_after: 38,
      ranged_damage: 0,
      city_fire_damage: 0,
      melee_damage: 62,
      killed_in_ranged: false,
      killed: false,
      total_reply: 30,
      attacks: [
        { unit: r1.id, kind: 'Spearman', attack_kind: 'Melee', hp: 100, damage_to_defender: 30, damage_to_attacker: 30 },
        { unit: r2.id, kind: 'Horseman', attack_kind: 'Melee', hp: 15, damage_to_defender: 32, damage_to_attacker: 0 },
      ],
    };

    // Late-round attacker (r2, 15 HP): combined gives 0 reply, so headline must NOT show a loss/injury.
    render(
      <ForecastCard
        forecast={meleeForecast}
        ranged={false}
        view={view}
        unit={r2}
        target={enemy.pos}
        partners={[{ unit: r1.id, forecast: partnerForecast }]}
        combined={combined}
      />,
    );
    expect(screen.getByTestId('forecast-headline').textContent).not.toContain('destroyed');
    expect(screen.getByTestId('forecast-outcome').textContent).toContain('you lose no health');
    expect(screen.getByTestId('forecast-counter-split').textContent).toContain('0 health in reply');

    // Solo round-1 attacker (r1) with a round-2 partner: headline must show full 30 counterattack, not a split.
    cleanup();
    render(
      <ForecastCard
        forecast={partnerForecast}
        ranged={false}
        view={view}
        unit={r1}
        target={enemy.pos}
        partners={[{ unit: r2.id, forecast: meleeForecast }]}
        combined={combined}
      />,
    );
    expect(screen.getByTestId('forecast-counter-split').textContent).toContain('full counterattack (30 health)');
  });

  it('shows pre-contact city-fire destruction instead of survival or spent-reply copy', () => {
    const doomed = makeUnit(1, 0, 'Spearman', 5, 6, { hp: 5 });
    const survivor = makeUnit(2, 0, 'Spearman', 6, 5, { hp: 100 });
    const enemy = makeUnit(10, 1, 'Spearman', 6, 6, { hp: 100 });
    const view = makeView([doomed, survivor, enemy]);
    const doomedForecast: BattleForecast = {
      ...singleShot,
      ranged: false,
      attacker_hp: 5,
      defender_hp: 100,
      expected_damage_to_defender: 20,
      expected_damage_to_attacker: 30,
      loss_chance: 100,
    };
    const combined: CombinedUnitForecast = {
      defender: enemy.id,
      defender_owner: 1,
      defender_kind: 'Spearman',
      defender_hp: 100,
      hp_after_ranged: 100,
      hp_after: 70,
      ranged_damage: 0,
      city_fire_damage: 0,
      melee_damage: 30,
      killed_in_ranged: false,
      killed: false,
      total_reply: 30,
      attacks: [
        {
          unit: doomed.id,
          kind: 'Spearman',
          attack_kind: 'Melee',
          hp: 5,
          damage_to_defender: 0,
          damage_to_attacker: 0,
          damage_before_contact: 5,
          killed_before_contact: true,
        },
        {
          unit: survivor.id,
          kind: 'Spearman',
          attack_kind: 'Melee',
          hp: 100,
          damage_to_defender: 30,
          damage_to_attacker: 30,
        },
      ],
    };

    render(
      <ForecastCard
        forecast={doomedForecast}
        ranged={false}
        view={view}
        unit={doomed}
        target={enemy.pos}
        combined={combined}
      />,
    );
    expect(screen.getByTestId('forecast-headline').textContent).toContain('will be destroyed');
    expect(screen.getByTestId('forecast-outcome').textContent).toContain('city fire');
    expect(screen.getByTestId('forecast-outcome').textContent).toContain('−5 health');
    expect(screen.getByTestId('forecast-attacker-hp').textContent).toContain('lost');
    expect(screen.getByTestId('forecast-counter-split').textContent).toContain('city fire destroys this unit');
    expect(screen.getByTestId('forecast-counter-split').textContent).not.toContain('earlier contact round');

    cleanup();
    render(
      <ForecastSummary
        forecast={doomedForecast}
        ranged={false}
        view={view}
        unit={doomed}
        target={enemy.pos}
        combined={combined}
      />,
    );
    expect(screen.getByTestId('forecast-summary').textContent).toContain('will be destroyed');
    expect(screen.getByTestId('forecast-summary').textContent).toContain('lost');
  });

  it('does not present standalone melee hit as part of combined result on a skipped-after-lethal row', () => {
    const archer = makeUnit(1, 0, 'Archer', 4, 6, { hp: 100 });
    const melee = makeUnit(2, 0, 'Spearman', 5, 6, { hp: 100 });
    const enemy = makeUnit(10, 1, 'Spearman', 6, 6, { hp: 40 });
    const view = makeView([archer, melee, enemy]);
    const meleeForecast: BattleForecast = {
      ...singleShot,
      ranged: false,
      attacker_hp: 100,
      defender_hp: 40,
      expected_damage_to_defender: 28,
      expected_damage_to_attacker: 22,
      loss_chance: 0,
    };
    const combined: CombinedUnitForecast = {
      defender: enemy.id,
      defender_owner: 1,
      defender_kind: 'Spearman',
      defender_hp: 40,
      hp_after_ranged: 0,
      hp_after: 0,
      ranged_damage: 45,
      city_fire_damage: 0,
      melee_damage: 0,
      killed_in_ranged: true,
      killed: true,
      total_reply: 0,
      attacks: [
        { unit: archer.id, kind: 'Archer', attack_kind: 'Ranged', hp: 100, damage_to_defender: 45, damage_to_attacker: 0 },
        {
          unit: melee.id,
          kind: 'Spearman',
          attack_kind: 'Melee',
          hp: 100,
          damage_to_defender: 0,
          damage_to_attacker: 0,
          skipped_after_lethal_volley: true,
        },
      ],
    };

    render(
      <ForecastCard
        forecast={meleeForecast}
        ranged={false}
        view={view}
        unit={melee}
        target={enemy.pos}
        combined={combined}
      />,
    );
    expect(screen.getByTestId('forecast-headline').textContent).toContain('Earlier attacks destroy');
    expect(screen.getByTestId('forecast-outcome').textContent).toContain('does not fight');
    expect(screen.getByTestId('forecast-outcome').textContent).not.toContain('28');
    expect(screen.getByTestId('forecast-counter-split').textContent).toContain('does not fight');
  });

  it('identifies departing friendly units without counting adjacent attacks in place', () => {
    const hopper = makeUnit(1, 0, 'Horseman', 3, 6, { moves_left: 3, max_moves: 3 });
    const departing = makeUnit(2, 0, 'Spearman', 4, 6);
    const adjacentAttacker = makeUnit(3, 0, 'Spearman', 5, 6);
    const enemy = makeUnit(10, 1, 'Spearman', 6, 6);
    const view = makeView([hopper, departing, adjacentAttacker, enemy]);
    const orders: Order[] = [
      { type: 'MoveUnitPath', unit: hopper.id, to: enemy.pos, path: [{ q: 4, r: 6 }, { q: 5, r: 6 }, enemy.pos] },
      { type: 'MoveUnit', unit: departing.id, to: { q: 4, r: 5 } },
      { type: 'MoveUnit', unit: adjacentAttacker.id, to: enemy.pos },
    ];
    expect(departingFriendlyUnits(view, orders)).toEqual([hopper.id, departing.id]);
  });

  it('aligns ForecastCard and ForecastSummary headlines with combined destruction for both selections on a 58-HP defender', () => {
    const wave1 = makeUnit(1, 0, 'Spearman', 5, 6, { hp: 100 });
    const horseman = makeUnit(2, 0, 'Horseman', 8, 6, { hp: 100, moves_left: 3, max_moves: 3 });
    const enemy = makeUnit(10, 1, 'Spearman', 6, 6, { hp: 58 });
    const view = makeView([wave1, horseman, enemy]);
    const wave1Forecast: BattleForecast = {
      ...singleShot,
      ranged: false,
      attacker_hp: 100,
      defender_hp: 58,
      win_chance: 0,
      loss_chance: 0,
      expected_damage_to_defender: 30,
      expected_damage_to_attacker: 30,
    };
    const horseForecast: BattleForecast = {
      ...singleShot,
      ranged: false,
      attacker_hp: 100,
      defender_hp: 58,
      win_chance: 0,
      loss_chance: 0,
      expected_damage_to_defender: 28,
      expected_damage_to_attacker: 30,
    };
    const combined: CombinedUnitForecast = {
      defender: enemy.id,
      defender_owner: 1,
      defender_kind: 'Spearman',
      defender_hp: 58,
      hp_after_ranged: 58,
      hp_after: 0,
      ranged_damage: 0,
      city_fire_damage: 0,
      melee_damage: 61,
      killed_in_ranged: false,
      killed: true,
      total_reply: 30,
      attacks: [
        { unit: wave1.id, kind: 'Spearman', attack_kind: 'Melee', hp: 100, damage_to_defender: 30, damage_to_attacker: 30 },
        { unit: horseman.id, kind: 'Horseman', attack_kind: 'Melee', hp: 100, damage_to_defender: 31, damage_to_attacker: 0 },
      ],
    };

    // Selection 1: first Spearman (deals 30, takes 30; later Horseman lands the finishing blow).
    render(
      <ForecastCard
        forecast={wave1Forecast}
        ranged={false}
        view={view}
        unit={wave1}
        target={enemy.pos}
        combined={combined}
      />,
    );
    expect(screen.getByTestId('forecast-headline').textContent).toBe('Queued attacks destroy the Spearman if it stays in reach');
    expect(screen.getByTestId('forecast-headline').textContent).not.toContain('You will destroy');
    expect(screen.getByTestId('forecast-outcome').textContent).toBe('This attack deals 30 damage; you lose 30 health.');
    expect(screen.getByTestId('forecast-outcome').textContent).not.toContain('up to');
    expect(screen.getByTestId('forecast-defender-hp').textContent).toContain('58 → 0');
    expect(screen.getByTestId('forecast-defender-hp').textContent).not.toContain('58 → 28');
    expect(screen.queryByTestId('forecast-aftermath')).toBeNull();
    expect(screen.getByTestId('forecast-combined-outcome').textContent).toContain('Destroyed if it stays in reach');

    cleanup();
    render(
      <ForecastSummary
        forecast={wave1Forecast}
        ranged={false}
        view={view}
        unit={wave1}
        target={enemy.pos}
        combined={combined}
      />,
    );
    expect(screen.getByTestId('forecast-summary').textContent).toContain('Queued attacks destroy the Spearman if it stays in reach');
    expect(screen.getByTestId('forecast-summary').textContent).not.toContain('You will destroy');
    expect(screen.getByTestId('forecast-summary').textContent).toContain('This attack deals 30 damage; you lose 30 health.');
    expect(screen.getByTestId('forecast-summary').textContent).toContain('58 → 0');
    expect(screen.getByTestId('forecast-summary').textContent).not.toContain('58 → 28');
    expect(screen.queryByTestId('forecast-aftermath')).toBeNull();
    expect(screen.getByTestId('forecast-combined-summary').textContent).toContain('58 → 0');

    // Selection 2: later Horseman (31 raw potential vs 28 remaining after wave 1, 0 reply).
    cleanup();
    render(
      <ForecastCard
        forecast={horseForecast}
        ranged={false}
        view={view}
        unit={horseman}
        target={enemy.pos}
        combined={combined}
      />,
    );
    expect(screen.getByTestId('forecast-headline').textContent).toBe('Queued attacks destroy the Spearman if it stays in reach');
    expect(screen.getByTestId('forecast-headline').textContent).not.toContain('Both units survive');
    expect(screen.getByTestId('forecast-outcome').textContent).toContain('This attack can deal up to 31 damage; you lose no health.');
    expect(screen.getByTestId('forecast-defender-hp').textContent).toContain('58 → 0');
    expect(screen.getByTestId('forecast-defender-hp').textContent).not.toContain('58 → 27');
    expect(screen.getByTestId('forecast-combined-outcome').textContent).toContain('Destroyed if it stays in reach');

    cleanup();
    render(
      <ForecastSummary
        forecast={horseForecast}
        ranged={false}
        view={view}
        unit={horseman}
        target={enemy.pos}
        combined={combined}
      />,
    );
    expect(screen.getByTestId('forecast-summary').textContent).toContain('Queued attacks destroy the Spearman if it stays in reach');
    expect(screen.getByTestId('forecast-summary').textContent).not.toContain('Both units survive');
    expect(screen.getByTestId('forecast-summary').textContent).toContain('This attack can deal up to 31 damage; you lose no health.');
    expect(screen.getByTestId('forecast-summary').textContent).not.toContain('58 → 27');
    expect(screen.getByTestId('forecast-combined-summary').textContent).toContain('58 → 0');
  });

  it('reuses air-strike conditional wording in the selected-unit headline for air-supported lethal combined attacks', () => {
    const tank = makeUnit(3, 0, 'Tank', 5, 6, { hp: 100 });
    const enemy = makeUnit(10, 1, 'Tank', 6, 6, { hp: 90 });
    const view = makeView([tank, enemy]);
    const tankForecast: BattleForecast = {
      ...singleShot,
      ranged: false,
      attacker_hp: 100,
      defender_hp: 90,
      win_chance: 0,
      loss_chance: 0,
      expected_damage_to_defender: 35,
      expected_damage_to_attacker: 14,
    };
    const combined: CombinedUnitForecast = {
      defender: enemy.id,
      defender_owner: 1,
      defender_kind: 'Tank',
      defender_hp: 90,
      hp_after_ranged: 30,
      hp_after: 0,
      ranged_damage: 60,
      city_fire_damage: 0,
      melee_damage: 35,
      killed_in_ranged: false,
      killed: true,
      total_reply: 14,
      attacks: [
        { unit: 1, kind: 'Bomber', attack_kind: 'Air', hp: 100, damage_to_defender: 30, damage_to_attacker: 0 },
        { unit: 2, kind: 'Bomber', attack_kind: 'Air', hp: 100, damage_to_defender: 30, damage_to_attacker: 0 },
        { unit: tank.id, kind: 'Tank', attack_kind: 'Melee', hp: 100, damage_to_defender: 35, damage_to_attacker: 14 },
      ],
    };

    render(
      <ForecastCard
        forecast={tankForecast}
        ranged={false}
        view={view}
        unit={tank}
        target={enemy.pos}
        combined={combined}
      />,
    );
    expect(screen.getByTestId('forecast-headline').textContent).toBe(
      'Queued attacks destroy the Panzer if the air strikes get through and it stays in reach',
    );
    expect(screen.getByTestId('forecast-outcome').textContent).toContain('This attack can deal up to 35 damage; you lose 14 health.');
    expect(screen.getByTestId('forecast-defender-hp').textContent).toContain('90 → 0');
    expect(screen.queryByTestId('forecast-aftermath')).toBeNull();
  });

  it('keeps the Air Defence interception headline and leaves ending health to the conditional combined forecast when other attacks are queued', () => {
    const bomber = makeUnit(1, 0, 'Bomber', 2, 6, { hp: 100 });
    const tank = makeUnit(3, 0, 'Tank', 5, 6, { hp: 100 });
    const enemy = makeUnit(10, 1, 'Tank', 6, 6, { hp: 90 });
    const view = makeView([bomber, tank, enemy]);
    const interceptedForecast: BattleForecast = {
      ...singleShot,
      ranged: true,
      attacker_hp: 100,
      defender_hp: 90,
      win_chance: 0,
      loss_chance: 0,
      expected_damage_to_defender: 30,
      expected_damage_to_attacker: 0,
      air_defence: {
        interceptor_strength: 40,
        striker_strength: 30,
        expected_damage_to_attacker: 18,
        loss_chance: 0,
      },
    };
    const combined: CombinedUnitForecast = {
      defender: enemy.id,
      defender_owner: 1,
      defender_kind: 'Tank',
      defender_hp: 90,
      hp_after_ranged: 60,
      hp_after: 25,
      ranged_damage: 30,
      city_fire_damage: 0,
      melee_damage: 35,
      killed_in_ranged: false,
      killed: false,
      total_reply: 14,
      attacks: [
        { unit: bomber.id, kind: 'Bomber', attack_kind: 'Air', hp: 100, damage_to_defender: 30, damage_to_attacker: 0 },
        { unit: tank.id, kind: 'Tank', attack_kind: 'Melee', hp: 100, damage_to_defender: 35, damage_to_attacker: 14 },
      ],
    };

    render(
      <ForecastCard
        forecast={interceptedForecast}
        ranged
        view={view}
        unit={bomber}
        target={enemy.pos}
        combined={combined}
      />,
    );
    expect(screen.getByTestId('forecast-headline').textContent).toBe('Air Defence stops the strike');
    expect(screen.getByTestId('forecast-outcome').textContent).toContain('loses 18 health');
    expect(screen.getByTestId('forecast-defender-hp').textContent).toBe('Health 90');
    expect(screen.getByTestId('forecast-defender-hp').textContent).not.toContain('90 → 90');
    expect(screen.getByTestId('forecast-combined').textContent).toContain('90 → 25');
    expect(screen.getByTestId('forecast-combined-outcome').textContent).toContain('if the air strike gets through and it stays in reach');

    cleanup();
    render(
      <ForecastSummary
        forecast={interceptedForecast}
        ranged
        view={view}
        unit={bomber}
        target={enemy.pos}
        combined={combined}
      />,
    );
    expect(screen.getByTestId('forecast-summary').textContent).toContain('Air Defence stops the strike');
    expect(screen.getByTestId('forecast-summary').textContent).toContain('100 → 82');
    expect(screen.getByTestId('forecast-summary').textContent).not.toContain('90 → 90');
    expect(screen.getByTestId('forecast-combined-summary').textContent).toContain('90 → 25');
    expect(screen.getByTestId('forecast-combined-summary').textContent).toContain('if the air strike gets through and it stays in reach');
  });
});
