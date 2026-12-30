# Marketing material: what exists and how it is made

Start here when you refresh the README, a video, the banner or any store or social image. This page lists every piece, where it is used, how it is made and what makes it out of date. Change the row in the same pull request as the piece.

The look and the rules (what to show, tagline, music, what the maintainer has rejected) are in the `legatum-art` skill: "Front-door media looks like the game" in [SKILL.md](../../.claude/skills/legatum-art/SKILL.md) and [marketing-and-animation.md](../../.claude/skills/legatum-art/references/marketing-and-animation.md). They are not repeated here.

## Last full refresh

| Date | Game commit | Issue | Notes |
| --- | --- | --- | --- |

## The pieces

### README and link previews

| Piece | Used in | Size and format | Made by | Out of date when |
| --- | --- | --- | --- | --- |

### Videos

### Store and social images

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
