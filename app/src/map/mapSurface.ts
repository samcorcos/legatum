import { openingFilmReady } from '../celebrate/openingFilm';
import { cityRow, type CityRow } from './cityOrigin';
import { tileIndex } from '../hex';
import { neighborIndex } from './grid';
import { GROUND_KINDS, openGround, type GroundTextureKind } from './groundTerrain';
import { ShoreField } from './shoreField';
import { caravanPacket, fishPacket, improvementPacket, landmarkPacket, sitePacket } from './improvementPacket';
import { airPacks } from './airFlights';
import { shutTiles } from './shutRoads';
import { unitPoser } from './unitPoses';
import { useMapDisplay, type MapQuality } from '../platform/mapDisplay';
import type { BoardInput, RenderInput } from './render';
import type { WorkSide } from './resourceIcons';
import { TablePage, type PageHost } from './tablePage';
import { Board, type TableRenderer } from './view';

export interface MapSurface {
  /** False once it is over. 'defer' holds both layers for a tick. */
  draw(input: BoardInput, quality?: MapQuality, squads?: boolean): boolean | 'defer';
  /** Whether the screen has shown the land with all its solid pieces, once. */
  complete(): boolean;
  dispose(): void;
  /** The renderer's view, which `input.cam.table` must name. */
  readonly board: Board;
}

/** crates/map-web. Each packet is one seat's own view, and a new seat or map size clears them all. */
interface WebMap extends TableRenderer, PageHost {
  update(land: string): void;
  update_shores(size: Uint32Array, place: Uint32Array, texels: Uint8Array): void;
  update_cities(sites: string): void;
  /** The tiles whose town stands solid. */
  towns(): Uint32Array;
  update_improvements(works: string): void;
  update_sites(sites: string): void;
  update_landmarks(landmarks: string): void;
  update_fish(tiles: string): void;
  /** After the roads they follow. */
  update_caravans(routes: string): void;
  /** The tiles whose built wonder stands solid. */
  landmarks(): Uint32Array;
  /** The tiles whose land work, camp or ruin stands solid. */
  works(): Uint32Array;
  work_sides(): Float32Array;
  /** The tiles whose natural wonder has ground of its own. */
  wonders(): Uint32Array;
  update_roads(edges: Uint8Array): void;
  update_borders(sides: Uint8Array): void;
  update_units(units: string): void;
  pose_units(rows: Float32Array): Uint32Array;
  install_ground(name: string, painting: HTMLCanvasElement): void;
  packs_wanted(): string[];
  /** The packs this seat will probably need next, by what it knows. */
  packs_ahead(): string[];
  /** The finer packs for what the view is near. */
  packs_close(): string[];
  install_pack(name: string, files: PackFiles): void;
  /** Does a small part of the work a new map brings, and says whether all of it is done. */
  get_ready(): boolean;
  set_low_quality(low: boolean): void;
  set_unit_squads(enabled: boolean): void;
  draw_view(width: number, height: number, seconds: number): boolean;
  painting(): boolean;
  /** Dust rises round something just built: the next frame should follow at once. */
  rising(): boolean;
  turn_range(): boolean;
  /** The coming packets are not the next turn, so nothing in them raises dust. */
  look_away(): void;
  ambient(): number;
  busy(): boolean;
  /** The GPU still works on a frame. */
  has_pending_frame(): boolean;
  free(): void;
}
interface RendererModule {
  default(options: { module_or_path: Request }): Promise<unknown>;
  open_map(canvas: HTMLCanvasElement, lost: (reason: string) => void, low: boolean): Promise<WebMap>;
  shader_sources?(): string[];
}
type PackFiles = Record<string, Uint8Array | ImageBitmap>;
/** Gives back the pictures of files the renderer never took: it closes its own. */
const letGo = (files: Iterable<PackFiles[string]>) => { for (const file of files) if (!(file instanceof Uint8Array)) file.close(); };

/** A painting the 2D map has already loaded, on a square canvas. */
function square(img: HTMLImageElement, side: number): HTMLCanvasElement {
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = side;
  canvas.getContext('2d')!.drawImage(img, 0, 0, side, side);
  return canvas;
}

/** A tile's road links or river sides, from the engine's directions (east, then anticlockwise) to the map's edges (clockwise). */
const edges = (sides: number) => [0, 1, 2, 3, 4, 5].reduce((bits, d) => sides >> d & 1 ? bits | 1 << (6 - d) % 6 : bits, 0);

/** The sides of each hex along which the marks page draws a line for its owner (`drawBoldTerritory` in terrain.ts), so that no tree stands over it. */
function borders({ view: { tiles, width, height }, moments }: RenderInput) {
  // A claim still to be shown leaves its hex with the last owner, there and here.
  const held = moments?.hold.owner, owner = (i: number) => held?.has(i) ? held.get(i)! : tiles[i]!.owner;
  const line = (i: number, e: number) => {
    const next = neighborIndex(i, e, width, height);
    return !tiles[next]?.explored || owner(next) !== owner(i);
  };
  return Uint8Array.from(tiles, (t, i) => t.explored && owner(i) != null ? [0, 1, 2, 3, 4, 5].reduce((bits, e) => line(i, e) ? bits | 1 << e : bits, 0) : 0);
}

/** The form of all the packets: `FORMAT` in crates/render/src/board/packets.rs. Whoever changes what one of them holds raises both together. */
const FORMAT = 8;
const NO_EVENTS: NonNullable<RenderInput['events']> = [];

/** Surface resources drawn by the 3D board (the `resources` allow-list). */
const DRAWN_RESOURCES: ReadonlySet<string> = new Set(['Stone', 'Copper', 'Iron', 'Coal', 'Niter', 'Silicon']);
/** Drawn resources limited to tiles currently in sight (never remembered fog); ready for live-only kinds like Fish. */
const LIVE_ONLY_RESOURCES: ReadonlySet<string> = new Set();

