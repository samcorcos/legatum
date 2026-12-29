# Era takeover key art

> **Historical art-drop note (October 2026).** This document recorded the original seven-era takeover art set and the October 2026 takeover copy (when eras listed three era objectives and a crown race). The live game now spans nine eras (adding Machine and Contemporary art in `app/src/assets/eras/`) and scores via mission trees and captured original capitals ([2026-12-28 decision](../decisions/2026-12/28-missions-are-the-standard-game.md)).

Era-generic full-screen paintings for the era takeover. These shared scenes celebrate human progress and are intentionally not faction-specific. They are wired into the era-up takeover (`app/src/celebrate/EraUpTakeover.tsx`, `eraArt.ts`), which loads the two JPEG derivatives below (`<era>-1280.jpg`, `<era>-1920.jpg`, quality 84, about 0.3–1.0 MB) through `srcset`. The original 3.5 MB PNG masters, 720 × 1280 phone crops, and contact sheet (`era-key-art.png`) are no longer kept in the repository.

Each checked-in painting has a 1920 × 1080 JPEG, a 1280 × 720 landscape JPEG, and a neighboring prompt file. The series uses a refined oil-paint technique, visible brushwork, satin glazes, subtle atlas-like shadow hatching, and parchment-compatible pigments.

| Era | 1920 × 1080 JPEG | 1280 × 720 JPEG | Prompt |
|---|---|---|---|
| Ancient | [ancient-1920.jpg](../../../app/src/assets/eras/ancient-1920.jpg) | [ancient-1280.jpg](../../../app/src/assets/eras/ancient-1280.jpg) | [ancient.prompt.txt](../../../app/src/assets/eras/ancient.prompt.txt) |
| Classical | [classical-1920.jpg](../../../app/src/assets/eras/classical-1920.jpg) | [classical-1280.jpg](../../../app/src/assets/eras/classical-1280.jpg) | [classical.prompt.txt](../../../app/src/assets/eras/classical.prompt.txt) |
| Medieval | [medieval-1920.jpg](../../../app/src/assets/eras/medieval-1920.jpg) | [medieval-1280.jpg](../../../app/src/assets/eras/medieval-1280.jpg) | [medieval.prompt.txt](../../../app/src/assets/eras/medieval.prompt.txt) |
| Renaissance | [renaissance-1920.jpg](../../../app/src/assets/eras/renaissance-1920.jpg) | [renaissance-1280.jpg](../../../app/src/assets/eras/renaissance-1280.jpg) | [renaissance.prompt.txt](../../../app/src/assets/eras/renaissance.prompt.txt) |
| Industrial | [industrial-1920.jpg](../../../app/src/assets/eras/industrial-1920.jpg) | [industrial-1280.jpg](../../../app/src/assets/eras/industrial-1280.jpg) | [industrial.prompt.txt](../../../app/src/assets/eras/industrial.prompt.txt) |
| Machine | [machine-1920.jpg](../../../app/src/assets/eras/machine-1920.jpg) | [machine-1280.jpg](../../../app/src/assets/eras/machine-1280.jpg) | [machine.art-pass-2.prompt.txt](../../../app/src/assets/eras/machine.art-pass-2.prompt.txt) |
| Modern | [modern-1920.jpg](../../../app/src/assets/eras/modern-1920.jpg) | [modern-1280.jpg](../../../app/src/assets/eras/modern-1280.jpg) | [modern.prompt.txt](../../../app/src/assets/eras/modern.prompt.txt) |
| Contemporary | [contemporary-1920.jpg](../../../app/src/assets/eras/contemporary-1920.jpg) | [contemporary-1280.jpg](../../../app/src/assets/eras/contemporary-1280.jpg) | [contemporary.art-pass-2.prompt.txt](../../../app/src/assets/eras/contemporary.art-pass-2.prompt.txt) |
| Future | [future-1920.jpg](../../../app/src/assets/eras/future-1920.jpg) | [future-1280.jpg](../../../app/src/assets/eras/future-1280.jpg) | [future.prompt.txt](../../../app/src/assets/eras/future.prompt.txt) |

