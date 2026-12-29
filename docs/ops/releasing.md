# Releasing Legatum

The continuously deployed public release is the web build ("Play in your browser") at https://playlegatum.com (a custom domain on the Cloudflare Pages project `legatum-game`; https://legatum-game.pages.dev serves the same deploy and stays, because a browser keeps saves per address and games begun there live there), with the
online lobby's relay (`infra/relay`) beside it. Separate packaged shells—the manual iPhone TestFlight build and the unsigned desktop app builds (Windows, macOS, Linux)—wrap the same web bundle and are described in their own sections below. All release workflows run via GitHub Actions from this repository. No secret value is written here or anywhere in the repository; secrets live
only in the repository's Actions settings (Settings → Secrets and variables → Actions).

## The web build (Cloudflare Pages)

`.github/workflows/deploy-web.yml` runs on manual dispatch (`workflow_dispatch`) and on pushes to `master` that
touch web-build inputs (`app/**` excluding `*.test.ts(x)` and `app/e2e/tour/**`, `crates/core/**`, `crates/client/**`,
`crates/ai/**`, `crates/wasm/**`, `crates/render/**`, `crates/map-web/**`, `assets/tabletop/**`, `.cargo/**`, `Cargo.toml`, `Cargo.lock`,
`rust-toolchain.toml`, `.nvmrc`, `scripts/build-wasm.sh`, `scripts/build-map-web.sh`, `scripts/build-web.sh`,
`tools/release/**`, `docs/media/legatum-teaser.mp4`, or `.github/workflows/deploy-web.yml`).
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
| `LEGATUM_GAMES_URL` | variable, optional | The game-upload Worker (`infra/games`, deployed separately). Set, every game played on the site is uploaded there and the page may connect to it; unset, no game records are uploaded. A custom domain must also be added to `ALLOWED_ORIGINS` in `infra/games/wrangler.jsonc`, or the Worker refuses its uploads (they stay queued in the browser). |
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
`app/hosted/_headers` sets the security headers and long caching for the hashed files; `app/hosted/404.html`
answers unknown addresses. The title screen shows `Version <app version> · web <commit>`, and a production build adds ` · Last updated <date time>` on the same line: the build's UTC time (`__BUILD_TIME__` in `app/vite.config.ts`, `LEGATUM_BUILD_TIME` overrides it), shown in the player's own time zone (`app/src/buildTime.ts`). Each kept build (`tools/release/keep-builds.mjs`) carries its own time. Dev builds leave it off.

With `LEGATUM_GAMES_URL` set, the build uploads every game's record (names removed) to that Worker, the
title screen says so in one line, and `_headers` adds the Worker to `connect-src`. See `infra/games/README.md`.

To build and check it locally:

```sh
scripts/build-web.sh
cd app && npm run e2e:hosted
```

When the build has `LEGATUM_GAMES_URL`, the hosted test answers requests to that Worker itself (no test game reaches the real bucket) and fails if no upload was sent. To check that path locally, build with any URL, for example `LEGATUM_GAMES_URL=https://legatum-games.example.workers.dev scripts/build-web.sh`, then run `npm run e2e:hosted`.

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

## The iPhone test build (TestFlight)

Testers on iPhones get the game as an app through TestFlight. The app is the web build inside a native shell
(`mobile/`, see its README): the game files are copied into it when it is built, so it does not follow the
website. A phone change reaches testers only when a new build is cut.

