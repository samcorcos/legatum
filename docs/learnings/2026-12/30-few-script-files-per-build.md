# 2026-12-30: one renamed script renames nearly all of them

- The live site keeps every build's files for days (`tools/release/keep-builds.mjs`), and a deploy stops when the site holds too many (`tools/release/check-file-count.sh`). On 30 December `assets/` held 17,014, of which 14,041 were scripts from 318 builds (#4405).
- Vite names scripts by content, and they import each other by name. The entry names every lazy screen, and every lazy screen imports the entry, so any change renames the whole circle. Of eight deploys compared, each renamed 33 or 34 of 36 scripts, while five had changed 1 to 4 of them.
- So the number of scripts per build is what fills the site. `codeSplitting.groups` in `app/vite.config.ts` puts lazy screens into a few files: 36 scripts became 13 with the 3D map, and 9 style sheets became 5.
- Grouping can make a screen load far too much, and the imports of the chunk you open don't show all of it. Each of these loaded the whole game: the menus, because both use the terrain code; the idle title screen, because it fetches `artWarm`; and the lobby's 3D map warm-up, because it needs `render`. What two groups share needs its own group.
- After changing the lists, open a fresh title screen and the lobby in a browser and add up what they fetch without a click. The idle title went from 732 to 738 KB of compressed scripts.
- An import map would stop the renaming altogether, but it must be an inline script, which the site's Content-Security-Policy forbids.
