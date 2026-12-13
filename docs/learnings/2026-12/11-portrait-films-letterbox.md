# Landscape films on portrait phones: letterbox, don't crop (2026-12-11)

Every in-game film (opening, era, first contact, wonder, natural wonder, first unit, barbarian raid, victory, defeat) plays through one component, `app/src/celebrate/Cinematic.tsx`. It used `object-fit: cover`, which on a portrait-locked iPhone shows only the middle ~30% of a 16:9 film: two people in a two-shot vanish off the edges. An `(orientation: portrait)` rule now letterboxes the full frame edge to edge with the caption above and Skip below; desktop keeps the full bleed.

Gotchas:
- An aspect-ratio threshold above 1 (an early draft used 6/5) also catches short landscape windows such as 600x500, where the caption has no room and is pushed off the top. Use orientation for the letterbox, show the caption only from 3:4, and size the bands as grid rows with content minimums so a long title moves the film instead of overflowing.
- The caption must not be a `<p>`: inside the game-over dialog `.gameover p` sets italic 18 px grey type and won.
- Still paintings behind cards (era takeover, people intro, game over, alarms) crop acceptably in portrait because their subject sits near the centre and the card carries the content; only moving film loses its subject.
- Films are hosted on cinematics.playlegatum.com, which the cloud and Mac-VM proxies block. Layout tours run with `MEDIA_FILMS_DIR` pointing at local `<sha256>.mp4` files; any 16:9 clip (e.g. made with ffmpeg from an era painting) is enough to judge the frame.
