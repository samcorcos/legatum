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
  default(): Promise<unknown>;
  open_map(canvas: HTMLCanvasElement, lost: () => void): Promise<WebMap>;
}

export async function createMapSurface(canvas: HTMLCanvasElement, lost: () => void): Promise<MapSurface> {
  if (!('gpu' in navigator)) throw new Error('WebGPU unavailable');
  const url = new URL('./map-gpu/legatum_map.js', document.baseURI);
  const renderer: RendererModule = await import(/* @vite-ignore */ url.href);
  await renderer.default();
  let disposed = false;
  const map = await renderer.open_map(canvas, () => {
    if (!disposed) lost();
  });
  let uploaded: RenderInput['view'] | undefined;
  let blockedSince: number | undefined;
  let width = 0, height = 0;
  return {
    draw({view, cam, dpr, time, reducedMotion}) {
      if (disposed) return false;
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
