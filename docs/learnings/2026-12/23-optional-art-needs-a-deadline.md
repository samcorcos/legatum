## 2026-12-23: Optional art needs a deadline

- Cause: `App.tsx` holds every screen on "Loading" until `terrainSpritesReady()` settles, and that waited for about 170 optional pictures with `Promise.all`. A failed picture resolves, but a request that never answers fires neither `load` nor `error`, so the screen waited forever.
- Reproduction: open the title, stop Chromium's network process (`kill -STOP`), click Single Player. The setup screen never opens; it opens as soon as the process resumes.
- Changed: the wait ends when no picture has loaded or failed for 30 seconds (`ART_WAIT_MS` in `artWait.ts`), and the map draws with the art it has. Whether forests use the tree pieces is decided at that moment, so late art cannot change chunks already drawn.
- The clock restarts at every picture. A limit on the whole wait would give a slow connection that is still loading steadily the plain drawn forests for the whole session. A new terrain loader must wrap its pictures in `counted`.
- Not proven: this is one way to get the 180-second timeout seen once on a fresh start (#2819). That timeout never came back in 1,180 cold starts under load, so its own trigger is unknown. The lobby's code download still has no deadline.
