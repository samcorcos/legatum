import { createServer, type Server } from 'node:net';
import type { Page } from '@playwright/test';

/**
 * One 3D map at a time opens, across every worker of this run: from asking for the graphics card until the card has finished
 * the first picture. A page that closes takes a turn as well. Every later frame and every check run side by side.
 *
 * On GitHub's Macs the first use of each shader keeps the graphics card busy for seconds. Work that another page sends
 * meanwhile, such as the models of a map that has just opened, can wait so long that the Mac ends it ("Caused GPU Timeout
 * Error"), and that map goes back to 2D (issue 4925). Two at once also slow each other past the 5 seconds after which the
 * app, and `holdGpu`, call the card stopped (issue 4487).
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
 * Serve this page's 3D module with an `open_map` that waits for its turn and keeps it until the first picture is done. Later
 * routes for the module still win. `page.close()` takes a turn too.
 */
export async function takeTurns(page: Page, module: URL) {
  const turns = new Map<number, () => void>();
  const end = (turn: number) => { turns.get(turn)?.(); turns.delete(turn); };
  const endAll = () => { for (const turn of [...turns.keys()]) end(turn); };
  let turnsTaken = 0, documents = 0, leaving = false;
  const close = page.close.bind(page);
  page.close = async options => {
    leaving = true; // It opens no more maps, and the card finishes what it has of the one it is opening, which may never show.
    page.evaluate(() => (window as unknown as { leaveMaps?(): void }).leaveMaps?.()).catch(() => {});
    while (turns.size) await new Promise(resolve => setTimeout(resolve, 50));
    const turn = await take(() => page.isClosed());
    try { await close(options); } finally { turn?.close(); }
  };
  page.on('close', endAll);
  // The page that had the turn is going, and can't say that it is done.
  page.on('request', request => { if (request.isNavigationRequest() && request.frame() === page.mainFrame()) { documents++; endAll(); } });
  await page.exposeFunction('takeMapTurn', async () => {
    const began = Date.now(), turn = ++turnsTaken, asker = documents;
    const unwanted = () => leaving || asker !== documents || page.isClosed();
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
      const opened = (${firstFrames.toString()})(WebMap);
      export async function open_map(canvas, ...rest) {
        const turn = await window.takeMapTurn();
        try {
          const map = await open(canvas, ...rest);
          opened(map, canvas, turn);
          return map;
        } catch (error) { window.endMapTurn(turn); throw error; }
      }` });
  });
}

/** Runs in the page, before the renderer opens. Gives back what to call with each map that opens and its turn. */
function firstFrames(WebMap: { prototype: { draw_view(...args: unknown[]): boolean; free(): void } }) {
  type Queue = { onSubmittedWorkDone(): Promise<void> };
  const w = window as unknown as { endMapTurn(turn: number): void; leaveMaps(): void; GPUQueue: { prototype: Queue } };
  const proto = WebMap.prototype, draw = proto.draw_view, free = proto.free;
  // Some tests replace this later, to hold the queue.
  const done = w.GPUQueue.prototype.onSubmittedWorkDone;
  const opening = new Map<object, { canvas: HTMLCanvasElement; turn: number }>();
  let leaving = false;
  /** Ends the turn of a map that is opening, once the card has done what it has of it. */
  const finish = (map: object) => {
    const { canvas, turn } = opening.get(map)!, end = () => w.endMapTurn(turn);
    opening.delete(map);
    const context = canvas.getContext('webgpu') as unknown as { getConfiguration(): { device: { queue: Queue } } };
    void done.call(context.getConfiguration().device.queue).then(end, end);
  };
  w.leaveMaps = () => { leaving = true; [...opening.keys()].forEach(finish); };
  proto.draw_view = function (this: object, ...args) {
    const drawn = draw.apply(this, args);
    if (drawn && opening.has(this)) finish(this);
    return drawn;
  };
  proto.free = function (this: object) {
    const first = opening.get(this);
    opening.delete(this);
    if (first) w.endMapTurn(first.turn);
    free.call(this);
  };
  return (map: object, canvas: HTMLCanvasElement, turn: number) => { opening.set(map, { canvas, turn }); if (leaving) finish(map); };
}
