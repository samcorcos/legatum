// The Guide as the live site has it, so a change to the rules needs no deploy here.
import { sectionsOf, type GuideFile, type Section } from "./prompt.ts";

/** The website's own Pages address: outside this Worker's zone, so its rules never touch the request. */
export const SITE = "https://legatum-game.pages.dev";

interface Guide { build: string; rules: number; sections: Section[] }
let kept: Guide | null = null;

/** The live Guide and the rules version it is for. `versions.json` lists the site's own build first; the Guide is read again only when that changes. */
export async function liveGuide(): Promise<Guide> {
  const signal = AbortSignal.timeout(2_500);
  const read = async <T>(path: string): Promise<T> => {
    const r = await fetch(`${SITE}/${path}`, { signal });
    if (!r.ok) throw new Error(`${path}: ${r.status}`);
    return r.json();
  };
  const live = async () => (await read<{ builds: [{ id: string; rules: number }] }>("versions.json")).builds[0];
  const { id: build, rules } = await live();
  if (kept?.build === build) return kept;
  const sections = sectionsOf(await read<GuideFile>("guide/phone.json"));
  // A deploy in between: this Guide may be for either build.
  if (!sections.length || (await live()).id !== build) throw new Error("the site is changing");
  return kept = { build, rules, sections };
}