The maintainer paused automatic iPhone builds on 2026-12-27 (#3379). Only a separate, explicitly
requested iPhone session runs **Actions → iPhone test build → Run workflow**. Pull requests, labels,
merges and schedules cannot trigger it. Web releases proceed independently.

- For an unsigned check, select the branch and leave both **upload** and **screens_of** unset.
- For Simulator pictures, follow [the native tour instructions](../../mobile/README.md#screenshots-of-the-native-screens).
- **Do not upload a build until #3901 and #3931 are done.** Every new game plays missions (#3872), and the native app has no screen to
  begin one, so iPhone players could not score through them. New games also use Industry (#3930). Verify native supply and equipment requirements before upload.
- For an explicitly requested TestFlight release, select `master`, leave **screens_of** blank and check
  **upload**. The optional version defaults to the version in `app/package.json`. Check the release notes
  and confirm the intended commit before dispatch.

Ordinary CI still builds and tests shared Rust code on Linux, including `crates/native`, `crates/client`,
`crates/render` and `crates/wasm`. Grouped Dependabot npm updates still include `/mobile` and do not
require a Mac build. The hosted native engine test below runs only during a manual full iPhone build.

1. `web` builds `app/dist` through the shared `app-dist.yml` workflow (`tools/release/app-dist.sh`, the same files
   the desktop app gets): `scripts/build-web.sh` as the website's deploy runs it, less the files only the website
   needs (the teaser video, `_headers`, `404.html`), with every cinematic packed in (`tools/release/bundle-films.mjs`,
   about 270 MB, checked against the manifest's SHA-256). The website streams the
   films; the app carries them so a whole game plays with no connection (maintainer, 2026-12-19,
   `docs/design/decisions/2026-12/19-iphone-app-plays-offline.md`).
2. `native-engine` plays that build in Chromium with WebAssembly removed, its engine calls answered by the native
   engine (`crates/native`, built for Linux as `legatum-engine-stdio`; `app/e2e-hosted/native-engine.spec.ts`), and
   checks a save made that way loads back. The phone runs the engine as native code, not WebAssembly, so the game
   plays with Lockdown Mode on (maintainer, 2026-12-20, `docs/design/decisions/2026-12/20-iphone-native-engine.md`).
3. `ios-engine` builds the native engine for iPhones on its own Mac runner, at the same time as `web`
   (`tools/release/ios-engine.sh`: the Rust crate as a static library for the device and the simulator in one cargo
   run, packed as `LegatumEngineC.xcframework`, which is not in Git), with a Rust cache that only `master` saves.
   Built after `web` and from scratch, it was most of a pull request's half-hour wait for this workflow.
4. `archive` takes that engine and the web build, copies the web build into the shell on a Mac runner (`npx cap sync ios`), adds the native engine's Rust crates and Capacitor's licence
   notices (`mobile/scripts/add-licenses.mjs`) and builds an unsigned archive, failing if any film is missing. The build number is the UTC minute
   (`202612151530`), so each upload is higher than the last.
5. `upload` signs the archive and sends it to TestFlight, once `native-engine` has passed too. It is the only job that reads the App Store Connect key,
   and it checks out and installs nothing. Only an explicit upload on `master` can run this job.

A manual `screens_of` run checks the branch, builds the engine and captures the Simulator tour. It
keeps `native-screens` for a week. It refuses to run on `master` and skips private repositories.
It never signs or uploads an app.

Apple processes an upload for a few minutes before it shows in TestFlight. Without the secrets below the upload is skipped with a
notice.

### One-time setup

1. In App Store Connect, the app record must exist with the shell's bundle id (`com.playlegatum.legatum`).
2. Create an App Store Connect API key: Users and Access → Integrations → App Store Connect API → Team Keys, with
   the **Admin** role (signing uses a distribution certificate that Apple keeps, "cloud managed"; an Admin key can
   use it, and the first upload, on 2026-12-16, used one). Download the `.p8` file once; note the Key ID and the
   Issuer ID shown on that page. An existing key works too: its file is `AuthKey_<Key ID>.p8`, usually in
   `~/.appstoreconnect/private_keys/` on the Mac that last uploaded.
3. Add the secrets and variables below (Settings → Secrets and variables → Actions).
4. For an authorized TestFlight release, run the workflow from `master` with **upload** checked and **screens_of** blank. Leave **upload** unchecked for an unsigned build.

| Name | Kind | What it is |
| --- | --- | --- |
| `APP_STORE_CONNECT_KEY_ID` | secret | The key's 10-character Key ID. |
| `APP_STORE_CONNECT_ISSUER_ID` | secret | The Issuer ID above the list of keys. |
| `APP_STORE_CONNECT_KEY` | secret | The whole text of the `.p8` file, including its `BEGIN` and `END` lines. |
| `APPLE_TEAM_ID` | variable | The 10-character Team ID (developer.apple.com → Membership details). |
| `IOS_BUNDLE_ID` | variable, optional | Only for building under another bundle id. Default: `com.playlegatum.legatum`, the app's own, as in the Xcode project. |

The key can do anything an Admin can in App Store Connect, so it is kept to that one job. To make every upload
wait for an approval, add a GitHub environment with a required reviewer to the `upload` job.

The shell's dependencies are pinned in `mobile/package.json` and `mobile/package-lock.json`; Dependabot proposes
their updates with the other npm packages, except a new major version of Capacitor (Capacitor 9 needs Node 24;
`.github/dependabot.yml`). After a Capacitor update, run `npx cap sync ios` in `mobile/` and commit the changed
`ios/App/CapApp-SPM/Package.swift`.

From April 2027 Apple accepts only uploads built with the iOS 27 SDK. The workflow builds on `macos-26`
(Xcode 26); move its two Mac jobs to a runner with Xcode 27 before then.

## The desktop app (Windows, macOS, Linux)

The desktop app is the web build inside an Electron shell (`desktop/`, see its README), for Steam and other stores
(maintainer, 2026-12-19, `docs/design/decisions/2026-12/19-desktop-app-returns.md`). Like the iPhone app, it carries
the files the website serves plus every cinematic, so it plays with no connection, and it shows a change only in
a new build.

The **Desktop app** workflow (`.github/workflows/desktop.yml`) runs on a pull request or merge that changes `desktop/`,
the workflow, `app-dist.yml`, `tools/release/app-dist.sh` or `tools/release/bundle-films.mjs`, or by hand
(Actions → Desktop app → Run workflow):

1. `dist` builds `app/dist` through `app-dist.yml`, exactly as the iPhone build does.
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
the game under How to Play → Credits → Open-source licences. The iPhone test build adds the shell's own
packages and the Rust crates only its native engine links (`crates/native` on `aarch64-apple-ios`, minus the web
build's crates) to the same file (`mobile/scripts/add-licenses.mjs`, which runs
`third-party-licenses.mjs --append-native`). A
crate that ships no licence file gets the standard text from `tools/release/license-texts/`; the script fails
and names the crate when that folder has no text for its licence.

## Playtest builds

A playtest is the web build of a branch; its checks are described in the `legatum-workflow` skill and
`tools/release/check.sh`.
