// Fetch the small paintings a screen will show before the screen opens, so its first open does not
// trickle in a hundred images (tech tree, production list, research cards). Runs in idle time, a few at a
// time, and never on a connection that asked to save data. The files are content-hashed and cached
// forever (app/hosted/_headers), so a later open reads them from the browser cache.
import { resourceThumbUrls } from './icons';
import { midUnitArtUrls, smallUnitArtUrls } from './unitArt';
import { midArtUrls, thumbArtUrls } from './unlockArt';
import { RANDOM_PORTRAIT_URL, leaderPortraitUrl, smallCrestUrl } from './brand/ornaments';
import { DEFAULT_PEOPLE } from './data';
import { eraArt, worldEra } from './celebrate/eraArt';
import { isIndustryMode } from './industry';
import { techTreeArtUrls } from './ui/techTreeArt';
import { advisorArtUrls } from './ui/advisorArt';
import setupBackdrop from './assets/art/setup-backdrop.webp';
import type { PlayerView } from './types';

const AT_ONCE = 4;
let started = false;
const diplomacyWarmed = new Set<string>();
/** Kept while in flight so the browser does not drop a fetch whose image nobody holds; released on settle so decoded bitmaps can be GC'd. */
const held = new Set<HTMLImageElement>();
export const inFlightWarmCount = () => held.size;

type Idle = (cb: () => void) => void;

/** The small paintings, plus on a dense screen (devicePixelRatio 1.5 and up) the 128 px set that 48 px pictures take there. */
export function smallArtUrls(dense = ((globalThis as { devicePixelRatio?: number }).devicePixelRatio ?? 1) >= 1.5): string[] {
  return [...new Set([...smallUnitArtUrls(), ...thumbArtUrls(), ...resourceThumbUrls(), ...(dense ? [...midUnitArtUrls(), ...midArtUrls()] : [])])];
}

/** Start fetching `urls` in the background, `atOnce` at a time; resolves when all have loaded or failed. */
export function warmImages(urls: string[], idle: Idle = (globalThis as { requestIdleCallback?: Idle }).requestIdleCallback?.bind(globalThis) ?? ((cb) => setTimeout(cb, 200)), atOnce = AT_ONCE): Promise<void> {
  const queue = [...urls];
  return new Promise((done) => {
    let running = 0;
    const next = () => {
      if (typeof Image === 'undefined') { queue.length = 0; if (!running) done(); return; }
      if (!queue.length) { if (!running) done(); return; }
      const url = queue.shift()!;
      running++;
      const img = new Image();
      held.add(img);
      img.decoding = 'async';
      img.onload = img.onerror = () => {
        img.onload = img.onerror = null;
        held.delete(img);
        running--;
        idle(next);
      };
      img.src = url;
    };
    idle(() => { for (let i = 0; i < atOnce; i++) next(); });
  });
}

/**
 * One lane for the sets below: each starts when the one asked for before it settles, so the first (the tech tree's)
 * is not sharing the connection three ways when the player opens the tree. The wait is capped at `LANE_WAIT_MS` from
 * when a set is asked for, so one stalled request cannot hold every later set; past that deadline later sets can
 * start together and overlap. The lane orders when fetches start, not when the browser downloads or draws them.
 */
export const LANE_WAIT_MS = 4000;
let lane: Promise<void> = Promise.resolve();
export const queueWarm = (urls: string[], atOnce = AT_ONCE, idle?: Idle): void => {
  const cap = new Promise<void>((go) => setTimeout(go, LANE_WAIT_MS));
  lane = Promise.race([lane, cap]).then(() => warmImages(urls, idle, atOnce));
};

/** Once per page load, when a game is on screen. Ask for it after the tree and the plates: it is several hundred files. */
export function warmSmallArt(): void {
  if (started || typeof Image === 'undefined') return;
  if ((navigator as { connection?: { saveData?: boolean } }).connection?.saveData) return;
  started = true;
  queueWarm(smallArtUrls());
}

let advisorWarmed = '';
/** The advisor stands on the map from the first turn, so his pictures come before everything else. */
export function warmAdvisorArt(view: PlayerView): void {
  if (typeof Image === 'undefined' || (navigator as { connection?: { saveData?: boolean } }).connection?.saveData) return;
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  if (!faction || advisorWarmed === faction) return;
  advisorWarmed = faction;
  queueWarm(advisorArtUrls(faction), AT_ONCE, (cb) => setTimeout(cb, 0));
}

const treeWarmed = new Set<string>();
/**
 * Warm the tech tree's own paintings first, once per people and tree (Industry's differs): about ninety files, where the whole small-art set is
 * several hundred and was still arriving when the tree first opened. Not paced by idle time: while a game starts
 * the browser grants an idle callback about a dozen times a second, which left half the tree unfetched after 3 s.
 */
export function warmTechTreeArt(view: PlayerView): void {
  if (typeof Image === 'undefined' || (navigator as { connection?: { saveData?: boolean } }).connection?.saveData) return;
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const industry = isIndustryMode(view);
  const tree = `${faction} ${industry}`;
  if (!faction || !view.research || treeWarmed.has(tree)) return;
  treeWarmed.add(tree);
  // Six at once, a browser's limit per host: nothing else is warming yet, and the tree is the screen opened soonest.
  // No idle wait between files; `decoding = 'async'` only hints that the browser may decode off the main thread.
  queueWarm(techTreeArtUrls(view.research, faction, (globalThis.devicePixelRatio ?? 1) >= 1.5, industry), 6, (cb) => setTimeout(cb, 0));
}

/** Warm the pictures a peace or War plate may show after the game reaches the map. */
export function warmDiplomacyArt(view: PlayerView): void {
  if (typeof Image === 'undefined' || (navigator as { connection?: { saveData?: boolean } }).connection?.saveData) return;
  // The desktop peace plate still paints the empire's own era; every other plate the world's (`worldEra`). Both, when they differ.
  const paintings = [eraArt((view.players.find((p) => p.id === view.me)?.era ?? 1) - 1), eraArt(worldEra(view))];
  const met = new Set(view.diplomacy.met ?? view.players.map((p) => p.team));
  // The painting fills the screen: warm the file the browser will pick, the 1920 px one past 1280 device pixels, or
  // the plate fetches it (840 KB) as it opens.
  const wide = (globalThis.innerWidth ?? 0) * (globalThis.devicePixelRatio ?? 1) > 1280;
  const urls = [...paintings.map((era) => (wide ? era?.large : era?.small)), ...view.players.filter((p) => p.team === view.team || met.has(p.team)).flatMap((p) => [leaderPortraitUrl(p.faction), smallCrestUrl(p.faction)])]
    .filter((url, i, all): url is string => !!url && all.indexOf(url) === i && !diplomacyWarmed.has(url));
  for (const url of urls) diplomacyWarmed.add(url);
  if (urls.length) queueWarm(urls);
}

let setupWarmed = false;
/**
 * From the title screen, once its own art and the map art have loaded: the setup screen's backdrop and portraits
 * (your empire's and the "?" of a random seat), so Single Player opens with its pictures already decoded.
 */
export function warmSetupArt(): void {
  if (setupWarmed || typeof Image === 'undefined' || (navigator as { connection?: { saveData?: boolean } }).connection?.saveData) return;
  setupWarmed = true;
  const urls = [setupBackdrop, leaderPortraitUrl(DEFAULT_PEOPLE), RANDOM_PORTRAIT_URL].filter((u): u is string => !!u);
  queueWarm(urls);
}
