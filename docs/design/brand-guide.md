# Brand guide

How Legatum looks wherever someone meets it before playing: the README, link previews, store pages, social pages, trailers, announcements. Read it before making any of these, and judge them against it in review. How the game itself looks is in the [Principles of Design](principles-of-design.md) and the [art skill](../../.claude/skills/legatum-art/SKILL.md). The list of pieces and how to make each one is in the [media ledger](../media/README.md).

**The test:** put the piece beside the game's title screen, and beside the piece it replaces. It should look like it came from the same game, and it should be better than what it replaces. If either answer is no, don't ship it.

## The look

Calm, serious and historical, like a printed atlas. The game's own art, plenty of empty space, few words. When unsure, take something out.

## Name

- Use the wordmark file, `app/src/assets/icons/logo-legatum.svg`. Never type the name in a font or let an image model draw it. In running text, write "Legatum".
- Dark ink on a light picture, cream on a dark one. One colour, with no outline, glow, gradient or drop shadow.
- Put it where the picture is already plain. If it can't be read there, change the crop or the picture. Don't darken or blur part of the picture to make room.
- Leave clear space on every side of at least half the height of its letters, and more where there is room. Only the tagline may sit closer.
- For a square profile picture, use the A with its star in cream on dark umber (`--mt-ground`), made by `banner.mjs avatar`. The app icon is the Atlas Seal ([directions](../../tools/design/directions.md)).

## Type

| Use | Face |
| --- | --- |
| Tagline | Cormorant 600 italic, sentence case |
| Headings and video captions | Cormorant 600, sentence case |
| Small text, web address, numbers | Libre Franklin 600 |

No other faces, and at most two on one image. Only the web address may be in spaced capitals. A still image carries the wordmark and the tagline at most: "Empires rise and fall. Some are remembered." A video end card adds the web address.

## Colour

The values are in [tokens.css](../../app/src/brand/tokens.css); don't add new ones.

| Role | Token | Value |
| --- | --- | --- |
| Words and wordmark | `--ink` | `#2b2419` |
| Paper, and words on dark | `--panel` | `#f2ead8` |
| The one accent, used rarely | `--accent` | `#9a3322` |

Pictures keep the range of the title painting: pale honey and rose light, sage, ochre, umber, blue-grey. Reject orange-and-black sunsets, glowing edges around figures, heavy contrast and strong saturation. They catch the eye and look cheap.

## Pictures

Use the first of these that fits:

1. **The running game.** Real clips and screenshots from real games. This is what people should see most.
2. **The title painting**, `title-keyart-c-road-at-dawn-1600.jpg`. It is the background for the wordmark everywhere: README header, link card, stores, video end cards.
3. **Another painting the game already shows**, such as an era or a wonder, when the piece is about that thing.

A new painting made only for marketing is a last resort. It has to beat the title painting side by side, and the maintainer sees that comparison before it ships.

No decorative borders, badges, feature strips, diagrams or cards.

## People

- **No painted soldiers, commanders or crowds in headers, link cards, store images or end cards.** Large generated figures are where a picture most clearly looks AI-made, even when the hands and armour are correct.
- To show units, film them in the game.
- To show a people, use its portrait from the game, whole, as part of something about that people.

## Examples

| | Piece | Why |
| --- | --- | --- |
| Good | The title painting with the wordmark in ink in its sky ([banner](../media/banner.jpg)) | The game's own art, room for the name, nothing added |
| Rejected 2026-12-31 | A commander on horseback and two guards at an orange sunset, with a gilt frame | "higher color saturation"; "it also looks cheaper, mostly because [...] the military units that are on the right look like AI slop" |
| Rejected 2026-11-22 | README diagrams, small headings in spaced capitals, feature strips | "claude slop" |

When the maintainer rejects or praises a piece, add a row here.
