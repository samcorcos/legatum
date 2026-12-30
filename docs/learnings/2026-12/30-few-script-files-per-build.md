# 2026-12-30: one renamed script renames nearly all of them

- The live site keeps every build's files for days (`tools/release/keep-builds.mjs`), and `carry-assets.mjs` stops deploys above 18,000 files. On 30 December it held 17,014, of which 14,041 were scripts from 318 builds (#4405).
- Vite names scripts by content, and they import each other by name. The entry names every lazy screen, and every lazy screen imports the entry, so any change renames the whole circle. Of eight deploys compared, each renamed 33 or 34 of 36 scripts, while five had changed 1 to 4 of them.
- So the number of scripts per build is what fills the site. `codeSplitting.groups` in `app/vite.config.ts` puts lazy screens into a few files: 35 scripts became 11, and 9 style sheets became 5.
- Grouping can make a screen load far too much. Grouping only `game` and `menus` made the menus load the whole game (454 KB compressed, from 41), because both use the terrain code. What two groups share needs its own group. Check what each group imports after changing the lists.
- An import map would stop the renaming altogether, but it must be an inline script, which the site's Content-Security-Policy forbids.
