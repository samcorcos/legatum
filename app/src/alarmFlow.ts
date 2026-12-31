// The alarm queue a turn leaves (a war declared on you, a treaty broken, a lost city, a team nearing victory), as the
// leader screen (`celebrate/AlarmScreen.tsx`) steps through it. Which alarms are up, closing one (and centring the map on its place), closing
// them all, and the one primary each leads with. The words are `celebrate/alarms.ts`.
import { useMemo } from 'react';
import { holdAlarm, nearAlarm, alarmFocus, type Alarm } from './celebrate/alarms';
import { useStoryWaits } from './celebrate/FightStrip';
import { useCelebration } from './celebrate/MomentLane';
import { contextFromViews, formatEvent, victoryNearLine } from './format';
import { headNameIfMet } from './empires';
import { joinButtonLabel, rivalWin } from './rivalWin';
import { pendingAlarms, useGame } from './store';
import type { Hex, Order, PlayerView, TeamId } from './types';
import { openDeclareWar, openJoinCoalition, useCoalitionAllies } from './warPrompt';

/**
 * The alarms up for the seat in play: the turn's pending ones, else a victory-hold card reopened from its report line.
 * The turn's own wait for your fights (#2241): a full-screen "Lugano has fallen" over the queue hid the fight that took it.
 * They also wait for first contact with an empire they name (#4450).
 */
export function useAlarmQueue(): { alarms: Alarm[]; pending: Alarm[]; view: PlayerView | null } {
  const report = useGame((s) => s.report);
  const seat = useGame((s) => s.seat);
  const alarmSeen = useGame((s) => s.alarmSeen);
  const alarmStep = useGame((s) => s.alarmStep);
  const views = useGame((s) => s.views);
  const pending = useMemo(() => pendingAlarms({ report, seat, alarmSeen, alarmStep, views }), [report, seat, alarmSeen, alarmStep, views]);
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  const reopen = useGame((s) => s.holdReopen);
  const fightsFirst = useStoryWaits();
  const { greeting } = useCelebration();
  const alarms = useMemo<Alarm[]>(() => {
    if (pending.length && (fightsFirst || greeting)) return [];
    if (pending.length || !reopen || !view) return pending;
    if (reopen.near) return [nearAlarm(view, reopen, victoryNearLine(reopen, contextFromViews(null, view)))];
    const line = formatEvent({ type: 'VictoryHoldStarted', team: reopen.team, vp: reopen.vp, target: reopen.target, turns_needed: reopen.turnsNeeded }, contextFromViews(null, view));
    return [holdAlarm(view, reopen, line)];
  }, [pending, reopen, view, fightsFirst, greeting]);
  return { alarms, pending, view };
}

/**
 * Close the alarm on top as an ordinary Continue step (the next alarm or any queued `holdReopen` shows):
 * - While pending alarms remain (`pendingCount > 0`): advances `alarmStep`/`alarmSeen` and preserves `holdReopen`.
 * - Dismissing a reopened hold card itself (`pendingCount === 0`): clears `holdReopen`.
 * Explicit map jumps use `dismissAlarmsToMap` so intent is never inferred from whether a hex exists.
 */
export function closeAlarm(pendingCount: number): void {
  const game = useGame.getState();
  const seat = game.seat;
  if (pendingCount) {
    const step = (game.alarmStep[seat] ?? 0) + 1;
    const total = game.report?.alarms?.[seat]?.length ?? 0;
    const alarmSeen = step >= total && !game.alarmSeen.includes(seat) ? [...game.alarmSeen, seat] : game.alarmSeen;
    game.set({ alarmStep: { ...game.alarmStep, [seat]: step }, alarmSeen });
  } else {
    game.set({ holdReopen: null });
  }
}

/** Close every alarm queued this turn (and any queued `holdReopen`) at once: one Escape always returns the player to the turn. */
export function dismissAllAlarms(pendingCount: number): void {
  const game = useGame.getState();
  const seat = game.seat;
  if (pendingCount) {
    const total = game.report?.alarms?.[seat]?.length ?? 0;
    const alarmSeen = game.alarmSeen.includes(seat) ? game.alarmSeen : [...game.alarmSeen, seat];
    game.set({ alarmStep: { ...game.alarmStep, [seat]: total }, alarmSeen, holdReopen: null });
  } else {
    game.set({ holdReopen: null });
  }
}

/** Dismiss all queued alarms and `holdReopen`, close any open report, and jump the map to `to`. */
export function dismissAlarmsToMap(pendingCount: number, to: Hex): void {
  dismissAllAlarms(pendingCount);
  const game = useGame.getState();
  game.set({ reportOpen: false });
  game.jumpTo(to);
}

/** Dismiss all queued alarms and `holdReopen`, then open the Victory Race. */
export function openRaceFromAlarm(pendingCount: number): void {
  dismissAllAlarms(pendingCount);
  useGame.getState().set({ vpExpanded: true, reportOpen: false });
}

export interface AlarmPrimary {
  label: string;
  /** Red: the button itself is hostile (Declare War, Declare War and join). */
  hostile: boolean;
  act(): void;
}

/**
 * The alarm's one primary. Against a rival close to winning: Declare War and join when others already fight it and you may
 * ally with them, else Declare War when it is legal (the war plate confirms it), else the race (always, once its hold has ended). Otherwise Continue when
 * more alarms wait, Show the lost city, Show on map for a war on you with a known target, or Continue otherwise.
 */
export function useAlarmPrimary(view: PlayerView | null, alarms: readonly Alarm[], pendingCount: number): AlarmPrimary | null {
  const top = alarms[0];
  const stance = (top?.hold ?? top?.near)?.stance;
  const rival = view && top && (top.kind === 'victoryHold' || top.kind === 'victoryNear') && stance === 'rival' && top.hold?.held !== 0 ? rivalWin(view, top.team) : null;
  const canDeclare = !!rival?.declare && 'action' in rival.declare;
  const allies = useCoalitionAllies(view, rival ?? null);
  const orders = useGame((s) => s.orders[s.seat] ?? []) as Order[];
  if (!view || !top) return null;
  const race = top.kind === 'victoryHold' || top.kind === 'victoryNear';
  const mapTarget = pendingCount === 1 && (top.kind === 'cityLost' || top.kind === 'war')
    ? alarmFocus(view, [top, ...(top.coalition ?? [])])
    : null;
  const act = () => {
    if (canDeclare && allies.length) { closeAlarm(pendingCount); return openJoinCoalition(view, top.team, allies); }
    if (canDeclare) { closeAlarm(pendingCount); return openDeclareWar(view, top.team); }
    if (race) return openRaceFromAlarm(pendingCount);
    if (mapTarget) return dismissAlarmsToMap(pendingCount, mapTarget);
    closeAlarm(pendingCount);
  };
  const label = canDeclare && allies.length ? joinButtonLabel(view, top.team, allies, orders) : canDeclare ? `Declare War on ${headNameIfMet(view, top.team)}`
    : race ? 'See the race' : top.kind === 'peaceImposed' ? 'Accept the terms' : mapTarget ? (top.kind === 'cityLost' ? `Show ${top.city!.name}` : 'Show on map') : 'Continue';
  return { label, hostile: canDeclare, act };
}

/** The empire whose diplomacy an alarm's quiet link opens (none for a lost city, imposed terms or a race alarm). */
export const alarmDiplomacyTeam = (a: Alarm): TeamId | null => (a.kind === 'cityLost' || a.kind === 'peaceImposed' || a.kind === 'victoryHold' || a.kind === 'victoryNear' ? null : a.team);
