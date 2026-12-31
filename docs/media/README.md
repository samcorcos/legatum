# Marketing material: what exists and how it is made

Start here when you refresh the README, a video, the banner or any store or social image. This page lists every piece, where it is used, how it is made and what makes it out of date. Change the row in the same pull request as the piece.

The look and the rules (what to show, tagline, music, what the maintainer has rejected) are in the `legatum-art` skill: "Front-door media looks like the game" in [SKILL.md](../../.claude/skills/legatum-art/SKILL.md) and [marketing-and-animation.md](../../.claude/skills/legatum-art/references/marketing-and-animation.md). They are not repeated here.

## Last full refresh

| Date | Game commit | Issue | Notes |
| --- | --- | --- | --- |
| 2026-12-30 | `b06f4b53e7` | #4417 | Everything: key art, every clip, loop and video, README, repository description |

## The pieces

### Key art

One painting is the source of every still image. Each master is archived outside git and listed in `tools/art/sources-manifest.json`; fetch it with `tools/art/fetch-sources.py`. The prompts, with every edit step, are in `app/src/assets/art/`.

| Piece | Size | Prompt | Used for |
| --- | --- | --- | --- |
| `marketing-keyart-wide.png` | 3840x2160 | `marketing-keyart-wide.prompt.txt` | all wide images |
| `marketing-keyart-tall.png` | 1600x2400 | `marketing-keyart-tall.prompt.txt` | the two tall Steam images |
| `marketing-keyart-youtube.png` | 2560x1440 | `marketing-keyart-youtube.prompt.txt` | the YouTube banner (more sky) |

Painted with Nano Banana in Google Antigravity (December 2026). Work by editing: ask for one change to the picture you have, look at it, then ask for the next. Leave space for the wordmark in the painting itself. Never let the model draw text, and never darken the picture with a gradient to make room.

### Images made from the key art

`node docs/media/src/banner.mjs <name>` makes one, `all` makes every one, and `--list` prints the names and sizes. The script adds the real wordmark and tagline. All of them are out of date when the key art, the wordmark (`app/src/assets/icons/logo-legatum.svg`) or the tagline changes.

| Name | Used in | Size | Where it is |
| --- | --- | --- | --- |
| `banner` | top of the README | 3200x1120 | `docs/media/banner.jpg` |
| `og` | the preview of a link to the game (`app/index.html`) | 1200x630 | `app/public/og.jpg` |
| `github-social` | the preview of a link to the repository | 1280x640 | store folder; uploaded by hand in GitHub's repository settings |
| `steam-header`, `steam-library-header` | Steam | 920x430 | store folder |
| `steam-small` | Steam search and lists | 462x174 | store folder |
| `steam-main` | Steam front page | 1232x706 | store folder |
| `steam-vertical` | Steam sales pages | 748x896 | store folder |
| `steam-library-capsule` | Steam library | 600x900 | store folder |
| `steam-library-hero`, `steam-library-logo` | Steam library page; the logo sits over the picture | 3840x1240, 1280x720 | store folder |
| `x-header` | X profile | 1500x500 | store folder |
| `youtube-banner` | YouTube channel | 2560x1440 | store folder |
| `discord` | Discord server | 1920x1080 | store folder |
| `avatar` | profile picture everywhere | 1024x1024 | store folder |
| `endcard-bg` | a still end card for a video cut by hand; `video.mjs` draws its own | 2560x1440 | store folder |

The store folder is `$LEGATUM_STORE_DIR`, or `~/LegatumData/media-masters/store` by default.

### README clips

Filmed from the running game by `app/e2e/media/launch.media.ts`, one test per clip, and cut to length by `docs/media/src/loops.sh`. Each is an animated AVIF at 60 frames a second plus a JPEG still with the same name. A clip with panels is out of date when that panel or the top bar changes. A clip of the map is out of date when the 3D map, its units or its lighting visibly change.

