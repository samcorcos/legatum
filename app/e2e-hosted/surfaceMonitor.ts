import { expect, test, type Page } from '@playwright/test';
import { POSE_WIDTH } from '../src/map/poseWidth';
import { leaks } from '../src/test/surfaceAudit';

type Audit = { leaks: string[]; stale: string[]; paints: number; draws: number; recorded: number; frozen: boolean; longestHold: number; holding: boolean };
type Monitored = Window & { mapAudit?: Audit };

/**
 * Watch what the 3D map is sent and what it leaves on screen. The real module, WASM and draws still run.
 *   - Every upload is checked against the view of the player in the seat at that moment (`leaks`).
 *   - Just before every paint, each 3D layer on the page, the ground copied into a video being recorded, and the city
 *     banners must all come from the view the player has now. A busy GPU may hold a player's own last turn a moment.
 * While a turn plays back, the table may still show what the player's own last view lists (`playedFrom`), and only then.
 * Until the turn's last claim has shown, a border may still follow that view, and a unit this turn's report says fell may fall.
 * `freeze()` is the negative control: from then on the old picture stays up, because draws are skipped, a removed
 * layer goes back on the page and a recorded frame is not cleared. The same checks must then report it.
 */
export async function monitorSurface(page: Page, modulePath: string) {
  await page.route('**' + modulePath, async route => {
    const response = await route.fetch();
    const original = JSON.stringify(modulePath + '?monitored');
    await route.fulfill({ response, body: `
      export * from ${original};
      export { default } from ${original};
      import { WebMap, open_map as open } from ${original};
      const leaks = ${leaks.toString()};
      (${monitor.toString()})(WebMap, leaks, ${POSE_WIDTH});
      export async function open_map(canvas, ...rest) {
        const map = await open(canvas, ...rest);
        window.mapCanvases.set(map, canvas);
        return map;
      }` });
  });
  const read = () => page.evaluate(() => (window as Monitored).mapAudit!);
  return {
    read,
    freeze: () => page.evaluate(() => { (window as Monitored).mapAudit!.frozen = true; }),
    /** The old picture was never painted for the new view, or, when it was deliberately kept, the checks saw it. */
    async verdict(kept: boolean) {
      if (kept) await expect.poll(async () => (await read()).stale.length, 'the kept picture is reported').toBeGreaterThan(0);
      else {
        // A picture still held is not a pass: wait for a later paint that holds none. One held too long is reported as stale below.
        const { paints } = await read();
        await expect.poll(async () => { const now = await read(); return now.paints > paints && !now.holding; }, 'no old picture is still held').toBe(true);
      }
      const audit = await read();
      expect(audit.leaks).toEqual([]);
      expect(audit.draws).toBeGreaterThan(0);
      expect(audit.paints).toBeGreaterThan(0);
      if (!kept) expect(audit.stale).toEqual([]);
      // More than a few on a quiet computer is a slow redraw, not a busy GPU.
      const hold = `${audit.longestHold} of ${audit.paints} paints`;
      test.info().annotations.push({ type: 'longest hold of a last turn', description: hold });
      console.log(`longest hold of a last turn: ${hold} (${test.info().title})`);
    },
  };
}

