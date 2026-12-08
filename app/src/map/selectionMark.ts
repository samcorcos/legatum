// The selection mark: a bright white tile edge on a dark halo, a calm breathing wash
// inside it, a ring round the unit with a slow orbiting gilt-vellum compass bead,
// and a ring that bursts out from the tile when the selection changes. White is
// no empire's colour (they are all muted), stays apart from the advisor's gilt ring and the red route and enemy
// marks, and needs no colour vision; the dark halo keeps it visible on pale parchment, snow and sea alike.
import type { Hex, Order, OrderError } from '../types';

/** The mark's bright ink. */
export const SELECT_INK = '#ffffff';
/** The dark halo under the bright ink. */
export const SELECT_HALO = '#0b1924';
/** Warm pale gilt-vellum for the orbiting compass bead and order confirmation ring. */
export const SELECT_ORB = '#f6e1a4';
/** How long the burst lasts when the selection changes, in ms. */
export const SELECT_BURST_MS = 700;
/** Full revolution period of the orbiting compass bead on the selection ring, in ms. */
export const SELECT_ORBIT_MS = 5200;
/** How long a ground order-confirmation ripple lasts when queuing a move/attack, in ms. */
export const ORDER_CONFIRM_MS = 320;

export interface OrderConfirmTarget {
  key: string;
  hex: Hex;
  attack: boolean;
}

/**
 * Accepted queued move/attack orders for the current turn, independent of unit selection and
 * excluding persistent `goto` routes, so only newly queued orders trigger a ground ripple.
 */
export function queuedConfirmTargets(
  orders: readonly Order[],
  errors: readonly OrderError[] | undefined,
  isAttackHex: (hex: Hex) => boolean,
): OrderConfirmTarget[] {
  const out: OrderConfirmTarget[] = [];
  for (const [i, o] of orders.entries()) {
    if (o.type !== 'MoveUnit' && o.type !== 'MoveUnitPath' && o.type !== 'RangedAttack') continue;
    if (errors?.some((e) => e.index === i)) continue;
    const hex = o.type === 'RangedAttack' ? o.target : o.to;
    const attack = o.type === 'RangedAttack' || isAttackHex(hex);
    out.push({ key: `${o.type}:${o.unit}:${hex.q},${hex.r}:${attack ? 1 : 0}`, hex, attack });
  }
  return out;
}

/** The breathing wash's strength, 0..1, on the selection clock (ms). A still map holds it at 0.5. */
export function selectionBreath(t: number, still: boolean): number {
  return still ? 0.5 : 0.5 + 0.5 * Math.sin(t / 700);
}

/** The orbital angle (radians, 0..2π) of the compass bead on the selection ring, or null on a still map. */
export function selectionOrbit(t: number, still: boolean): number | null {
  if (still) return null;
  const phase = ((t % SELECT_ORBIT_MS) + SELECT_ORBIT_MS) % SELECT_ORBIT_MS;
  return (phase / SELECT_ORBIT_MS) * Math.PI * 2;
}

/** The burst ring at `ms` after the selection changed: its scale (1 = the tile edge) and opacity, or null once it is over. */
export function selectionBurst(ms: number): { scale: number; alpha: number } | null {
  if (!(ms >= 0) || ms >= SELECT_BURST_MS) return null;
  const k = ms / SELECT_BURST_MS;
  return { scale: 1 + 1.4 * (1 - Math.pow(1 - k, 3)), alpha: 1 - k };
}

/** A quiet confirmation ring at `ms` after queuing a map order: radius fraction of hexPx and opacity, or null once finished. */
export function orderConfirmRing(ms: number): { scale: number; alpha: number } | null {
  if (!(ms >= 0) || ms >= ORDER_CONFIRM_MS) return null;
  const k = ms / ORDER_CONFIRM_MS;
  const ease = 1 - Math.pow(1 - k, 3);
  return { scale: 0.42 + 0.62 * ease, alpha: 0.9 * (1 - k * k) };
}
