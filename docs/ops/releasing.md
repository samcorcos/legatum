# Releasing Legatum

The continuously deployed public release is the web build ("Play in your browser") at https://playlegatum.com (a custom domain on the Cloudflare Pages project `legatum-game`; https://legatum-game.pages.dev serves the same deploy and stays, because a browser keeps saves per address and games begun there live there), with the
online lobby's relay (`infra/relay`) beside it. The unsigned desktop app builds (Windows, macOS, Linux) wrap the same web bundle and have their own section below. All release workflows run via GitHub Actions from this repository. No secret value is written here or anywhere in the repository; secrets live
only in the repository's Actions settings (Settings → Secrets and variables → Actions).

## The web build (Cloudflare Pages)

`.github/workflows/deploy-web.yml` runs on manual dispatch (`workflow_dispatch`) and on pushes to `master` that
touch web-build inputs (`app/**` excluding `*.test.ts(x)` and `app/e2e/tour/**`, `crates/core/**`, `crates/client/**`,
`crates/ai/**`, `crates/wasm/**`, `crates/render/**`, `crates/map-web/**`, `assets/tabletop/**`, `.cargo/**`, `Cargo.toml`, `Cargo.lock`,
`rust-toolchain.toml`, `.nvmrc`, `scripts/build-wasm.sh`, `scripts/build-map-web.sh`, `scripts/build-web.sh`,
`tools/release/**`, or `.github/workflows/deploy-web.yml`).
Docs-only, skill and sim/analysis pushes, and pushes limited to the excluded test paths above, intentionally create no deploy run, so they
do not rebuild an identical bundle. New pushes no longer cancel a running deploy. GitHub keeps only the last run to
enter the pending slot, so a `cancelled` run usually means a later one carries its commit. When checking deploy health
against a newer `master` commit that has no run of its own, compare the last green deployed commit against the
intervening diff (confirming no web-build input changed) or report it unverified rather than assuming a missing run is
healthy. For recovery or a forced deploy, start a fresh manual run (`workflow_dispatch`) on `master` and verify the
deployed SHA. Don't rerun an old run, which publishes its old commit, and don't dispatch from another branch, which can
displace a waiting `master` run and then deploy nothing.

When triggered, the workflow builds the engine as WebAssembly and the web UI (`scripts/build-web.sh`), plays a short
game against the result on a plain static server (`npm run e2e:hosted` in `app/`), creates the Cloudflare Pages
project if it does not exist, and deploys `app/dist` as the production deployment. It never runs for pull requests.
Without the two secrets it passes with a notice and deploys nothing, so forks stay green.

When nothing the engine or the 3D map is built from has changed since an earlier deploy (`scripts/wasm-cache-key.py` lists
every input), the workflow reuses that deploy's finished engine or 3D map instead of building it again, which saves about
5 minutes. It saves one only after the browser tests pass with it. A reused engine still reports the commit it was built
from (`engine_commit` in game records), so use `versions.json` or the title screen for the commit the site is on. A manual
run always builds both from source.

### One-time setup

1. Create a Cloudflare account (the free plan is enough) and note the **Account ID** (dashboard → Workers &
   Pages, right-hand column).
2. Create an API token (My Profile → API Tokens → Create Token → Custom token) with one permission:
   **Account → Cloudflare Pages → Edit**, limited to that account.
3. Add the repository secrets and, if needed, the variables below.
4. Run the workflow manually (Actions → Deploy web → Run workflow) or push a web-build change to `master`. The
   run's summary shows the address.
5. If the address is not `https://playlegatum.com`, correct it in the two places it is written: `homepage` in
   `app/package.json` (the link-preview tags are built from it) and the "Play in your browser" link in
   `README.md`. Then check a preview of the link with a card validator before announcing it.