/** Runs in the page, before the renderer opens. */
function monitor(WebMap: { prototype: Record<string, (...args: unknown[]) => unknown> }, check: typeof leaks, poseWidth: number) {
  type View = Parameters<typeof leaks>[0];
  type Told = NonNullable<Parameters<typeof leaks>[4]>;
  type Sent = Record<string, unknown[]>;
  type Game = Monitored & {
    mapCanvases: WeakMap<object, HTMLCanvasElement>;
    legatum: { subscribe(changed: () => void): void; getState(): { views: View[] | null; seat: number; observer: { active: boolean; perspective: unknown }; spectator: { watching: boolean; perspective: unknown };
      report: { turn: number; events: NonNullable<Told['events']>[] } | null; anim: { start: number; offset?: number; rate?: number; hold?: boolean; moments?: { total: number } | null } | null } };
    legatumMap?: { banners: { city: number }[]; playedFrom?: View };
  };
  const w = window as unknown as Game;
  const audit: Audit = w.mapAudit = { leaks: [], stale: [], paints: 0, draws: 0, recorded: 0, frozen: false, longestHold: 0, holding: false };
  w.mapCanvases = new WeakMap();
  const uploads = new WeakMap<object, Sent>(), shown = new Map<HTMLCanvasElement, Sent>(), drawnFor = new Map<HTMLCanvasElement, string>(), held = new Map<string, number>();
  const HOLD = 30; // paints
  const viewer = () => { const { seat, views, observer, spectator } = w.legatum.getState(); return JSON.stringify([seat, views?.[seat]?.me, observer.active && observer.perspective, spectator.watching && spectator.perspective]); };
  const view = () => { const s = w.legatum.getState(); return s.views?.[s.seat]; };
  const before = () => w.legatumMap?.playedFrom;
  // The player's own view of the turn before, kept here so that the check doesn't take the game's word for it.
  let newest = view(), previous: View | undefined;
  w.legatum.subscribe(() => {
    const v = view();
    if (v === newest) return;
    previous = v && newest?.me === v.me && newest.turn === v.turn - 1 ? newest : undefined;
    newest = v;
  });
  const claiming = () => {
    const { anim } = w.legatum.getState();
    // A second for the last claim to reach the screen.
    return !!anim?.moments && (anim.hold || (anim.offset ?? 0) + (performance.now() - anim.start) * (anim.rate ?? 1) < anim.moments.total + 1000);
  };
  const told = (v: View): Told => {
    const { report, seat } = w.legatum.getState();
    return { events: report?.turn === v.turn - 1 ? report.events[seat] : undefined, last: claiming() ? previous : undefined, seen: previous };
  };
  const note = (list: string[], where: string, found: string[]) => { if (found.length && list.length < 40) list.push(`${where}: ${found.slice(0, 3).join('; ')}`); };
  for (const method of Object.getOwnPropertyNames(WebMap.prototype)) {
    if (!/^update|^pose_units$/.test(method)) continue;
    const upload = WebMap.prototype[method]!;
    WebMap.prototype[method] = function (this: object, ...args) {
      const v = view();
      note(audit.leaks, method, v ? check(v, method, args, before(), told(v), poseWidth) : ['no view']);
      uploads.set(this, { ...uploads.get(this), [method]: args });
      return upload.apply(this, args);
    };
  }
  const draw = WebMap.prototype.draw_view!;
  WebMap.prototype.draw_view = function (this: object, ...args) {
    if (audit.frozen) return true;
    const presented = draw.apply(this, args);
    if (presented) { audit.draws++; const canvas = w.mapCanvases.get(this)!; shown.set(canvas, uploads.get(this)!); drawnFor.set(canvas, viewer()); }
    return presented;
  };
  const remove = Element.prototype.remove;
  HTMLCanvasElement.prototype.remove = function () {
    if (audit.frozen && shown.has(this)) document.body.append(this);
    else remove.call(this);
  };
  // The ground a recorded frame holds, until the map canvas is cleared.
  const ground = new Map<HTMLCanvasElement, Sent>();
  const g = CanvasRenderingContext2D.prototype, copy = g.drawImage, clear = g.clearRect;
  g.drawImage = function (this: CanvasRenderingContext2D, ...args: unknown[]) {
    const from = shown.get(args[0] as HTMLCanvasElement);
    if (from) {
      audit.recorded++;
      ground.set(this.canvas, from);
    }
    return (copy as (...a: unknown[]) => void).apply(this, args);
  } as typeof copy;
  g.clearRect = function (x, y, width, height) {
    if (audit.frozen && ground.has(this.canvas)) return;
    if (!x && !y && width >= this.canvas.width && height >= this.canvas.height) ground.delete(this.canvas);
    clear.call(this, x, y, width, height);
  };
  // Resize observers run after every animation callback and before the paint, so this sees exactly what is painted.
  const checked = new Map<HTMLCanvasElement, [Sent, View, View | undefined, View | undefined]>();
  const probe = document.createElement('div');
  probe.style.cssText = 'position:fixed;height:1px;visibility:hidden;pointer-events:none';
  let wide = false, bannersFor = '';
  const tick = () => { wide = !wide; probe.style.width = wide ? '2px' : '1px'; requestAnimationFrame(tick); };
  new ResizeObserver(() => {
    const v = view(), old = before();
    audit.paints++;
    audit.holding = false;
    if (!v) {
      if ([...shown.keys()].some((c) => c.isConnected)) note(audit.stale, 'no game', ['a 3D layer is still up']);
      return;
    }
    const now = told(v);
    for (const [where, pictures] of [['layer', shown], ['recording', ground]] as const) for (const [canvas, sent] of pictures) {
      const last = checked.get(canvas);
      if (!canvas.isConnected || (last?.[0] === sent && last[1] === v && last[2] === old && last[3] === now.last)) continue;
      const found = Object.entries(sent).flatMap(([method, args]) => check(v, method, args, old, now, poseWidth).map((x) => `${method}: ${x}`));
      const turns = held.get(where) ?? 0;
      if (found.length && drawnFor.get(canvas) === viewer() && turns < HOLD) { held.set(where, turns + 1); audit.holding = true; if (!audit.frozen) audit.longestHold = Math.max(audit.longestHold, turns + 1); continue; }
      held.delete(where);
      checked.set(canvas, [sent, v, old, now.last]);
      note(audit.stale, where, found);
    }
    const known = new Set([...v.cities, ...old?.cities ?? []].map((c) => c.id));
    const lost = (w.legatumMap?.banners ?? []).filter((b) => !known.has(b.city)).map((b) => `city ${b.city}`);
    // A deferred frame keeps the banners with the picture under them, so they get the same moment, but only if they
    // were last right for this same viewer: banners left from another seat's picture get none.
    if (!lost.length) bannersFor = viewer();
    const turns = held.get('banners') ?? 0;
    if (lost.length && bannersFor === viewer() && turns < HOLD) { held.set('banners', turns + 1); audit.holding = true; if (!audit.frozen) audit.longestHold = Math.max(audit.longestHold, turns + 1); return; }
    held.delete('banners');
    note(audit.stale, 'banners', lost);
  }).observe(probe);
  document.body.append(probe);
  tick();
}
