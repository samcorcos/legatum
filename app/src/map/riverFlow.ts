// Which way each river runs, for the moving water of the 3D map. It follows from the curves the seat knows and from nothing
// else: a river whose mouth is unexplored runs toward its widest known end.
import type { RiverCurve } from './riverArt';

const key = (p: { x: number; y: number }) => `${Math.round(p.x * 8)},${Math.round(p.y * 8)}`;

/** The curves that run from their second end to their first. Every other one runs from its first to its second. */
export function runsBack(curves: readonly RiverCurve[]): Set<RiverCurve> {
  const at = new Map<string, RiverCurve[]>();
  for (const c of curves) for (const k of [key(c.p0), key(c.p1)]) at.set(k, [...at.get(k) ?? [], c]);
  /** Curves between an end and the sea. */
  const far = new Map<string, number>();
  const spread = (from: string[]) => {
    for (const k of from) far.set(k, 0);
    for (let i = 0; i < from.length; i++) {
      for (const c of at.get(from[i])!) for (const k of [key(c.p0), key(c.p1)]) {
        if (far.has(k)) continue;
        far.set(k, far.get(from[i])! + 1);
        from.push(k);
      }
    }
  };
  spread([...new Set(curves.filter((c) => c.estuary).map((c) => key(c.p1)))]);
  // Widest first, and where two are as wide, in the order of their places, so that the same view always gives the same answer.
  const ends = curves.flatMap((c) => [[key(c.p0), c.w0] as const, [key(c.p1), c.w1] as const])
    .filter(([k]) => !far.has(k) && at.get(k)!.length === 1).sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : 1));
  for (const [k] of ends) if (!far.has(k)) spread([k]);
  return new Set(curves.filter((c) => (far.get(key(c.p0)) ?? 0) < (far.get(key(c.p1)) ?? 0)));
}
