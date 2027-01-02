// The Guide as the live site (and earlier kept commits) have it, so a change to the rules needs no deploy here.
import { sectionsOf, type GuideFile, type Section } from "./prompt.ts";

/** The website's own Pages address: outside this Worker's zone, so its rules never touch the request. */
export const SITE = "https://legatum-game.pages.dev";
/** Where an earlier kept build's exact Guide is read from, using the commit hash listed in `versions.json`. */
export const REPO = "https://raw.githubusercontent.com/samcorcos/legatum";

interface SiteBuild { id: string; rules: number; commit?: string }
const HEX = /^[0-9a-f]{7,40}$/;
const MAX_CACHED = 16;
const cache = new Map<string, Section[]>();

const getCached = (key: string): Section[] | undefined => {
  const hit = cache.get(key);
  if (!hit) return undefined;
  cache.delete(key);
  cache.set(key, hit);
  return hit;
};
const remember = (key: string, sections: Section[]): Section[] => {
  if (cache.size >= MAX_CACHED && !cache.has(key)) cache.delete(cache.keys().next().value!);
  cache.set(key, sections);
  return sections;
};

/**
 * The Guide sections for a game's rules version, or null when that version is not among the builds the site serves
 * (or has no matching Guide). `versions.json` lists the newest build first and kept earlier builds after it; the
 * newest rules version reads `guide/phone.json` from the live site, and earlier kept rules versions read that build's
 * exact `app/public/guide/phone.json` by its commit hash so older games are never answered from newer rules.
 */
export async function guideFor(rules: number): Promise<Section[] | null> {
  const signal = AbortSignal.timeout(2_500);
  const read = async <T>(url: string): Promise<T> => {
    const r = await fetch(url, { signal });
    if (!r.ok) throw new Error(`${url}: ${r.status}`);
    return r.json();
  };
  const list = async () => (await read<{ builds: SiteBuild[] }>(`${SITE}/versions.json`)).builds;
  const builds = await list();
  const latest = builds?.[0];
  if (!latest) throw new Error("versions.json: empty");
  const match = builds.find((b) => b.rules === rules);
  if (!match) return null;

  if (match.rules === latest.rules) {
    const key = `live:${latest.id}`;
    const hit = getCached(key);
    if (hit) return hit;
    const sections = sectionsOf(await read<GuideFile>(`${SITE}/guide/phone.json`));
    // A deploy in between: this Guide may be for either build.
    if (!sections.length || (await list())?.[0]?.id !== latest.id) throw new Error("the site is changing");
    return remember(key, sections);
  }

  const commit = typeof match.commit === "string" && HEX.test(match.commit) ? match.commit : null;
  if (!commit) return null;
  const key = `commit:${commit}`;
  const hit = getCached(key);
  if (hit) return hit;

  const r = await fetch(`${REPO}/${commit}/app/public/guide/phone.json`, { signal });
  if (r.status === 404) return null;
  if (!r.ok) throw new Error(`guide@${commit}: ${r.status}`);
  const sections = sectionsOf(await r.json() as GuideFile);
  if (!sections.length) throw new Error(`guide@${commit}: empty`);
  return remember(key, sections);
}