// Matches legatum_render::board::packets::Sight. Only terrain, fog, wonders, and
// seat-visible drawn resources cross this boundary. Unknown tiles have no fields to inspect or serialize.
export function terrainRevision(view: RenderInput['view']): string {
  const wonders: [number, string][] = [];
  const resources: [number, string][] = [];
  return JSON.stringify({
    format: FORMAT,
    seat: view.me,
    size: [view.width, view.height],
    tiles: view.tiles.map((t, i) => {
      if (!t.explored) return null;
      if (t.wonder) wonders.push([i, t.wonder]);
      if (t.resource && DRAWN_RESOURCES.has(t.resource) && (!LIVE_ONLY_RESOURCES.has(t.resource) || t.visible)) {
        resources.push([i, t.resource]);
      }
      return [t.terrain, t.visible, edges(t.river ?? 0)];
    }),
    ...(wonders.length ? {wonders} : {}),
    ...(resources.length ? {resources} : {}),
  });
}

/** The towns the seat knows, by tile. */
function townRows(view: RenderInput['view']): CityRow[] {
  const rows: CityRow[] = [];
  for (const c of view.cities) {
    const row = cityRow(view, c, tileIndex(c.pos, view.width, view.height));
    if (row) rows.push(row);
  }
  return rows.sort((a, b) => a[0] - b[0]);
}

/** Asks for a file of a pack. With `sum`, the manifest's sha256 of it, a file that changed has a new address: the live site lets
 * a browser keep a picture for hours, and a new mesh must never meet the old one. */
async function askFor(name: string, path: string, signal: AbortSignal, sum = '', priority: RequestPriority = 'auto'): Promise<Response> {
  const res = await fetch(new URL(`./map-gpu/board/${name}/${path}${sum && `?v=${sum.slice(0, 16)}`}`, document.baseURI), { mode: 'same-origin', redirect: 'error', signal, priority });
  if (!res.ok) throw new Error(`${name}/${path}: ${res.status}`);
  return res;
}
const filesOf = (manifest: Uint8Array) => Object.entries((JSON.parse(new TextDecoder().decode(manifest)) as { sha256: Record<string, string> }).sha256);

/** A finer pack for what the view is near. The map plays without it, so it never comes before anything else. */
const isCloseUp = (name: string) => name.endsWith('-close');

