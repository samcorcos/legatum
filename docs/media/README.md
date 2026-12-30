# Marketing material: what exists and how it is made

Start here when you refresh the README, a video, the banner or any store or social image. This page lists every piece, where it is used, how it is made and what makes it out of date. Change the row in the same pull request as the piece.

The look and the rules (what to show, tagline, music, what the maintainer has rejected) are in the `legatum-art` skill: "Front-door media looks like the game" in [SKILL.md](../../.claude/skills/legatum-art/SKILL.md) and [marketing-and-animation.md](../../.claude/skills/legatum-art/references/marketing-and-animation.md). They are not repeated here.

## Last full refresh

| Date | Game commit | Issue | Notes |
| --- | --- | --- | --- |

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
| `endcard-bg` | last card of every video | 2560x1440 | store folder |

The store folder is `$LEGATUM_STORE_DIR`, or `~/LegatumData/media-masters/store` by default.

### README clips

CLIPS_TABLE

### Videos

VIDEOS_TABLE

### Words

| Text | Where | Check against |
| --- | --- | --- |
| README | `README.md` | the rules reference (`docs/rules/`); `tools/gates/public-claims.py` checks the counts |
| Page title and description | `app/index.html` | the README's opening lines |
| Repository description and topics | GitHub repository settings (`gh repo edit`) | the README's opening lines |

## How to refresh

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