| Name | Kind | What it is |
| --- | --- | --- |
| `CLOUDFLARE_API_TOKEN` | secret | The API token from step 2. It can edit Pages projects in that one account and nothing else. |
| `CLOUDFLARE_ACCOUNT_ID` | secret | The Cloudflare account that owns the Pages project. |
| `CLOUDFLARE_PAGES_PROJECT` | variable, optional | The Pages project name. Default `legatum-game` (`legatum` belongs to someone else). Project names are unique across Cloudflare: if `legatum-game` is taken, creation fails with a clear message; set this to a free name. The address becomes `https://<name>.pages.dev`. |
| `LEGATUM_SITE_URL` | variable, optional | The public address used in the link-preview tags, for a custom domain. Default: `homepage` in `app/package.json`. |
| `LEGATUM_GAMES_URL` | variable, optional | The game-upload Worker (`infra/games`, deployed separately). Set, every game played on the site except automated sessions is uploaded there and the page may connect to it; unset, no game records are uploaded. A custom domain must also be added to `ALLOWED_ORIGINS` in `infra/games/wrangler.jsonc`, or the Worker refuses its uploads (they stay queued in the browser). |
| `LEGATUM_ACCOUNTS_URL` | variable, optional | The accounts Worker, deployed separately. Set, players can sign in and sync their saves; unset, there is no sign-in. See `infra/accounts/README.md`. |
| `LEGATUM_ASK_URL` | variable, optional | The typed-questions Worker (`infra/ask`, deployed separately): `https://ask.playlegatum.com`. Set, a player who agrees can have Claude answer questions typed in the command bar, and the page may connect to it; unset, the bar gives only its written answers and sends nothing. Set it only after the steps in `infra/ask/README.md`. |
| `LEGATUM_FEEDBACK_URL` | variable, optional | The feedback Worker (`infra/feedback`, deployed separately): `https://feedback.playlegatum.com`. Set, the game offers Send feedback, which posts public issues, and the page may connect to it; unset, nothing offers it. Set it only after the steps in `infra/feedback/README.md`. |
| `LEGATUM_ASK_DEPLOY` | variable, optional | `on` lets `.github/workflows/ask.yml` deploy the typed-questions Worker from `master`. Set it only after the billing and hosting checks in `infra/ask/README.md`. |

### What the hosted build is

Static files only; there is no game server: the engine runs in the player's browser as WebAssembly. Online play
runs in the host player's tab and goes through the relay (`infra/relay`, `plans/online-play.md`):
`scripts/build-web.sh` bakes the relay's address in (`LEGATUM_RELAY_URL`, default the live relay, `none` for a build
without online play) and writes it into the page's `connect-src`. Single player, online co-op,
autosave (browser storage) and Save to file / Load Game (download and upload) work.
`app/hosted/_headers` sets the security headers, long caching for the hashed files, and a content type Cloudflare
compresses for the 3D map's binary files (a new kind of file there needs its own rule); `app/hosted/404.html`
answers unknown addresses. The title screen shows `Version <app version> · web <commit>`, and a production build adds ` · Last updated <date time>` on the same line: the build's UTC time (`__BUILD_TIME__` in `app/vite.config.ts`, `LEGATUM_BUILD_TIME` overrides it), shown in the player's own time zone (`app/src/buildTime.ts`). Each kept build (`tools/release/keep-builds.mjs`) carries its own time. Dev builds leave it off.

With `LEGATUM_GAMES_URL` set, the build uploads every game's record except automated sessions (names removed) to that Worker, the
title screen says so in one line, and `_headers` adds the Worker to `connect-src`. See `infra/games/README.md`.

To build and check it locally:

```sh
scripts/build-web.sh
cd app && npm run e2e:hosted
```

When the build has `LEGATUM_GAMES_URL`, automated browsers suppress uploads by default (`app/src/platform/gameUpload.ts`). The hosted test checks both that an automated session sends nothing and (via a loopback-only test opt-in after intercepting the upload origin) that the upload path still sends a game to the Worker without reaching the real bucket. To check that path locally, build with any URL, for example `LEGATUM_GAMES_URL=https://legatum-games.example.workers.dev scripts/build-web.sh`, then run `npm run e2e:hosted`.

### Games left open across a deploy

