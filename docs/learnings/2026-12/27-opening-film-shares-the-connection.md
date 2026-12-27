## 2026-12-27: The opening film stuttered because the game loaded underneath it (#3502)

- **Cause:** the film streams at about 8.7 Mbps and was first asked for as the game opened, beside 220 to 330 other files in its first 3 seconds (`artWarm.ts`, and the 3D map's models). At 25 Mbps with the 3D map it ran dry and froze for 1.3 s. A second game read everything from the cache, so it looked fine.
- **Now:** the setup and staging screens fetch the film (`celebrate/openingFilm.ts::warmOpeningFilm`), and while `useOpeningFilmUp` is true the art warm-up, the map's drawing and the 3D map's start all wait (the opt-in `?rustmap=1` map does not). New background work at the start of a game must wait for it too.
- **To measure a film,** throttle the connection and use a new browser context: `requestVideoFrameCallback` gaps and `waiting` events show the stall; dropped-frame counts stayed at zero through it. A fast connection hides it.
