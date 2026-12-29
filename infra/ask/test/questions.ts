// Puts the question set to the real model. README.md says what passes.
// Run: ANTHROPIC_API_KEY=... npm run questions
import guide from "../../../app/public/guide/phone.json" with { type: "json" };
import { askModel, check } from "../src/model.ts";
import { sectionsOf } from "../src/prompt.ts";
import { facts, right, set } from "./questionSet.ts";

const key = process.env.ANTHROPIC_API_KEY;
if (!key) throw new Error("set ANTHROPIC_API_KEY");
const sections = sectionsOf(guide);
const run = async ([question, want, wrong]: (typeof set)[number]) => {
  try {
    const r = check(await askModel(key, { question, facts }, sections), facts, sections);
    if (typeof r === "string") return { question, ok: false, refused: true, text: `REFUSED: ${r}` };
    return { question, ok: right(r.answer, want, wrong), leak: !want && r.answer !== null, text: r.answer ?? "(does not know)" };
  } catch (e) { return { question, ok: false, refused: true, text: `ERROR: ${(e as Error).message}` }; }
};
// The first call writes the prompt cache; the rest read it, a few at a time.
const results = [await run(set[0]!)];
for (let i = 1; i < set.length; i += 5) results.push(...await Promise.all(set.slice(i, i + 5).map(run)));
for (const r of results) console.log(`${r.ok ? "ok  " : "LOOK"} ${r.question}\n       ${r.text}`);
const passed = results.filter((r) => r.ok).length, bad = results.filter((r) => ("leak" in r && r.leak) || ("refused" in r && r.refused)).length;
console.log(`\n${passed} of ${results.length} right; ${bad} refused or answered when they should not have been.`);
process.exitCode = passed >= 29 && !bad ? 0 : 1;