async function fetchPack(name: string, signal: AbortSignal): Promise<PackFiles> {
  const file = async (path: string, sum?: string): Promise<PackFiles[string]> => {
    const res = await askFor(name, path, signal, sum, isCloseUp(name) ? 'low' : 'auto');
    // The browser unpacks a picture away from the page's own thread, and leaves its numbers as they are.
    if (path.endsWith('.webp')) return createImageBitmap(await res.blob(), { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
    return new Uint8Array(await res.arrayBuffer());
  };
  const manifest = await file('manifest.json'), paths = filesOf(manifest as Uint8Array), coming = paths.map(([path, sum]) => file(path, sum));
  try {
    const files = await Promise.all(coming);
    return Object.fromEntries([['manifest.json', manifest], ...paths.map(([path], i) => [path, files[i]!] as const)]);
  } catch (why) {
    // One file is missing, so nobody will use the others, nor those still to come.
    for (const one of coming) one.then((file) => letGo([file]), () => {});
    throw why;
  }
}

/** Has the browser hold a pack's files for later, one after another. */
async function holdPack(name: string, signal: AbortSignal): Promise<void> {
  const file = async (path: string, sum?: string) => new Uint8Array(await (await askFor(name, path, signal, sum, 'low')).arrayBuffer());
  for (const [path, sum] of filesOf(await file('manifest.json'))) await file(path, sum);
}

// scripts/build-map-web.sh --stage puts the renderer here in a build with 3D. Vite names both files by content, so an
// open tab keeps loading the pair it was built with. Nothing is fetched until the player asks for 3D.
const load = Object.values(import.meta.glob<RendererModule>('../map-gpu-pkg/legatum_map.js')).at(0);
const wasm = Object.values(import.meta.glob<string>('../map-gpu-pkg/legatum_map_bg.wasm', { eager: true, query: '?url', import: 'default' })).at(0);

/** The packs a map of this view needs whatever else it shows, as `packs_wanted` in crates/render/src/board.rs has them. They come while
 * the shaders build (#5058). Any other is known only once the renderer is up: the cliffs too, which only a high range needs. */
function packsAtOnce({ tiles }: RenderInput['view']): string[] {
  if ((navigator as { connection?: { saveData?: boolean } }).connection?.saveData) return [];
  const known = tiles.filter((t) => t.explored), land = known.some((t) => t.terrain !== 'Ocean' && t.terrain !== 'Coast');
  return [...land ? ['works', 'trees', 'tufts'] : [], ...known.some((t) => t.wonder) ? ['wonders'] : []];
}
/** The packs that change the shape of the land, and the rock of the high ranges. The first picture waits this long for them, so that no ground changes under the player's eyes. */
const SHAPES: ReadonlySet<string> = new Set(['works', 'wonders', 'cliff']);
const SHAPES_MS = 4000;
/** A ruin waits this long for its solid piece with nothing drawn, rather than show a painting that is soon swapped. Then it is painted. */
const RUINS_MS = 20_000;
/** How long a frame works on a new map before its first picture. The 2D map shows meanwhile, and stays smooth. */
const READY_MS = 8;
/** The same on a board that shows, from the moment the new view comes. */
const TURN_MS = 14;
/** A frame that has worked this long on a turn leaves the picture to the next one, so that neither comes late. */
const APART_MS = 6;
/** A GPU that finishes nothing for this long has stopped. A busy computer can take a few seconds over one frame. */
const STALL_MS = 5000;
/** How long to wait before asking again for a pack that did not come, each time it fails. After the last, only a page that comes back asks. */
const AGAIN_MS = [2_000, 8_000, 30_000, 120_000];
/** The map asks again every frame, so a longer gap means the page was hidden, asleep or busy. Count no more than this for one. */
const GAP_MS = 500;

/**
 * The page's own callback, on a line that can be cut. The renderer's error listener outlives its map (wgpu never frees
 * it), and through the callback it would keep the old canvas and its pictures for as long as the page is open.
 */
export function tether(lost: (reason: string) => void) {
  let held: typeof lost | undefined = lost;
  return { tell: (reason: string) => held?.(reason), cut: () => { held = undefined; } };
}

// wasm-bindgen shares an in-flight initialization. Let a retired request settle
// before retrying with a new owner's signal. Device acquisition stays independent.
let wasmQueue = Promise.resolve();
let shadersWarmed = false;
/** Those of the finer copies, which only High shows. */
let closeUpShaders: 'none' | 'wanted' | 'begun' = 'none';
let precompileInFlight: Promise<void> | null = null;
let hurryShaders = () => {};

/** How many shaders build at once while nothing waits for them. Chrome has three threads for them, and while all three are taken it
 * shows no new picture and passes on no press: the title stood still for 3 to 7 seconds (#5058). */
const QUIETLY = 2;

/** Builds shaders a few at a time, in order, until `hurry` starts all the rest. */
function shaderLine() {
  const waiting: (() => void)[] = [];
  let building = 0, atOnce = QUIETLY;
  const more = () => { while (building < atOnce && waiting.length) { building++; waiting.shift()!(); } };
  return {
    add: (start: () => Promise<unknown>) => new Promise<unknown>((done, failed) => {
      waiting.push(() => { void (async () => start())().then(done, failed).finally(() => { building--; more(); }); });
      more();
    }),
    hurry: () => { atOnce = Infinity; more(); },
    /** Lets go of those not begun. */
    stop: () => { waiting.length = 0; },
  };
}

type GpuLike = {
  requestAdapter(opts?: { powerPreference?: string }): Promise<{
    requestDevice(): Promise<{
      createBindGroupLayout(d: unknown): unknown;
      createPipelineLayout(d: unknown): unknown;
      createShaderModule(d: { code: string }): unknown;
      createRenderPipelineAsync(d: unknown): Promise<unknown>;
      pushErrorScope(filter: string): void;
      popErrorScope(): Promise<unknown>;
      destroy(): void;
    }>;
  } | null>;
  getPreferredCanvasFormat?(): string;
};

/**
 * Compile every `Board::new` pipeline plus Turn-1 model/town pipelines via
 * `GPUDevice.createRenderPipelineAsync()` using explicit bind group / pipeline layouts matching
 * `crates/render/src/board/` (`gpu::DEPTH` = `depth24plus`, `gpu::PICTURE` = `rgba8unorm`, 4x MSAA,
 * VERTEX|FRAGMENT visibility) so Chrome/Dawn compiles Metal/DXIL/SPIR-V on its background worker
 * pool and reuses the compiled binaries when `wgpu` runs synchronous `create_render_pipeline` (#4086).
 * Errors are isolated in a validation scope and never affect the game device.
 * With `closeUps`, those of the finer copies follow in the background, and nothing waits for them (#5058): the map asks for them
 * once it is painted (`warm_close` in crates/render/src/board/close_units.rs), and would stand still while each one compiles.
 * `waits` says that the map stands waiting for the 20, which then all build at once.
 */
function precompileHeavyShaders(renderer: RendererModule, closeUps: boolean, waits: boolean): Promise<void> {
  // Asked for while the 20 compile, they still follow them.
  if (closeUps && closeUpShaders === 'none') closeUpShaders = 'wanted';
  if (precompileInFlight) {
    if (waits) hurryShaders();
    return shadersWarmed ? Promise.resolve() : precompileInFlight;
  }
  if (!renderer.shader_sources || (shadersWarmed && closeUpShaders !== 'wanted')) return Promise.resolve();
  const gpu = (navigator as { gpu?: GpuLike }).gpu;
  if (!gpu?.requestAdapter) return Promise.resolve();
  const sources = renderer.shader_sources();
  if (sources.length < 5) return Promise.resolve();
  const [groundCode, modelsCode, castersCode, halveCode, finishCode] = sources;
  const screenFormat = (gpu.getPreferredCanvasFormat?.() ?? 'bgra8unorm').replace(/-srgb$/, '');
  const line = shaderLine();
  hurryShaders = line.hurry;
  if (waits) line.hurry();
  const run = (async () => {
    const adapter = await gpu.requestAdapter({ powerPreference: 'high-performance' });
    if (!adapter?.requestDevice) return;
    const device = await adapter.requestDevice();
    if (!device?.createRenderPipelineAsync || !device.createBindGroupLayout || !device.createPipelineLayout) {
      device?.destroy?.();
      return;
    }
    let following: Promise<void> | undefined;
    try {
      device.pushErrorScope('validation');
      // GPUShaderStage.VERTEX (1) | GPUShaderStage.FRAGMENT (2), matching `board/gpu.rs::layout`.
      const BOTH = 3;
      const bgl = (entries: (Record<string, unknown> | null)[]) =>
        device.createBindGroupLayout({
          entries: entries.flatMap((e, binding) => (e ? [{ binding, visibility: BOTH, ...e }] : [])),
        });
      // `board.rs::Uniform`: 3 mat4x4f + 2*(vec3f+f32) + 4*vec4f + 64*vec4f = 1312 bytes.
      const boardUniform = { buffer: { type: 'uniform', hasDynamicOffset: false, minBindingSize: 1312 } };
      const f2d = { texture: { sampleType: 'float', viewDimension: '2d', multisampled: false } };
      const f2dArray = { texture: { sampleType: 'float', viewDimension: '2d-array', multisampled: false } };
      const u2d = { texture: { sampleType: 'uint', viewDimension: '2d', multisampled: false } };
      const filtering = { sampler: { type: 'filtering' } };

      const blind = bgl([boardUniform]);
      const lit = bgl([
        boardUniform,
        { texture: { sampleType: 'depth', viewDimension: '2d', multisampled: false } },
        { sampler: { type: 'comparison' } },
        f2d,
        filtering,
      ]);
      // `board/ground.rs::Ground::new` (`own_layouts` for ground.wgsl, slimmed `layouts` for models/fish/afloat/rings).
      const g0 = bgl([f2d, f2d, u2d, f2d, filtering, f2dArray, filtering, f2dArray, f2dArray]);
      const g1 = bgl([f2dArray, u2d, f2d, f2d]);
      const g0Shared = bgl([f2d, null, u2d, f2d, filtering, null, filtering]);
      const g1Shared = bgl([f2dArray, u2d, f2d]);
      // `rock` there: only the painting of pages reads it.
      const rock = bgl([f2d, f2d]);
      // `board/crops.rs::Crops::new`, `board/models.rs::Models::new`, `light.rs::Casters::new`,
      // `gpu.rs::Halver::new`, and `finish.rs::Finish::new`.
      const crops = bgl([f2dArray]);
      const modelBind = bgl([
        f2d,
        { texture: { sampleType: 'unfilterable-float', viewDimension: '2d', multisampled: false } },
        f2d,
        f2d,
        f2d,
      ]);
      const castersBind = bgl([
        { texture: { sampleType: 'depth', viewDimension: '2d', multisampled: false } },
        f2d,
        { sampler: { type: 'non-filtering' } },
      ]);
      const halveBind = bgl([f2d]);
      const finishBind = bgl([
        { texture: { sampleType: 'depth', viewDimension: '2d', multisampled: true } },
        f2d,
        f2d,
        filtering,
      ]);

      const groundSunLayout = device.createPipelineLayout({ bindGroupLayouts: [blind, g0] });
      const pageLayout = device.createPipelineLayout({ bindGroupLayouts: [blind, g0, rock] });
      const groundLayout = device.createPipelineLayout({ bindGroupLayouts: [lit, g0, g1, crops] });
      const modelsLayout = device.createPipelineLayout({ bindGroupLayouts: [lit, g0Shared, g1Shared, modelBind] });
      const modelsSunLayout = device.createPipelineLayout({ bindGroupLayouts: [blind, g0Shared, g1Shared, modelBind] });
      const castersLayout = device.createPipelineLayout({ bindGroupLayouts: [blind, castersBind] });
      const halveLayout = device.createPipelineLayout({ bindGroupLayouts: [halveBind] });
      const finishLayout = device.createPipelineLayout({ bindGroupLayouts: [lit, finishBind] });

      const ground = device.createShaderModule({ code: groundCode! });
      const models = device.createShaderModule({ code: modelsCode! });
      const casters = device.createShaderModule({ code: castersCode! });
      const halve = device.createShaderModule({ code: halveCode! });
      const finish = device.createShaderModule({ code: finishCode! });
      const pageBufs = [{
        arrayStride: 32,
        stepMode: 'instance',
        attributes: [
          { shaderLocation: 0, offset: 0, format: 'float32x4' },
          { shaderLocation: 1, offset: 16, format: 'float32x4' },
        ],
      }];
      const hexBufs = [
        { arrayStride: 8, stepMode: 'vertex', attributes: [{ shaderLocation: 0, offset: 0, format: 'float32x2' }] },
        { arrayStride: 8, stepMode: 'instance', attributes: [{ shaderLocation: 1, offset: 0, format: 'float32x2' }] },
      ];
      const edgeBufs = [
        { arrayStride: 12, stepMode: 'instance', attributes: [{ shaderLocation: 1, offset: 0, format: 'float32x3' }] },
      ];
      const cornerBuf = {
        arrayStride: 24,
        stepMode: 'vertex',
        attributes: [
          { shaderLocation: 0, offset: 0, format: 'float32x3' },
          { shaderLocation: 1, offset: 12, format: 'snorm8x4' },
          { shaderLocation: 2, offset: 16, format: 'unorm16x2' },
          { shaderLocation: 3, offset: 20, format: 'unorm8x4' },
        ],
      };
      const standBuf = {
        arrayStride: 44,
        stepMode: 'instance',
        attributes: [
          { shaderLocation: 6, offset: 0, format: 'float32x4' },
          { shaderLocation: 7, offset: 16, format: 'float32' },
          { shaderLocation: 8, offset: 20, format: 'uint16x2' },
          { shaderLocation: 9, offset: 24, format: 'unorm8x4' },
          { shaderLocation: 10, offset: 28, format: 'unorm8x4' },
          { shaderLocation: 11, offset: 32, format: 'uint8x4' },
          { shaderLocation: 12, offset: 36, format: 'snorm16x4' },
        ],
      };
      const holdBuf = {
        arrayStride: 8,
        stepMode: 'vertex',
        attributes: [
          { shaderLocation: 4, offset: 0, format: 'uint8x4' },
          { shaderLocation: 5, offset: 4, format: 'unorm8x4' },
        ],
      };
      // The coarser copy that a finer one grows out of: the same two buffers again, read as whole numbers.
      const fromBuf = {
        arrayStride: 24,
        stepMode: 'vertex',
        attributes: [
          { shaderLocation: 13, offset: 0, format: 'uint32x3' },
          { shaderLocation: 14, offset: 12, format: 'uint32x3' },
        ],
      };
      const fromHoldBuf = {
        arrayStride: 8,
        stepMode: 'vertex',
        attributes: [{ shaderLocation: 15, offset: 0, format: 'uint32x2' }],
      };
      // Match `board/gpu.rs::DEPTH` (`Depth24Plus`), `PICTURE` (`Rgba8Unorm`), `SAMPLES` (`4`).
      const pictureDepth = { format: 'depth24plus', depthWriteEnabled: true, depthCompare: 'less-equal' };
      const pictureMsaa = { count: 4 };
      const pictureTarget = [{ format: 'rgba8unorm' }];
      const build = (d: unknown) => line.add(() => device.createRenderPipelineAsync(d));
      const flat = (layout: unknown, module: unknown, entryPoint: string, format: string, vertex = 'whole') =>
        build({
          layout,
          vertex: { module, entryPoint: vertex, buffers: [] },
          primitive: { topology: 'triangle-list' },
          multisample: { count: 1 },
          fragment: { module, entryPoint, targets: [{ format }] },
        });
      if (!shadersWarmed) await Promise.all([
        build({
          layout: pageLayout,
          vertex: { module: ground, entryPoint: 'page', buffers: pageBufs },
          primitive: { topology: 'triangle-strip' },
          fragment: { module: ground, entryPoint: 'paint_page', targets: pictureTarget },
        }),
        build({
          layout: pageLayout,
          vertex: { module: ground, entryPoint: 'page', buffers: pageBufs },
          primitive: { topology: 'triangle-strip' },
          fragment: { module: ground, entryPoint: 'paint_page_and_crops', targets: [{ format: 'rgba8unorm' }, { format: 'r8unorm' }] },
        }),
        build({
          layout: groundLayout,
          vertex: { module: ground, entryPoint: 'ground', buffers: hexBufs },
          primitive: { topology: 'triangle-list', frontFace: 'ccw', cullMode: 'back' },
          depthStencil: pictureDepth,
          multisample: pictureMsaa,
          fragment: { module: ground, entryPoint: 'ground_color', targets: pictureTarget },
        }),
        build({
          layout: groundSunLayout,
          vertex: { module: ground, entryPoint: 'ground_sun', buffers: hexBufs },
          primitive: { topology: 'triangle-list' },
          depthStencil: pictureDepth,
          multisample: { count: 1 },
        }),
        build({
          layout: groundLayout,
          vertex: { module: ground, entryPoint: 'skirt', buffers: edgeBufs },
          primitive: { topology: 'triangle-strip' },
          depthStencil: pictureDepth,
          multisample: pictureMsaa,
          fragment: { module: ground, entryPoint: 'veil_color', targets: pictureTarget },
        }),
        build({
          layout: groundLayout,
          vertex: { module: ground, entryPoint: 'floor_of_fog', buffers: [] },
          primitive: { topology: 'triangle-strip' },
          depthStencil: pictureDepth,
          multisample: pictureMsaa,
          fragment: { module: ground, entryPoint: 'veil_color', targets: pictureTarget },
        }),
        build({
          layout: modelsLayout,
          vertex: { module: models, entryPoint: 'still', buffers: [cornerBuf, standBuf] },
          primitive: { topology: 'triangle-list' },
          depthStencil: pictureDepth,
          multisample: pictureMsaa,
          fragment: { module: models, entryPoint: 'solid_color', targets: pictureTarget },
        }),
        build({
          layout: modelsSunLayout,
          vertex: { module: models, entryPoint: 'still_sun', buffers: [cornerBuf, standBuf] },
          primitive: { topology: 'triangle-list' },
          depthStencil: pictureDepth,
          multisample: { count: 1 },
        }),
        build({
          layout: modelsLayout,
          vertex: { module: models, entryPoint: 'still', buffers: [cornerBuf, standBuf] },
          primitive: { topology: 'triangle-list' },
          depthStencil: pictureDepth,
          multisample: pictureMsaa,
          fragment: { module: models, entryPoint: 'town_color', targets: pictureTarget },
        }),
        build({
          layout: modelsLayout,
          vertex: { module: models, entryPoint: 'bending_simply', buffers: [cornerBuf, standBuf, holdBuf] },
          primitive: { topology: 'triangle-list' },
          depthStencil: pictureDepth,
          multisample: pictureMsaa,
          fragment: { module: models, entryPoint: 'solid_color', targets: pictureTarget },
        }),
        build({
          layout: modelsSunLayout,
          vertex: { module: models, entryPoint: 'bending_simply_sun', buffers: [cornerBuf, standBuf, holdBuf] },
          primitive: { topology: 'triangle-list' },
          depthStencil: pictureDepth,
          multisample: { count: 1 },
        }),
        flat(castersLayout, casters, 'gathered', 'rg16float'),
        flat(castersLayout, casters, 'spread', 'rg16float'),
        flat(halveLayout, halve, 'halve', 'rgba8unorm'),
        flat(halveLayout, halve, 'halve', 'rgba8unorm-srgb'),
        flat(halveLayout, halve, 'lines', 'r8unorm'),
        flat(finishLayout, finish, 'contact', 'rg16float'),
        flat(finishLayout, finish, 'calm', 'rg16float'),
        flat(finishLayout, finish, 'laid', screenFormat),
        flat(finishLayout, finish, 'plain', screenFormat, 'stretch'),
      ]);
      const err = await device.popErrorScope();
      if (!err) shadersWarmed = true;
      if (!err && closeUpShaders === 'wanted') {
        closeUpShaders = 'begun';
        // The map may be on the screen by now, and these never hold it up.
        const quiet = shaderLine(), build = (d: unknown) => quiet.add(() => device.createRenderPipelineAsync(d));
        const growing = (vertex: string, buffers: unknown[], targets: unknown[]) =>
          build({
            layout: modelsLayout,
            vertex: { module: models, entryPoint: vertex, buffers },
            primitive: { topology: 'triangle-list' },
            depthStencil: pictureDepth,
            multisample: pictureMsaa,
            fragment: { module: models, entryPoint: 'growing_color', targets },
          });
        const bending = [cornerBuf, standBuf, holdBuf, fromBuf, fromHoldBuf];
        // `Into::Depth` and `Into::Fading` in `board/gpu.rs`.
        const depthOnly = [{ format: 'rgba8unorm', writeMask: 0 }];
        const over = { srcFactor: 'src-alpha', dstFactor: 'one-minus-src-alpha', operation: 'add' };
        const fading = [{ format: 'rgba8unorm', blend: { color: over, alpha: over } }];
        following = Promise.allSettled([
          growing('growing_still', [cornerBuf, standBuf, fromBuf], pictureTarget),
          build({
            layout: modelsSunLayout,
            vertex: { module: models, entryPoint: 'growing_still_sun', buffers: [cornerBuf, standBuf, fromBuf] },
            primitive: { topology: 'triangle-list' },
            depthStencil: pictureDepth,
            multisample: { count: 1 },
          }),
          growing('growing_simply', bending, pictureTarget),
          growing('growing', bending, depthOnly),
          growing('growing', bending, fading),
        ]).then((built) => {
          // The next map asks again.
          if (built.some((one) => one.status === 'rejected')) closeUpShaders = 'none';
        });
      }
    } catch {
      line.stop();
      await device.popErrorScope().catch(() => {});
    } finally {
      if (following) void following.then(() => device.destroy());
      else device.destroy();
    }
  })().catch(() => {}).finally(() => { precompileInFlight = null; });
  precompileInFlight = run;
  return shadersWarmed ? Promise.resolve() : run;
}

/**
 * From the title, setup and staging screens when 3D is enabled: once any warming opening film has buffered
 * and the player pauses briefly, fetch the 3D renderer WASM and asynchronously pre-compile the
 * heaviest WebGPU shaders off the compositor thread without touching any canvas or game state (#4086).
 */
export async function warmMapSurface(
  signal?: AbortSignal,
  {
    idleMs = 350,
    waitFilm = openingFilmReady,
    quality = useMapDisplay.getState().quality,
    runtime = { load, wasm },
  }: {
    idleMs?: number;
    quality?: MapQuality;
    waitFilm?: (signal?: AbortSignal) => Promise<boolean>;
    runtime?: { load?: () => Promise<RendererModule>; wasm?: string };
  } = {},
): Promise<void> {
  if (shadersWarmed || signal?.aborted || typeof navigator === 'undefined' || !('gpu' in navigator)) return;
  if ((navigator as { connection?: { saveData?: boolean } }).connection?.saveData) return;
  if (!runtime.load || !runtime.wasm) return;
  try {
    const filmReady = await waitFilm(signal);
    if (!filmReady || signal?.aborted) return;
    if (idleMs > 0) {
      await new Promise<void>((resolve) => {
        const done = () => {
          clearTimeout(timer);
          signal?.removeEventListener('abort', done);
          resolve();
        };
        const timer = setTimeout(done, idleMs);
        signal?.addEventListener('abort', done, { once: true });
      });
    }
    if (signal?.aborted || shadersWarmed) return;
    const url = new URL(runtime.wasm, document.baseURI);
    const renderer = await runtime.load();
    if (signal?.aborted) return;
    const init = wasmQueue.then(async () => {
      if (signal?.aborted) return;
      const binary = new Request(url, { mode: 'same-origin', redirect: 'error', signal });
      await renderer.default({ module_or_path: binary });
    });
    wasmQueue = init.catch(() => {});
    await init;
    if (signal?.aborted) return;
    await precompileHeavyShaders(renderer, quality === 'high', false);
  } catch {
    // Speculative warm-up must never surface errors or disable 3D.
  }
}

/** Reset warm-up state between unit tests. */
export function resetMapSurfaceWarmForTest(): void {
  shadersWarmed = false;
  closeUpShaders = 'none';
  precompileInFlight = null;
}

/** A later start has the shaders in well under a second. */
const SLOW_MS = 3000;

export async function createMapSurface(
  canvas: HTMLCanvasElement, lost: (reason: string) => void, owner: AbortSignal,
  { quality = 'high', squads = false, known, pack = fetchPack, hold = holdPack, redraw = () => {}, slow = () => {}, runtime = { load, wasm } }: {
    quality?: MapQuality;
    squads?: boolean;
    /** What the seat knows as the map starts. */
    known?: RenderInput['view'];
    pack?: (name: string, owner: AbortSignal) => Promise<PackFiles>;
    hold?: (name: string, owner: AbortSignal) => Promise<void>;
    redraw?: () => void;
    /** Called once if the shaders take longer than `SLOW_MS`, as they do where the browser has not kept them. */
    slow?: () => void;
    runtime?: { load?: () => Promise<RendererModule>; wasm?: string };
  } = {},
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
  const early = new Map((known ? packsAtOnce(known) : []).map((name) => [name, pack(name, owner)]));
  for (const files of early.values()) files.catch(() => {});
  const dropEarly = () => {
    for (const files of early.values()) files.then((come) => letGo(Object.values(come)), () => {});
    early.clear();
  };
  owner.addEventListener('abort', dropEarly, { once: true });
  // On a cold shader cache (when Lobby pre-warming didn't run or is still in flight), compile the
  // heaviest ground + models pipelines via createRenderPipelineAsync() off the GPU compositor thread
  // before open_map runs synchronous wgpu pipeline creation (#4086).
  if (renderer.shader_sources) {
    const timer = setTimeout(() => { if (!owner.aborted) slow(); }, SLOW_MS);
    await precompileHeavyShaders(renderer, quality === 'high', true).finally(() => clearTimeout(timer));
    owner.throwIfAborted();
  }
  let disposed = false;
  const line = tether((reason) => { if (!disposed && !owner.aborted) lost(reason); });
  // The canvas goes back to nothing at once, and does not wait for the browser to tidy up.
  const release = () => { disposed = true; line.cut(); canvas.width = canvas.height = 0; };
  const map = await renderer.open_map(canvas, line.tell, quality === 'low');
  if (squads) map.set_unit_squads(true);
  // An outstanding device request cannot be canceled. Until the handle is
  // returned, its release belongs here, even if the canvas has been retired.
  if (owner.aborted) {
    release();
    map.free();
    owner.throwIfAborted();
  }
  // The map waits for these before it opens (`terrainSpritesReady`). One that comes later joins on the redraw it asks for.
  // Tundra waits until this seat knows some.
  const grounds = new Map<GroundTextureKind, boolean>(); // true once laid
  const needGround = (kind: GroundTextureKind) => { if (!grounds.has(kind)) grounds.set(kind, false); };
  GROUND_KINDS.forEach(needGround);
  const layGrounds = () => {
    for (const [kind, laid] of grounds) {
      if (laid) continue;
      const image = openGround(kind);
      if (!image) continue;
      const canvas = square(image, 1024);
      map.install_ground(kind, canvas);
      canvas.width = canvas.height = 0;
      grounds.set(kind, true);
    }
  };
  // Solid pieces. What has none keeps its 2D picture, standing.
  const packs = new Map<string, PackFiles | 'asked' | 'here' | 'failed'>();
  /** How often each pack has failed, and the wait before it is asked for again. */
  const fails = new Map<string, number>(), waits = new Map<string, ReturnType<typeof setTimeout>>();
  const missing = (name: string, why: unknown) => {
    const failed = fails.get(name) ?? 0;
    packs.set(name, 'failed');
    fails.set(name, failed + 1);
    if (failed < AGAIN_MS.length) waits.set(name, setTimeout(again, AGAIN_MS[failed], [name]));
    if (failed) return;
    redraw();
    console.warn('3D map: no pack', name, why);
  };
  /** Forgets that these failed. One the board still wants is asked for at once, any other when it is wanted. */
  const again = (names: Iterable<string>) => {
    if (disposed || owner.aborted) return;
    for (const name of names) if (packs.get(name) === 'failed') { clearTimeout(waits.get(name)); waits.delete(name); packs.delete(name); }
    gather();
  };
  const onItsWay = (name: string) => { const state = packs.get(name); return state === 'asked' || typeof state === 'object'; };
  let ruinsWait: ReturnType<typeof setTimeout> | undefined;
  const gather = () => {
    const close = shown ? map.packs_close() : [];
    // One that came and is asked for again was let go of meanwhile.
    for (const name of close) if (packs.get(name) === 'here') packs.delete(name);
    for (const name of [...map.packs_wanted(), ...close]) {
      if (packs.has(name)) continue;
      packs.set(name, 'asked');
      if (name === 'works' && !fails.has(name)) ruinsWait = setTimeout(() => { ruinsWait = undefined; redraw(); }, RUINS_MS);
      const coming = early.get(name) ?? pack(name, owner);
      early.delete(name);
      coming.then((files) => { if (disposed) return letGo(Object.values(files)); packs.set(name, files); redraw(); }, (why) => { if (!disposed && !owner.aborted) missing(name, why); });
    }
  };
  /** Has the browser hold what this seat will probably need next, a pack at a time and only while no other is on its way. */
  const held = new Set<string>();
  let holding = false;
  const lookAhead = () => {
    if (disposed || owner.aborted || holding || [...packs.keys()].some((name) => !isCloseUp(name) && onItsWay(name))) return;
    const name = [...map.packs_ahead(), ...uploaded ? airPacks(uploaded) : []].find((n) => !packs.has(n) && !held.has(n) && !early.has(n));
    if (!name) return;
    held.add(name);
    holding = true;
    // One that doesn't come is asked for again once it is needed.
    hold(name, owner).catch(() => {}).then(() => { holding = false; lookAhead(); });
  };
  /** Takes in one pack a frame: each is a good part of a frame's work. What shapes the land comes first. */
  const unpack = () => {
    const come = [...packs].filter(([, files]) => typeof files !== 'string').sort(([a], [b]) => +SHAPES.has(b) - +SHAPES.has(a) || +isCloseUp(a) - +isCloseUp(b));
    if (!come.length) return false;
    const [name, files] = come[0];
    if (come.length > 1) redraw();
    try { map.install_pack(name, files as PackFiles); packs.set(name, 'here'); return true; }
    catch (why) { letGo(Object.values(files)); missing(name, why); return false; }
  };
  // Pause the tabletop clock across a hidden tab, including a short hide between two draws.
  let seconds = 0, last: number | undefined;
  const back = () => {
    if (document.visibilityState === 'hidden') last = undefined;
    else if ([...packs.values()].includes('failed')) again([...packs.keys()]);
  };
  window.addEventListener('online', back);
  document.addEventListener('visibilitychange', back);
  const board = new Board(map), marks = new TablePage(canvas, redraw, (why) => { if (!disposed && !owner.aborted) lost(String(why)); }), poser = unitPoser();
  let uploaded: RenderInput['view'] | undefined;
  let shores: { seat: string; tiles: RenderInput['view']['tiles']; bends: string; of: ShoreField } | undefined;
  let towns: ReadonlySet<number> = new Set();
  let works: ReadonlySet<number> = new Set(), workSides: ReadonlyMap<number, WorkSide> = new Map(), moved = false;
  let wonders: ReadonlySet<number> = new Set();
  let landmarks: ReadonlySet<number> = new Set();
  /** Whether the board has worked out the map it holds. A lot of new land takes it a few frames, and the last picture stays up meanwhile. */
  let ready = false;
  let shown = false;
  let shapesBy: number | undefined;
  let stalled = 0;
  let fullAt: number | undefined;
  /** Frames drawn since every solid piece was in, the first of them included. */
  let whole = 0;

  /** What the renderer holds of this seat's view. A turn that plays back changes one thing at a time. */
  let sent = { seat: '', packets: new Map<string, string>() };
  /** The events of the turn the board was last told of. */
  let told = NO_EVENTS;
  /** The view that turn ends in. */
  let ended: RenderInput['view'] | undefined;
  /** The claims held back when the borders were last sent. */
  let claims = '';

  function send(view: RenderInput['view'], events: NonNullable<RenderInput['events']>, settled: RenderInput['view']) {
    const seat = [view.me, view.width, view.height].join();
    // A failed upload starts over.
    const held = uploaded && sent.seat === seat ? sent.packets : new Map<string, string>(), last = uploaded;
    ready = false;
    if (!held.size) shown = false;
    uploaded = undefined;
    if (sent.seat !== seat) marks.forget();
    sent = { seat, packets: held };
    const changed = (method: string, packet: string) => held.get(method) !== packet && !!held.set(method, packet);
    const put = (method: 'update' | 'update_cities' | 'update_improvements' | 'update_sites' | 'update_landmarks' | 'update_fish' | 'update_caravans', packet: string) => { if (changed(method, packet)) map[method](packet); };
    // An older save, or a turn taken back.
    if (last && view.turn < last.turn) map.look_away();
    const land = last?.tiles !== view.tiles || !held.size;
    if (land) put('update', terrainRevision(view));
    // Every town the seat knows bends the rivers beside it, in sight or remembered.
    const known = view.cities.map((c) => tileIndex(c.pos, view.width, view.height)).filter((i) => view.tiles[i]?.explored).sort((a, b) => a - b), bends = known.join();
    if (shores?.tiles !== view.tiles || shores.seat !== seat || shores.bends !== bends) {
      const of = shores?.seat === seat ? shores.of : new ShoreField(view.width, view.height);
      shores = undefined;
      for (const p of of.update(view, new Set(known))) map.update_shores(new Uint32Array(of.size), new Uint32Array([p.x, p.y, p.w, p.h]), p.bytes);
      shores = { seat, tiles: view.tiles, bends, of };
    }
    put('update_cities', JSON.stringify([view.me, townRows(view)]));
    put('update_improvements', JSON.stringify([view.me, improvementPacket(view)]));
    put('update_sites', JSON.stringify([view.me, sitePacket(view)]));
    put('update_landmarks', JSON.stringify([view.me, landmarkPacket(view)]));
    if (land) put('update_fish', JSON.stringify([view.me, fishPacket(view)]));
    if (land) {
      const roads = Uint8Array.from(view.tiles, (t) => t.explored ? edges(t.road ?? 0) : 0);
      if (changed('update_roads', String(roads))) map.update_roads(roads);
    }
    put('update_caravans', JSON.stringify([view.me, caravanPacket(view), shutTiles(settled, events)]));
    if (land && view.tiles.some((t) => t.explored && t.terrain === 'Tundra')) needGround('Tundra');
    uploaded = view;
  }

  return {
    board,
    draw(input, level = quality, unitSquads = squads) {
      if (disposed || owner.aborted) return false;
      const { view, cam } = input;
      if (map.busy()) {
        const now = performance.now();
        stalled += Math.min(now - (fullAt ?? now), GAP_MS);
        fullAt = now;
        if (stalled > STALL_MS) throw new Error('WebGPU queue stopped responding');
        return 'defer';
      }
      stalled = 0;
      fullAt = undefined;
      const began = performance.now(), events = input.events ?? NO_EVENTS, settled = input.settled ?? view, fresh = uploaded !== view || told !== events || ended !== settled;
      // The board chooses which packs to request before it draws the next frame.
      const changed = level !== quality;
      if (changed) {
        map.set_low_quality(level === 'low');
        quality = level;
      }
      if (unitSquads !== squads) {
        map.set_unit_squads(unitSquads);
        squads = unitSquads;
      }
      if (fresh) send(view, told = events, ended = settled);
      const hold = input.moments?.hold.sig ?? '';
      if (fresh || hold !== claims) {
        const sides = borders(input), packet = String(sides);
        // The marks page moves the line in this same frame. A mine or a quarry may turn to keep off it.
        if (sent.packets.get('update_borders') !== packet) { map.update_borders(sides); sent.packets.set('update_borders', packet); ready = false; moved = true; }
        claims = hold;
      }
      const cast = poser.cast(input);
      if (cast) map.update_units(JSON.stringify([view.me, cast]));
      const came = unpack();
      if (came) ready = false;
      if (fresh || cast || came || changed) {
        gather();
        lookAhead();
        towns = new Set(map.towns());
        landmarks = new Set(map.landmarks());
        // A solid wonder has its hex to itself, also where the seat last saw a field.
        works = new Set([...map.works(), ...landmarks]);
        moved = true;
        wonders = new Set(map.wonders());
      }
      layGrounds();
      if (!ready) {
        const most = shown ? TURN_MS : READY_MS;
        shapesBy ??= began + SHAPES_MS;
        board.waiting = true;
        if (!shown && began < shapesBy && map.packs_wanted().some((name) => SHAPES.has(name) && onItsWay(name) && !fails.has(name))) return 'defer';
        do ready = map.get_ready(); while (!ready && performance.now() - began < most);
        if (!ready || shown && performance.now() - began > APART_MS) return 'defer';
      }
      board.waiting = false;
      // Only now have the works been set out.
      if (moved) { const s = map.work_sides?.() ?? []; workSides = new Map(Array.from({ length: s.length / 4 }, (_, i) => [s[4 * i]!, { x: s[4 * i + 1]!, y: s[4 * i + 2]!, reach: s[4 * i + 3]! }])); moved = false; }
      const poses = poser.pose(input, performance.now()), { rows, places, dust, settling } = poses;
      const standing = new Set(map.pose_units(rows));
      input.flyers = poser.looks(poses, standing);
      let painted: Map<number, { x: number; y: number }> | undefined;
      for (const [id, at] of places) if (!standing.has(id)) { places.delete(id); (painted ??= new Map()).set(id, at); }
      input.modeledWonders = wonders;
      marks.update(input, map);
      board.look(cam, input.width, input.height);
      const time = input.time / 1000;
      const next = input.reducedMotion ? 0 : last === undefined ? seconds || time : seconds + Math.max(0, time - last);
      if (!map.draw_view(canvas.width, canvas.height, next)) return 'defer';
      seconds = next;
      last = input.reducedMotion ? undefined : time;
      board.ambient = input.reducedMotion ? 0 : map.ambient();
      shown = true;
      // Only a view that is already drawn asks for more detail.
      if (map.packs_close().some((name) => !packs.has(name) || packs.get(name) === 'here')) gather();
      // A range that should look otherwise turns while it is out of view, in the same small steps as a turn of the game.
      const turned = map.turn_range();
      if (turned) ready = false;
      if (settling || turned || map.painting() || map.rising()) redraw();
      if (whole || !map.painting() && map.packs_wanted().every((name) => fails.has(name))) whole++;
      input.modeledCities = towns;
      input.modeledImprovements = works;
      input.workSides = workSides;
      input.modeledLandmarks = landmarks;
      input.modeledUnits = places;
      input.dust = dust;
      input.paintedUnits = painted;
      // Once painted, a ruin stays painted until its piece is in, also while a pack that failed is asked for again.
      input.ruinsOnTheirWay = ruinsWait !== undefined && onItsWay('works') && !fails.has('works');
      input.paintedWoods = fails.has('trees') && packs.get('trees') !== 'here';
      return true;
    },
    // The GPU holds two frames at most, so it has finished the first once it takes a third.
    complete: () => whole > 2 || whole > 0 && !map.has_pending_frame(),
    dispose() {
      if (disposed) return;
      uploaded = undefined;
      window.removeEventListener('online', back);
      document.removeEventListener('visibilitychange', back);
      waits.forEach(clearTimeout);
      clearTimeout(ruinsWait);
      for (const files of packs.values()) if (typeof files !== 'string') letGo(Object.values(files));
      packs.clear();
      owner.removeEventListener('abort', dropEarly);
      dropEarly();
      marks.dispose();
      map.free();
      release();
    },
  };
}