## Prompts

The complete prompts are saved beside each master. Each scene brief below is the central subject instruction used for that era; follow its link for the full prompt.

### Ancient

a thriving Bronze Age river city at first light, monumental mudbrick terraces and temple precinct beside a broad fertile river, irrigation canals, fields, grain boats, workshops, builders placing a foundation stone. Historically grounded ancient Near Eastern visual language, no anachronisms.

Full prompt: [ancient.prompt.txt](../../../app/src/assets/eras/ancient.prompt.txt).

### Classical

a magnificent Classical-era Mediterranean city at the height of civic life: marble colonnaded civic buildings and temple on a gentle acropolis above a lively harbor, stone roads, workshops, scholars and artisans gathering in a sunlit public square, sailing ships and terraced orchards beyond. Historically grounded Greek and Mediterranean classical visual language, no anachronisms.

Full prompt: [classical.prompt.txt](../../../app/src/assets/eras/classical.prompt.txt).

### Medieval

a thriving 13th-century European cathedral-and-castle town: soaring stone cathedral with flying buttresses and towers, fortified hilltop castle, dense guild streets, timber bridges across a river, market and craft workshops, cultivated fields beyond the walls; a small procession of mounted knights returns peacefully under banners without writing while townspeople celebrate civic life. Historically grounded architecture, clothing, materials and scale; no fantasy.

Full prompt: [medieval.prompt.txt](../../../app/src/assets/eras/medieval.prompt.txt).

### Renaissance

a prosperous 15th-century Italian city at golden morning, elegant domed cathedral and civic palazzi, workshops where artisans and architects study drawings and a carefully built wooden model, a printing press in an open guild courtyard, merchants and citizens crossing a great piazza, distant hills and aqueduct. Respect period architecture, dress and tools; no identifiable famous person.

Full prompt: [renaissance.prompt.txt](../../../app/src/assets/eras/renaissance.prompt.txt).

### Industrial

a late 19th-century industrial panorama: a new railway sweeps across the foreground on an elegant iron viaduct toward a prosperous city of brick factories and tall chimneys releasing light, modest clouds of steam; a monumental iron-and-glass world's fair exhibition hall glows at the center, surrounded by gardens, fountains and visitors. A steam locomotive and ships show engineering, labor and trade; dignified small figures. Historically grounded technology and architecture, no anachronisms.

Full prompt: [industrial.prompt.txt](../../../app/src/assets/eras/industrial.prompt.txt).

### Modern

a flourishing international mid-20th-century city with elegant early modern skyscrapers, broad tree-lined boulevard, harbor and civic park; several silver propeller aircraft cross the open sky above, with one early jet distant. Trams, cars and people animate the streets in a peaceful public celebration. Period-accurate mid-20th-century buildings, aircraft and vehicles, no anachronisms, no flags or readable signage.

Full prompt: [modern.prompt.txt](../../../app/src/assets/eras/modern.prompt.txt).

### Future

a hopeful near-future panorama, plausible within the next generation and firmly human-centered: a beautiful sustainable city at sunrise with elegant contemporary architecture and generous gardens, a monumental fusion energy plant integrated into civic infrastructure, calm and luminous but without an energy beam; small service drones in the sky; a few friendly humanoid robots and people working together in a plaza, families visiting a new public bridge. Humanity has advanced into a peaceful flourishing future; never dystopian, militarized or fantastical.

Full prompt: [future.prompt.txt](../../../app/src/assets/eras/future.prompt.txt).

## Contact sheet

The original stacked phone contact sheet (`era-key-art.png`) is no longer stored in the repository; inspect the live JPEGs in the table above.


## In the game

The takeover at 1000 × 600 and 1440 × 900, and the board repainted by era, are in [`in-game/`](in-game/) (captured by `app/e2e/era-takeover.spec.ts` during the October 2026 art pass). At that time the takeover listed new units and buildings, the era's three objectives, the crown race and how cities now looked; under current rules, eras open new mission pairs rather than three era objectives or a crown race. Return, Esc or Continue closes it at any moment.