| File in `docs/media/` | Recorded clip | Shows | Starts from | Staged for the camera |
| --- | --- | --- | --- | --- |
| `loop-land` | `land` | the living map from low down | `media-alesia-t142` | no |
| `loop-ages` | `growth-a` to `growth-d` | one city in four ages, one camera | `media-rome-t16`, `-t124`, `-t208`, `-t292` | no |
| `loop-opening` | `opening` | a new game's first turns, fog lifting | a new game | the recorder plays the turns |
| `loop-battle` | `battle` | armies fighting, seen close up | `media-coast-t81` | no |
| `loop-siege` | `siege` | a modern city bombed, then taken | `media-tenochtitlan-t282` | no |
| `loop-era` | `era` | a new era's full-screen card | `media-rome-t115` | no |
| `loop-world` | `world` | from one city out to the whole continent | `media-memphis-t210` | no |
| `loop-race` | `race` | the public score | `media-race-t220` | no |
| `loop-forecast` | `forecast` | the forecast, then the attack | `media-coast-t81` | the recorder gives the order |
| `loop-factions` | `factions` | the people picker | the set-up screen | no |
| `loop-diplomacy` | `diplomacy` | a rival's answer and its reasons | `media-rome-t115` | the recorder makes the offer |
| `loop-city` | `city` | choosing what a city builds | `media-rome-t208` | no |
| `loop-research` | `research` | comparing technologies | `media-rome-t124` | no |

The saves are in `app/e2e/saves/media/`, from games between AI empires. Keep them in that folder: tests replay every save in the one above it. The engine works out every fight and every number, in staged clips too. The close-up clips hide labels, badges and border lines. A few clips also skip a full-screen film or hide the pop-up cards between turns. Nothing on the map itself is ever hidden: no unit, city or effect.

