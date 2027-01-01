import { createServer, type Server } from 'node:net';
import type { Page } from '@playwright/test';

/**
 * One 3D map at a time opens or draws its first frame, across every worker of this run.
 *
 * On GitHub's Macs the first use of the ground's shaders keeps the graphics card busy for 2 to 4 seconds. Two at once slow
 * each other past the 5 seconds after which the app, and `holdGpu`, call the card stopped (issue 4487). The map uses those
 * shaders as it opens (`Board::warm`), so a page takes one turn to open, until the card is done, and another for its first
 * frame. Between the two, while it loads models, another page may go. Every later frame and every check run side by side.
 *
 * A page that closes takes a turn as well. On those Macs, closing one while another opens its map can leave the card stuck on
 * the other's work until the Mac ends it ("Caused GPU Timeout Error"), and that map goes back to 2D (issue 4925).
 */

// A port has one owner across all processes, and the system frees it if a worker dies.
const PORT = Number(process.env.LEGATUM_HOSTED_PORT ?? 4178) + 10_000;
/** A page that never says it is done gives its turn up, so one stuck test can't stop the others. */
const LONGEST_TURN_MS = 15_000;
const LONGEST_WAIT_MS = 30_000;

const claim = () => new Promise<Server | null>((resolve, reject) => {
  const server = createServer();
  server.once('error', (error: NodeJS.ErrnoException) => { if (error.code === 'EADDRINUSE') resolve(null); else reject(error); });
  server.listen({ port: PORT, host: '127.0.0.1', exclusive: true }, () => resolve(server));
});

/** Waits for the turn that all pages share. Null once it has waited too long, or nobody wants it any more. */
async function take(unwanted: () => boolean): Promise<Server | null> {
  const began = Date.now();
  let server: Server | null = null;
  while (!unwanted() && Date.now() - began < LONGEST_WAIT_MS && !(server = await claim())) await new Promise(resolve => setTimeout(resolve, 50));
  return server;
}

/**
 * Serve this page's 3D module with an `open_map` and a first `draw_view` that wait for their turns. Later routes for the module still win.
 * `page.close()` takes a turn too.
 */
export async function takeTurns(page: Page, module: URL) {
  const turns = new Map<number, () => void>();
  const end = (turn: number) => { turns.get(turn)?.(); turns.delete(turn); };
  let turnsTaken = 0, leaving = false;
  const close = page.close.bind(page);
  page.close = async options => {
    leaving = true; // It opens no more maps, and the card finishes the one it is opening.
    while (turns.size) await new Promise(resolve => setTimeout(resolve, 50));
    const turn = await take(() => page.isClosed());
    try { await close(options); } finally { turn?.close(); }
  };
  page.on('close', () => { for (const turn of [...turns.keys()]) end(turn); });
  await page.exposeFunction('takeMapTurn', async () => {
    const began = Date.now(), turn = ++turnsTaken;
    const unwanted = () => leaving || page.isClosed();
    const held = await take(unwanted), waited = Date.now() - began;
    if (unwanted()) { held?.close(); return new Promise<number>(() => {}); }
    if (held) {
      const timer = setTimeout(() => end(turn), LONGEST_TURN_MS);
      turns.set(turn, () => { clearTimeout(timer); held.close(); });
    }
    if (waited > 200) console.log(`3D map waited ${(waited / 1000).toFixed(1)} s for another test's${held ? '' : ', then went ahead'}`);
    return turn;
  });
  await page.exposeFunction('endMapTurn', end);
  // Wrappers such as surfaceMonitor.ts ask for the module again under a query of their own.
  await page.route(url => url.origin === module.origin && url.pathname === module.pathname && url.search !== '?own', async route => {
    const response = await route.fetch();
    const original = JSON.stringify(module.pathname + '?own');
    await route.fulfill({ response, body: `
      export * from ${original};
      export { default } from ${original};
      import { WebMap, open_map as open } from ${original};
      (${firstFrames.toString()})(WebMap);
      export async function open_map(canvas, ...rest) {
        const turn = await window.takeMapTurn(), end = () => window.endMapTurn(turn);
        try {
          const map = await open(canvas, ...rest);
          window.turnCanvases.set(map, canvas);
          void window.mapWorkDone(canvas).then(end, end);
          return map;
        } catch (error) { end(); throw error; }
      }` });
  });
}

/** Runs in the page, before the renderer opens. */
function firstFrames(WebMap: { prototype: { draw_view(...args: unknown[]): boolean; free(): void } }) {
  type Queue = { onSubmittedWorkDone(): Promise<void> };
  const w = window as unknown as { turnCanvases: WeakMap<object, HTMLCanvasElement>; takeMapTurn(): Promise<number>; endMapTurn(turn: number): void;
    mapTurn(map: object): Promise<void>; mapWorkDone(canvas: HTMLCanvasElement): Promise<void>;
    GPUQueue: { prototype: Queue } };
  const proto = WebMap.prototype, draw = proto.draw_view, free = proto.free;
  // Some tests replace this later, to hold the queue.
  const done = w.GPUQueue.prototype.onSubmittedWorkDone;
  w.mapWorkDone = async canvas => {
    const context = canvas.getContext('webgpu') as unknown as { getConfiguration(): { device: { queue: Queue } } };
    await done.call(context.getConfiguration().device.queue);
  };
  type Turn = { ready: boolean; over: boolean; number?: number; asked: Promise<void> };
  const turns = new WeakMap<object, Turn>();
  w.turnCanvases = new WeakMap();
  const finish = (turn: Turn) => {
    turn.over = true;
    if (turn.number !== undefined) w.endMapTurn(turn.number);
    turn.number = undefined;
  };
  const turnOf = (map: object) => {
    const known = turns.get(map);
    if (known) return known;
    const turn: Turn = { ready: false, over: false, asked: w.takeMapTurn().then(number => {
      turn.number = number;
      if (turn.over) finish(turn); else turn.ready = true;
    }) };
    turns.set(map, turn);
    return turn;
  };
  // For a test that counts its own attempts to draw: it waits for the turn before it starts counting.
  w.mapTurn = map => turnOf(map).asked;
  proto.draw_view = function (this: object, ...args) {
    const turn = turnOf(this);
    // The page asks again on its next frame, as it does while the card is full.
    if (!turn.ready && !turn.over) return false;
    const drawn = draw.apply(this, args);
    if (drawn && !turn.over) {
      turn.over = true;
      void w.mapWorkDone(w.turnCanvases.get(this)!).then(() => finish(turn), () => finish(turn));
    }
    return drawn;
  };
  proto.free = function (this: object) {
    const turn = turns.get(this);
    if (turn) finish(turn);
    free.call(this);
  };
}
