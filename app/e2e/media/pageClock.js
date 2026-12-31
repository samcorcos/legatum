// Runs in the page before the app (stage.ts). It gives the page a clock the recorder owns, so that every recorded frame is
// exactly 1/60 s of game time however long it took to draw, and hands over the finished picture of the 3D map.
//
// Playwright's own fake clock is not used: it calls animation frames on a 16 ms grid, so a 60 fps film stepped with it
// moves 16 ms in most frames and 32 ms in some, which shows as a stutter in every slow camera move.
(() => {
  const real = {
    now: performance.now.bind(performance), raf: window.requestAnimationFrame.bind(window),
    setTimeout: window.setTimeout.bind(window), Date: window.Date,
  };
  // While `live` the clock follows the real one, so loading takes its natural course. Frozen, only `step` moves it.
  let live = true, at = real.now(), realAt = at;
  const epoch = real.Date.now() - at;
  const now = () => { if (live) { const r = real.now(); at += r - realAt; realAt = r; } return at; };

  let ids = 1;
  const timers = new Map(), frames = new Map();
  const add = (fn, ms, args, every) => {
    const id = ids++, wait = Math.max(every === undefined ? 0 : 1, Number(ms) || 0);
    timers.set(id, { fn, args, due: now() + wait, every: every === undefined ? undefined : wait });
    return id;
  };
  const drop = (id) => { timers.delete(id); };
  const call = (fn, ...args) => {
    try { if (typeof fn === 'function') fn(...args); }
    catch (error) { real.setTimeout(() => { throw error; }, 0); }
  };
  window.setTimeout = (fn, ms, ...args) => add(fn, ms, args);
  window.setInterval = (fn, ms, ...args) => add(fn, ms, args, true);
  window.clearTimeout = window.clearInterval = drop;
  window.requestAnimationFrame = (fn) => { const id = ids++; frames.set(id, fn); return id; };
  window.cancelAnimationFrame = (id) => { frames.delete(id); };
  window.requestIdleCallback = (fn) => add(() => fn({ didTimeout: false, timeRemaining: () => 8 }), 1, []);
  window.cancelIdleCallback = drop;
  performance.now = now;
  class PageDate extends real.Date {
    constructor(...args) { if (args.length) super(...args); else super(epoch + now()); }
    static now() { return Math.floor(epoch + now()); }
  }
  window.Date = PageDate;

  /** Runs the timers due by `until`, in order, with the clock at each one's own time. */
  const runTimers = (until) => {
    for (let n = 0; n < 10_000; n++) {
      let next, id;
      for (const [i, t] of timers) if (t.due <= until && (!next || t.due < next.due)) { next = t; id = i; }
      if (!next) break;
      if (!live) at = Math.max(at, next.due);
      if (next.every === undefined) timers.delete(id); else next.due += next.every;
      call(next.fn, ...next.args);
    }
    if (!live) at = until;
  };
  const runFrames = () => {
    const due = [...frames.values()];
    frames.clear();
    const t = now();
    for (const fn of due) call(fn, t);
  };
  const pump = () => { if (live) runTimers(now()); if (live) runFrames(); real.raf(pump); };
  real.raf(pump);
  // A page in the background, or one busy loading, still gets its timers.
  const beat = () => { if (live) runTimers(now()); real.setTimeout(beat, 25); };
  real.setTimeout(beat, 25);

  // CSS transitions and animations, and films, go by the same clock.
  const held = new WeakMap();
  const moveAnimations = (ms) => {
    for (const a of document.getAnimations()) {
      const t = held.has(a) ? held.get(a) + ms : Number(a.currentTime ?? 0);
      held.set(a, t);
      const end = Number(a.effect?.getComputedTiming().endTime ?? Infinity);
      try {
        if (t >= end) a.finish(); else { a.pause(); a.currentTime = t; }
      } catch { /* an animation whose element has gone */ }
    }
  };
  const moveFilms = async (ms) => {
    for (const v of document.querySelectorAll('video')) {
      if (v.ended || !v.duration || !v.checkVisibility()) continue;
      v.pause();
      const to = Math.min(v.duration, (v.filmAt ??= v.currentTime) + ms / 1000);
      v.filmAt = to;
      await new Promise((done) => { v.addEventListener('seeked', done, { once: true }); v.currentTime = to; real.setTimeout(done, 2000); });
      if (to >= v.duration) v.dispatchEvent(new Event('ended'));
    }
  };

  // A film without the interface shows the land, the pieces and the fighting, and none of the plates, badges, names and
  // figures drawn over them. All of those go on one 2D canvas, and so do the arrows, smoke and fire of a fight. So the canvas
  // takes no ink from the moment it is cleared until the fight is about to be drawn, and again after it. The two ends of
  // that part are marked by what the map reads and writes there: `fx.previousT` (map/render.ts) and `perf.fxFrames`.
  let bare = false, ink = true;
  const lastFx = new WeakMap();
  Object.defineProperty(Object.prototype, 'previousT', {
    configurable: true, get() { ink = true; return lastFx.get(this); },
    set(v) { lastFx.set(this, v); },
  });
  const goBare = (canvas, map) => {
    const ctx = canvas.getContext('2d'), proto = CanvasRenderingContext2D.prototype;
    if (ctx.filmed) return;
    ctx.filmed = true;
    for (const name of ['fill', 'stroke', 'putImageData', 'drawImage']) {
      ctx[name] = function (...args) {
        if (!bare || ink || args[0]?.dataset?.mapSurface === '3d') return proto[name].apply(ctx, args);
      };
    }
    // A fight's own words and their plates ("Dogfight"), which are drawn among its smoke.
    for (const name of ['fillText', 'strokeText', 'fillRect', 'strokeRect']) ctx[name] = function (...args) { if (!bare) return proto[name].apply(ctx, args); };
    ctx.clearRect = function (...args) { ink = false; return proto.clearRect.apply(ctx, args); };
    let n = map.perf.fxFrames;
    Object.defineProperty(map.perf, 'fxFrames', { get: () => n, set: (v) => { n = v; ink = false; } });
  };

  const nap = (ms = 0) => new Promise((done) => real.setTimeout(done, ms));
  const drawn = () => window.legatumMap?.perf?.surfaceFrames ?? 0;
  const mapCanvas = () => document.querySelector('canvas.map-canvas');

  // While a film places the camera, nothing else may: the game follows fights and new orders with glides of its own.
  let held3d = null, camera;
  const aim = (cam) => {
    const own = window.legatumMap?.camera;
    if (!own) return;
    if (camera !== own) {
      camera = own;
      for (const key of ['x', 'y', 'zoom']) {
        let value = own[key];
        Object.defineProperty(own, key, { configurable: true, enumerable: true, get: () => held3d?.[key] ?? value, set: (v) => { value = v; } });
      }
    }
    if (!cam && held3d) { const last = held3d; held3d = null; own.x = last.x; own.y = last.y; own.zoom = last.zoom; }
    held3d = cam;
    if (cam && own.table) { own.table.lean = cam.lean ?? own.table.lean; own.table.turn = cam.turn ?? own.table.turn; }
  };

  // Stops the clock in the very moment something comes up, so that its first frame is not missed.
  let watch;
  const look = () => { if (live && watch?.()) { watch = undefined; window.film.freeze(); } };
  new MutationObserver(look).observe(document, { childList: true, subtree: true });

  window.film = {
    real, nap, aim,
    get frozen() { return !live; },
    /** Freezes the clock as soon as a turn's fights start to play. */
    freezeAtPlayback() {
      const first = window.legatum.getState().anim;
      const off = window.legatum.subscribe((s) => { if (s.anim && s.anim !== first && s.anim.plan) { off(); if (live) window.film.freeze(); } });
    },
    /** Freezes the clock as soon as `selector` is on the page, and nothing that matches `without`. */
    freezeAt(selector, without) { watch = () => !!document.querySelector(selector) && !(without && document.querySelector(without)); look(); },
    get now() { return at; },
    freeze() { now(); live = false; for (const a of document.getAnimations()) { held.set(a, Number(a.currentTime ?? 0)); a.pause(); } },
    thaw() { realAt = real.now(); live = true; for (const a of document.getAnimations()) a.play(); },
    /**
     * One frame: `ms` of game time, then the map drawn at that moment. The renderer puts a frame off while the graphics chip
     * is behind, so ask again at the same moment until it has drawn it.
     */
    async step(ms, cam) {
      const map = window.legatumMap;
      if (cam !== undefined) aim(cam);
      moveAnimations(ms);
      await moveFilms(ms);
      runTimers(at + ms);
      const covered = [...document.querySelectorAll('.et-cine, .moment-film')].some((e) => e.checkVisibility());
      const from = drawn();
      map?.redraw();
      runFrames();
      if (map && !covered && mapCanvas()?.dataset.mapMode === '3d') for (let n = 0; drawn() === from; n++) {
        if (n > 4000) throw new Error('the 3D map stopped drawing');
        await nap(1);
        map.redraw();
        runFrames();
      }
      // React renders what the frame changed in a microtask or a message.
      await nap(0);
    },
    /** Has the map put its 3D ground and its marks on one canvas, as it does for its own video export; `without` leaves out the marks. */
    record(without) {
      const canvas = mapCanvas();
      canvas.setAttribute('data-map-recording', '');
      goBare(canvas, window.legatumMap);
      bare = without;
    },
    /** Leaves the empires' border lines and tints out of the picture, now and as turns pass. Units, towns and effects always stay in. */
    noBorders() {
      const done = new WeakSet(), wipe = ({ views }) => {
        if (!views?.[0] || done.has(views[0])) return;
        const view = { ...views[0], tiles: views[0].tiles.map((t) => ({ ...t, owner: null })) };
        done.add(view);
        window.legatum.setState({ views: [view, ...views.slice(1)] });
      };
      window.legatum.subscribe(wipe);
      wipe(window.legatum.getState());
    },
    /** The map as last drawn, raw, sent to the recorder. Returns how long reading and sending took. */
    async send(url) {
      const from = real.now();
      const canvas = mapCanvas(), { data } = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height);
      const read = real.now();
      // As a Blob: Chromium sends the plain array about six times slower.
      const res = await fetch(url, { method: 'POST', body: new Blob([data]) });
      if (!res.ok) throw new Error(`the recorder refused a frame: ${res.status}`);
      return [read - from, real.now() - read];
    },
  };
})();
