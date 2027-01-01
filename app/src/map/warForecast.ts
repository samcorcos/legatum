// Forecasts for the whole planned turn, for the aircraft picker, the hangar's target list and the advisor.
import { airDefenceSpent, teammateMayMeetDefence } from '../airWing';
import { afterOrderedHits } from '../bombard';
import type { GameClient } from '../client';
import { queuedWarTeams, withQueuedWars } from '../diplomacy';
import { hexEq } from '../hex';
import type { AttackMode, BattleForecast, Hex, Order, PendingPromotion, PlayerView } from '../types';
import { assaultAlongside, strikePlan } from './battlePreview';

type Forecast = (unit: number, at: Hex, mode: AttackMode, pending?: PendingPromotion[]) => BattleForecast | null;

/** This turn's queued surprise wars count as War (#2099) in the core's forecast (`pendingWars`), as in the map's hover
 * and the forecast cards. Without it a target of a War declared this turn has no forecast.
 * An aircraft's strike also counts your other strikes (`errors`: the refused orders, which don't count): one Air Defence
 * stops only one of them (#2509). */
export function warForecast(client: Pick<GameClient, 'forecast'> & Partial<Pick<GameClient, 'assault'>>, view: PlayerView, orders: readonly Order[], errors: readonly { index: number }[] = []): { forecast: Forecast } {
  const wars = queuedWarTeams(view, orders);
  const accepted = orders.filter((_, index) => !errors.some((e) => e.index === index));
  return {
    forecast: (unit, at, mode, pending) => {
      let f = wars.length > 0 ? client.forecast(view.me, unit, at, mode, pending, wars) : client.forecast(view.me, unit, at, mode, pending);
      // Over a garrison the card shows two health bars, and your other attacks change what is left of any city: the card needs
      // the whole fight (#5029).
      if (f && client.assault && view.aircraft?.some((a) => a.id === unit) && view.cities.some((c) => hexEq(c.pos, at))) {
        // A War declared this turn is on when your units move.
        const { alongside: queue, movement } = strikePlan(withQueuedWars(view, wars), unit, at, orders, errors);
        if (queue.some((a) => a.unit !== unit) || view.units.some((u) => u.military && hexEq(u.pos, at))) {
          const pooled = client.assault(view.me, unit, at, mode, queue, pending, wars, movement);
          if (pooled) f = { ...f, air_assault: pooled, liberated_to: pooled.liberated_to };
        }
      }
      if (!f) return f;
      // Shots and strikes already ordered on an empty fallen city leave this one fewer people to hit (#4380).
      f = afterOrderedHits(f, view, accepted, unit, at);
      // The same past a garrison at 0 health and 0 Walls. The core's pooled fight says what your other attacks leave: if they
      // kill the garrison, this strike finds an empty city and can only kill population (`liberated_to` still says who gets it back).
      const city = view.cities.find((c) => hexEq(c.pos, at));
      if (client.assault && city && city.hp <= 0 && (city.walls_hp ?? 0) <= 0 && f.garrison
        && view.aircraft?.some((a) => a.id === unit)) {
        const others = assaultAlongside(view, unit, at, orders, errors).filter((a) => a.unit !== unit && a.mode === 'Ranged');
        const pooled = others.length === 0 ? null
          : wars.length > 0 ? client.assault(view.me, others[0].unit, at, 'Ranged', others, pending, wars) : client.assault(view.me, others[0].unit, at, 'Ranged', others, pending);
        if (pooled?.garrison && pooled.garrison.hp_after <= 0) {
          const { population } = city;
          const earlier = (pooled.shares ?? []).reduce((n, s) => n + (s.population ?? 0), 0);
          f = { ...f, spill: undefined, bombard: { population, population_lost: population - earlier > 1 ? 1 : 0, ...(earlier > 0 ? { earlier } : {}) } };
        }
      }
      if (!f.air_defence) return f;
      const teammate = teammateMayMeetDefence(view, unit, at) || undefined;
      if (airDefenceSpent(view, accepted, unit, at)) return { ...f, air_defence: undefined, air_defence_spent: true, air_defence_teammate: teammate };
      // The core still says what a strike that lands would do to a fallen city's people: a stopped one does nothing.
      // A strike that may still get through keeps them aside (`landed`), for the list that says both outcomes (#2539).
      return { ...f, bombard: undefined, spill: undefined, air_defence_teammate: teammate, landed: teammate && (f.bombard || f.spill) ? { bombard: f.bombard, spill: f.spill } : undefined };
    },
  };
}