Every built file is named by its content, and Pages serves only the newest deployment, so a deploy would take away
the art (and lazy code) that a tab opened before it still asks for: the player sees broken images. The build keeps
them instead. With `LEGATUM_CARRY_ASSETS_FROM` set (the deploy workflow sets the live site; `scripts/deploy-preview.sh`
sets the preview's own address), `scripts/build-web.sh` runs `tools/release/carry-assets.mjs` after `keep-builds.mjs`,
copying into `app/dist/assets` every file used in the last 3 days (from `asset-history.json`, for open tabs) plus every
file referenced by a kept `v/<id>/index.html` page (for older saves). A production deploy run by hand must set it too:
`LEGATUM_CARRY_ASSETS_FROM=https://legatum-game.pages.dev scripts/build-web.sh`.

### How the site opens older saves

A deploy can also change the rules (`RULES_VERSION`), and a build refuses a save made with other rules. So every
deploy stays playable for 3 days after replacement (covering open tabs and active online rooms), and the newest
build for each `RULES_VERSION` stays playable for 30 days. `scripts/build-web.sh` runs
`tools/release/keep-builds.mjs`, which:

- gives the build an id (the commit, plus a hash of any uncommitted changes; `LEGATUM_BUILD_ID` overrides it) and
  publishes it twice: at the site root (the newest version) and at `v/<id>/`, a copy of its page with
  `<base href="../../">`, so its scripts, art, terrain and sounds load from the root. Same site, so the same autosaves.
- copies the pages of the earlier builds the live site lists (from `LEGATUM_CARRY_ASSETS_FROM`) and writes
  `versions.json`: every build the site serves, newest first, with its rules version, online protocol and title-screen
  label. Intermediate deploys for the same `RULES_VERSION` drop out after 3 days, while the newest build per
  `RULES_VERSION` stays for 30 days.
- copies back root files (terrain, wonders, audio) that an earlier build used and this one dropped.

The game reads `versions.json` (`app/src/platform/versions.ts`). Saves record the build that wrote them.

- **Continue or Load Game with a save from other rules** opens it in the build that made it, or the newest build with
  its rules: an autosave by its address (`v/<id>/?continue=<game>`, the same browser database), a chosen file
  handed over through browser storage (`?open=save`). Only when no kept build has its rules does the game refuse it.
- **Join Game** on a game whose host runs another kept build opens that build and joins (`?join=<room>`).
- **Between games**, a tab whose build is not the newest says so on Single Player's sub-line ("New games start on the
  newest version"), and Single Player and Multiplayer open the newest version (`/?menu=solo` or `multi`). A
  game in progress is never interrupted.

Builds from before `versions.json` existed can be added once by their Pages deployment address (from
`wrangler pages deployment list --project-name legatum-game`), with the rules version they ran:
`LEGATUM_KEEP_LEGACY="https://<deployment>.legatum-game.pages.dev=<id>:<rules>"`. Their files are crawled into the
build too. Such a build ignores the `?continue` address, so the player presses Continue there.

Limits: the site's `_headers` (the Content-Security-Policy) is the newest build's, so an older build whose relay or
upload Worker address changed cannot reach the old one. A save made with rules the site no longer serves is refused
as before.

Every web build, and CI's app build, also runs `tools/release/check-dist-refs.mjs`: it fails if the JS, CSS or HTML
points to a file the build does not contain (a link to a folder, such as `/`, counts when the folder has an `index.html`).
A file that only a kept older build's scripts or styles name, and that the live site had already lost and no
fallback supplied, is listed as a warning (`unavailable` in `asset-history.json`) and does not stop the build.

To bring such files back, `carry-assets.mjs --fallback https://<deployment>.legatum-game.pages.dev` asks an older
deployment for what a kept build needs and the live site has lost (only with `--from`). It never replaces a
file, and a fallback that fails only warns. Pass it in `scripts/build-web.sh` for one deploy, then remove it once that
deploy is live and logged the files as restored, with no `stopped asking` warning: the live site then carries them
itself. Used once, on 2026-12-28 (issue 2764, 109 stylesheets).

Cloudflare Pages refuses a deployment of more than 20,000 files. `scripts/build-web.sh` ends by running
`tools/release/check-file-count.sh`, which stops the build when the whole site holds more than 19,500, kept builds
included, and says what to do.

## The desktop app (Windows, macOS, Linux)

The desktop app is the web build inside an Electron shell (`desktop/`, see its README), for Steam and other stores
(maintainer, 2026-12-19, `docs/design/decisions/2026-12/19-desktop-app-returns.md`). It carries
the files the website serves, less those only the website needs (`_headers`, `_redirects`, `404.html`), the 3D map
included, plus every cinematic (`tools/release/bundle-films.mjs`, about 270 MB, checked against the manifest's SHA-256),
so it plays with no connection, and it shows a change only in a new build.

The **Desktop app** workflow (`.github/workflows/desktop.yml`) runs on a pull request or merge that changes `desktop/`,
the workflow, `app-dist.yml`, `tools/release/app-dist.sh` or `tools/release/bundle-films.mjs`, or by hand
(Actions → Desktop app → Run workflow):

1. `dist` builds `app/dist` through `app-dist.yml` (`tools/release/app-dist.sh`).
2. `package` runs once each on Linux, Windows and macOS: the shell's unit tests, then `electron-builder`
   (Windows zip, macOS universal zip, Linux tar.gz and AppImage), then the offline play test on the packaged app
   (`desktop/e2e/offline.spec.ts`). The packages stay as workflow artifacts for 14 days.

Nothing is signed or published yet. Still to do before a store release: a Steamworks app ID and upload (SteamPipe),
the Steam features (achievements, Steam Cloud, overlay), Apple notarization for macOS, Windows code signing for
direct downloads, an auto-updater for direct downloads, and the `legatum://app` origin in the games and accounts
Workers' `ALLOWED_ORIGINS` (`infra/`), so the app can upload games and sign in.

## Third-party licence notices

Every distributed build carries `THIRD_PARTY_LICENSES.txt`, written by `tools/release/third-party-licenses.mjs`
from the locked dependency graph: the crates in the build, the production npm packages and the two bundled fonts
with their SIL Open Font License texts. The web build serves it at `/THIRD_PARTY_LICENSES.txt` and shows it in
the game under How to Play → Credits → Open-source licences.
A crate that ships no licence file gets the standard text from `tools/release/license-texts/`; the script fails
and names the crate when that folder has no text for its licence.

## Playtest builds

A playtest is the web build of a branch; its checks are described in the `legatum-workflow` skill and
`tools/release/check.sh`.
