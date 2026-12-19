# The iPhone app plays a whole game offline; the website need not

2026-12-19, issue 2268. Maintainer: "The website does not need to work off-line only the mobile version. Please add all the music as well. It's OK if the mobile app is large."

**Decision.** The iPhone app carries everything a solo game uses, so it plays with no connection (airplane mode): the engine, art, every sound and music track, and every cinematic. App size is not a constraint. The website stays online-only: no service worker or offline cache.

**Why.** Offline play is for travel, and on a phone the travel device is the app. An offline cache on the website would add an update path to every visitor (stale builds, cache eviction, a kill switch) for a need the app already meets.

**How.** The app always shipped the whole web build (music included). The films were the only thing it streamed: `tools/release/bundle-films.mjs` now packs all of them (about 270 MB) into the app's build, checked against the manifest's SHA-256, and `filmUrl()` plays the packed copy in the app. Online play, accounts and voice feedback still need a connection; game uploads wait on the phone and go when it is back.
