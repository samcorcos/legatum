// Tries one shot before it goes into launch.media.ts: a place in a game between AI empires, two cameras, and the turns to play (`Watched` in stage.ts).
//   MEDIA_DRAFT=8 MEDIA_SHOT='{"name":"x","save":"app/e2e/saves/media/...","at":{"q":10,"r":18},"from":{"zoom":2.6,"lean":28,"turn":0},"to":{"zoom":3,"lean":25,"turn":8},"frames":480,"turns":2}' \
//     npx playwright test -c playwright.media.config.ts try.media.ts
// It takes a list of shots too.
import { test, watched, type Watched } from './stage';

const shots: (Watched & { name: string })[] = [JSON.parse(process.env.MEDIA_SHOT ?? '[]')].flat();
for (const [i, shot] of shots.entries()) test(`try ${i + 1}: ${shot.name}`, async ({ page }) => {
  test.setTimeout(3_600_000);
  await watched(page, shot.name, shot);
});
