import type { RenderInput } from './render';

export interface MapSurface {
  /** False requests the 2D fallback. 'defer' holds both layers for a tick. */
  draw(input: RenderInput): boolean | 'defer';
  dispose(): void;
}

// The internal test package is built separately by scripts/build-map-web.sh.
// Keep it out of the normal module graph and never fetch it on 2D startup.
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

// wasm-bindgen shares an in-flight initialization. Let a retired request settle
// before retrying with a new owner's signal. Device acquisition stays independent.
let wasmQueue = Promise.resolve();

export async function createMapSurface(
  canvas: HTMLCanvasElement, lost: () => void, owner: AbortSignal,
  load: (url: URL) => Promise<RendererModule> = url => import(/* @vite-ignore */ url.href),
): Promise<MapSurface> {
  owner.throwIfAborted();
  if (!('gpu' in navigator)) throw new Error('WebGPU unavailable');
  const url = new URL('./map-gpu/legatum_map.js', document.baseURI);
  const renderer = await load(url);
  owner.throwIfAborted();
  const init = wasmQueue.then(async () => {
    owner.throwIfAborted();
    // Pass a Request so the loader can still skip fetching an initialized module.
    const wasm = new Request(new URL('legatum_map_bg.wasm', url), {
      mode: 'same-origin', redirect: 'error', signal: owner,
    });
    await renderer.default({ module_or_path: wasm });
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
  let blockedSince: number | undefined;
  let width = 0, height = 0;
  return {
    draw({view, cam, dpr, time, reducedMotion}) {
      if (disposed || owner.aborted) return false;
      if (map.busy()) {
        const now = performance.now();
        blockedSince ??= now;
        if (now - blockedSince > 1500) throw new Error('WebGPU queue stopped responding');
        // A turn, fog reveal or resize must land immediately, even if we
        // need to paint it in 2D while the old submissions drain.
        return uploaded === view && width === canvas.width && height === canvas.height ? 'defer' : false;
      }
      blockedSince = undefined;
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
