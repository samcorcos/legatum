import type { RenderInput } from './render';

export interface MapSurface {
  /** False requests the 2D fallback. 'defer' holds both layers for a tick. */
  draw(input: RenderInput): boolean | 'defer';
  dispose(): void;
}

interface WebMap {
  update(filteredView: string): void;
  draw(width: number, height: number, x: number, y: number, zoom: number, seconds: number): boolean;
  busy(): boolean;
  free(): void;
}
interface RendererModule {
  default(options: { module_or_path: Request }): Promise<unknown>;
  open_map(canvas: HTMLCanvasElement, lost: () => void): Promise<WebMap>;
}

// scripts/build-map-web.sh --stage puts the renderer here in a build with 3D. Vite names both files by content, so an
// open tab keeps loading the pair it was built with. Nothing is fetched until the player asks for 3D.
const load = Object.values(import.meta.glob<RendererModule>('../map-gpu-pkg/legatum_map.js')).at(0);
const wasm = Object.values(import.meta.glob<string>('../map-gpu-pkg/legatum_map_bg.wasm', { eager: true, query: '?url', import: 'default' })).at(0);

/** A GPU that finishes nothing for this long has stopped. A busy computer can take a few seconds over one frame. */
const STALL_MS = 5000;
/** The map asks again every frame, so a longer gap means the page was hidden, asleep or busy. Count no more than this for one. */
const GAP_MS = 500;

// wasm-bindgen shares an in-flight initialization. Let a retired request settle
// before retrying with a new owner's signal. Device acquisition stays independent.
let wasmQueue = Promise.resolve();

export async function createMapSurface(
  canvas: HTMLCanvasElement, lost: () => void, owner: AbortSignal,
  runtime = { load, wasm },
): Promise<MapSurface> {
  owner.throwIfAborted();
  if (!('gpu' in navigator)) throw new Error('WebGPU unavailable');
  if (!runtime.load || !runtime.wasm) throw new Error('This build has no 3D map');
  const url = new URL(runtime.wasm, document.baseURI);
  const renderer = await runtime.load();
  owner.throwIfAborted();
  const init = wasmQueue.then(async () => {
    owner.throwIfAborted();
    // Pass a Request so the loader can still skip fetching an initialized module.
    const binary = new Request(url, { mode: 'same-origin', redirect: 'error', signal: owner });
    await renderer.default({ module_or_path: binary });
  });
  wasmQueue = init.catch(() => {});
  await init;
  owner.throwIfAborted();
  let disposed = false;
  const map = await renderer.open_map(canvas, () => {
    if (!disposed && !owner.aborted) lost();
  });
  // An outstanding device request cannot be canceled. Until the handle is
  // returned, its release belongs here, even if the canvas has been retired.
  if (owner.aborted) {
    map.free();
    owner.throwIfAborted();
  }
  let uploaded: RenderInput['view'] | undefined;
  let stalled = 0;
  let fullAt: number | undefined;
  let width = 0, height = 0;
  return {
    draw({view, cam, dpr, time, reducedMotion}) {
      if (disposed || owner.aborted) return false;
      if (map.busy()) {
        const now = performance.now();
        stalled += Math.min(now - (fullAt ?? now), GAP_MS);
        fullAt = now;
        if (stalled > STALL_MS) throw new Error('WebGPU queue stopped responding');
        // A turn, fog reveal or resize must land immediately, even if we
        // need to paint it in 2D while the old submissions drain.
        return uploaded === view && width === canvas.width && height === canvas.height ? 'defer' : false;
      }
      stalled = 0;
      fullAt = undefined;
      // Renames and playback can replace the outer view without changing
      // the filtered tile array that supplies all landscape geometry.
      if (!uploaded || uploaded.tiles !== view.tiles || uploaded.me !== view.me ||
          uploaded.width !== view.width || uploaded.height !== view.height) {
        map.update(JSON.stringify(view));
      }
      uploaded = view;
      width = canvas.width;
      height = canvas.height;
      return map.draw(width, height, cam.x, cam.y, cam.zoom * dpr, reducedMotion ? 0 : time / 1000);
    },
    dispose() {
      if (disposed) return;
      disposed = true;
      uploaded = undefined;
      map.free();
    },
  };
}