Four of these saves come from games on the old technology tree: `media-alesia-t142`, `media-front-t178`, `media-guns-t148` and `media-tanks-t234`. Use them only for clips of the map, never for one that shows research or a build list. When the old tree is removed (#3932), film those clips from new games.

Recorded for the videos only: `air` (`media-tanks-t234`), `battle-ancient` (`media-raid-t44`), `battle-cavalry` (`media-front-t178`), `battle-gunpowder` (`media-guns-t148`) and `victory` (`media-rome-t292`).

### Videos

Cut by `docs/media/src/video.mjs` from the recorded clips. Each has a storyboard in `docs/media/src/boards/` that lists its shots, captions and music. A video is out of date when a clip in it is, or when its end card is: the builder draws that from `marketing-keyart-wide.png` (`-tall` for the vertical short), the wordmark and `boards/end-card.json`.

| Video | Length | Shows | Recorded clips in it | Music | Used in |
| --- | --- | --- | --- | --- | --- |
| `trailer` | 60 s | the whole game: explore, expand, build, compete, win | every clip | "Eclipse Legion" | README; the old teaser's address |
| `battle` | 24 s | war through the ages | `air`, every `battle` clip, `siege` | "Eclipse Legion" | not posted yet |
| `ages` | 30 s | one place from first town to modern city | `growth-a` to `growth-d`, `land`, `world`, `era` | Mahler, Adagietto | not posted yet |
| `first-turns` | 30 s | playing, with the interface on | `factions`, `opening`, `diplomacy`, `research`, `city` | "Eclipse Legion" | not posted yet |
| `short` | 15 s | a clip for social posts, wide and vertical | `siege`, `battle-cavalry`, `battle-ancient`, `growth-a` to `growth-d`, `world` | "Eclipse Legion" | not posted yet |

`docs/media/trailer-poster.jpg` is the picture in the README that links to the trailer. The builder writes it beside the trailer; copy it here.

Current addresses:

| Video | Size | Address |
| --- | --- | --- |
| `trailer` | 1920x1080, for the web | [trailer](https://cinematics.playlegatum.com/marketing/trailer/77afa0389d997585949828d27685cfeeb23c9ed02fc691828263b45f26984bc8.mp4) |
| `trailer` | 2560x1440, for uploads | [trailer-1440p](https://cinematics.playlegatum.com/marketing/trailer-1440p/a2d66fd5abeff8884e1f99499121a5145db16d39f6f99c3d81bcfc4ba0421162.mp4) |
| `battle` | 2560x1440 | [battle](https://cinematics.playlegatum.com/marketing/battle/d19f051ef418d5c62a58357267faa10390f124fa282abc5af52e5ef5f48161db.mp4) |
| `ages` | 2560x1440 | [ages](https://cinematics.playlegatum.com/marketing/ages/94399b3d7cb6e7b097082a875c57692f612dcf10f8d6a08239f137982f5f8da8.mp4) |
| `first-turns` | 2560x1440 | [first-turns](https://cinematics.playlegatum.com/marketing/first-turns/bf5a337f0a7c6e44546e47f5503dad7b655074f9be0997675d6bf5129abcdd2f.mp4) |
| `short` | 1920x1080, wide | [short](https://cinematics.playlegatum.com/marketing/short/5959e0c394ec61d37e2cc7e65c2cdcc9b58cb94dc4378262fd9b5a0ffa4aad84.mp4) |
| `short` | 1080x1920, vertical | [short-vertical](https://cinematics.playlegatum.com/marketing/short-vertical/37384acdd07432c2d55fc6f57760fd8b0b92781a7c7c9b27b0ffbf5c5d76b48d.mp4) |

### Words

| Text | Where | Check against |
| --- | --- | --- |
| README | `README.md` | the rules reference (`docs/rules/`); `tools/gates/public-claims.py` checks the counts |
| Page title and description | `app/index.html` | the README's opening lines |
| Repository description and topics | GitHub repository settings (`gh repo edit`) | the README's opening lines |

## How to refresh

You need a machine with a graphics chip. A Mac takes about 75 ms to record each 2560x1440 frame. On a shared machine, take its graphics queue first.

1. **Read the tables above** and list what is out of date. After a change to the top bar, that is every clip with panels and every video that has one of them in it.
2. **Record and cut:** `docs/media/src/refresh.sh` does every clip, README loop and video. For a few clips, `MEDIA_ONLY=race,city docs/media/src/refresh.sh`, then `node docs/media/src/video.mjs <name>` for each video that uses them. The top of each script lists its options.
3. **Look at the result, frame by frame.** Check for a stutter, a half-loaded picture, a wrong number, a unit through a wall, and a jump where the loop restarts. `video.mjs <name> --sheet` prints the frames around every cut. Listen to the music joins.
4. **Key art:** only when the look of the game has moved on. Edit the prompt files and the painting, archive the new master, then run `node docs/media/src/banner.mjs all` and cut every video again (`node docs/media/src/video.mjs all`), because each ends on the painting.
5. **Publish the videos.** Take the file's SHA-256 and upload it:
   ```
   npx wrangler r2 object put legatum-cinematics/marketing/<name>/<sha256>.mp4 --remote --file <file> \
     --content-type video/mp4 --cache-control 'public, max-age=31536000, immutable'
   ```
   Download it again from `https://cinematics.playlegatum.com/marketing/<name>/<sha256>.mp4` and compare the SHA-256. Then change the address in this page and, for the trailer, in `README.md` and `app/hosted/_redirects`. For the trailer, also copy `trailer-poster.jpg` from the videos folder to `docs/media/`.
6. **Check the words** in the table above against the game, then run `python3 tools/gates/check.py <branch> --base origin/master`.
7. **Look at the README on GitHub** on the pushed branch, in light and dark mode.
8. **By hand, by the maintainer:** the repository's preview image (GitHub settings), and the Steam, X, YouTube and Discord pages.
9. Add a row to "Last full refresh".

## Where files live

| Kind | Place | Why |
| --- | --- | --- |
| README clips and stills | `docs/media/` in git | GitHub shows them only from the repository or through its image proxy |
| Videos | the public R2 bucket `legatum-cinematics`, under `marketing/<name>/<sha256>.mp4` | too large for git; a new cut gets a new address, so old links keep working |
| Recorded masters, full-size art, store images | outside git | large, and made again from the commands above |

## Choosing a format

- **README clips are animated AVIF.** Tested on GitHub on 2026-12-30: five seconds at 1920x1080 and 60 frames a second is about 3 MB. The same clip as WebP at 1280 wide and 30 frames a second is over 10 MB. GitHub removes `<video>` tags from a README.
- **A sharp still is the fallback** for a browser that cannot play AVIF, inside the same `<picture>`.
- **Never lower the frame rate or width to save space.** The old clips were 720 wide at 6 to 12 frames a second, and the maintainer called them "really choppy and low fidelity" (2026-12-30). Shorten the clip instead.
