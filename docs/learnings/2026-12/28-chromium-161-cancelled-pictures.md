# 2026-12-28: Chromium 161 reports cancelled pictures when a test intercepts requests

Every site deploy after f2562ab52 failed its smoke test with `net::ERR_ABORTED` for Switzerland's portrait and crest (#3632).
The site was fine. Playwright 1.66.1 (#3468) moved Chromium from 160 to 161. With `page.route` on, which turns the HTTP
cache off, 161 fetches a picture again each time the setup screen redraws, and cancels the copy it replaced.

- `page.route` is on only when the build has `LEGATUM_GAMES_URL`, as the deploy's does. **Reproduce a deploy failure with that
  variable set** for both the build and the test: without it the same commit passed on both browsers, on a Mac and on Actions.
- The visitor test now sets aside cancelled requests for the site's own pictures. At the end it fetches each one and checks for
  a success status, an image content type and a non-empty body; it does not decode it. Separately, it checks that Athens'
  portrait and crest are visible and loaded in the open picker (after Confirm they stay mounted in the closed dialog, so a
  check there proves nothing). The older exceptions, for uploads, films and reloads, are unchanged.
- Pull requests don't run this smoke test, so a browser bump shows up first as a failed deploy.
