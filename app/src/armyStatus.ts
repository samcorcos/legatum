// What one of your units is doing this turn, in a word or two ("Idle", "Fortified", "Upgrade queued"): the Army
// overview's status column (ui/ArmyOverview.tsx) and the phone's Army list (mobile/pages/EmpireListPage.tsx) both say it
// from here. No JSX.
import { pendingAirOrder, pendingUnitOrder } from './orders';
import type { AircraftView, Order, UnitView } from './types';

export function unitStatus(u: UnitView, orders: Order[]): string {
  const pending = pendingUnitOrder(orders, u.id);
  return pending?.type === 'UpgradeUnit' ? 'Upgrade queued' : pending ? 'Order queued'
    : u.occupation_lock != null ? 'Locked' : u.standing_order === 'Heal' ? 'Healing'
    : u.standing_order === 'AutoFire' ? 'Auto-fire' : u.standing_order === 'Sleep' || u.fortify > 0 ? 'Fortified'
    : u.automation ? 'Automated' : u.goto ? 'Moving' : 'Idle';
}

export function aircraftStatus(plane: Pick<AircraftView, 'id'>, orders: Order[]): string {
  const pending = pendingAirOrder(orders, plane.id);
  return pending?.type === 'UpgradeAircraft' ? 'Upgrade queued' : pending ? 'Order queued' : 'At base';
}
