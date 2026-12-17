// The attack a tap has aimed, published by the map for the phone shell's forecast strip (mobile/trays/ForecastStrip.tsx,
// issue 2112). The map keeps the tap-tap order flow (map/tapOrders.ts) and every forecast it already computes
// (battlePreview.ts); the strip only reads them and gives the order back through `confirm`. Outside the phone shell
// nothing is published and the map's own tile card shows the forecast, as before.
import { create } from 'zustand';
import type { BattleForecast, CityAssaultForecast, CombinedUnitForecast, Hex, PlayerView, UnitView } from '../types';
import type { PartnerForecast } from '../forecastModel';

export interface ForecastAim {
  target: Hex;
  unit: UnitView;
  forecast: BattleForecast;
  ranged: boolean;
  assault: CityAssaultForecast | null;
  combined: CombinedUnitForecast | null;
  partners: readonly PartnerForecast[] | null;
  /** The view with this turn's queued surprise wars in force (`battlePreview.ts` `attackView`, #2099); null: the planning view. */
  view?: PlayerView | null;
  /** The turn the melee route reaches the target (1 = this turn). */
  reachTurns: number | undefined;
  /** City fire destroys the unit before anyone moves: no later attack is promised. */
  doomed: boolean;
  /** A shot this unit can also take at the target (the Keshig). */
  shot: BattleForecast | null;
  /** Why the shot cannot be taken now (no line of sight), said instead of an order. */
  blocked: string | null;
  /** The route's warning (a halt before the attack, city fire on the way). */
  routeWarning: string | null;
  bowNote: string | null;
  /** Give the order, exactly as a second tap on the target does. */
  confirm: () => void;
  /** Put the aim away (the target stays tagged). */
  cancel: () => void;
}

export const useForecastAim = create<{ aim: ForecastAim | null }>(() => ({ aim: null }));
