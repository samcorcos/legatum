# Era takeover key art

> **Historical art-drop note (October 2026).** This document recorded the original seven-era takeover art set and the October 2026 takeover copy (when eras listed three era objectives and a crown race). The live game now spans nine eras (adding Machine and Contemporary art in `app/src/assets/eras/`) and scores via mission trees and captured original capitals ([2026-12-28 decision](../decisions/2026-12/28-missions-are-the-standard-game.md)).

Era-generic full-screen paintings for the era takeover. These shared scenes celebrate human progress and are intentionally not faction-specific. They are wired into the era-up takeover (`app/src/celebrate/EraUpTakeover.tsx`, `eraArt.ts`), which loads the two JPEG derivatives below (`<era>-1280.jpg`, `<era>-1920.jpg`, quality 84, about 0.2–0.6 MB) through `srcset`. Every painting was replaced on 2027-01-01 (#5284). The original PNG masters, 720 × 1280 phone crops, and contact sheet (`era-key-art.png`) are no longer kept in the repository.

Each checked-in painting has a 1920 × 1080 JPEG, a 1280 × 720 landscape JPEG, and a neighboring prompt file. The series uses a refined oil-paint technique, visible brushwork, satin glazes, subtle atlas-like shadow hatching, and parchment-compatible pigments. The set shows one city growing up, seen from the same high terrace beside the same water ([decision](../decisions/2027-01/01-one-city-across-the-eras.md)).

| Era | 1920 × 1080 JPEG | 1280 × 720 JPEG | Prompt |
|---|---|---|---|
| Ancient | [ancient-1920.jpg](../../../app/src/assets/eras/ancient-1920.jpg) | [ancient-1280.jpg](../../../app/src/assets/eras/ancient-1280.jpg) | [ancient.prompt.txt](../../../app/src/assets/eras/ancient.prompt.txt) |
| Classical | [classical-1920.jpg](../../../app/src/assets/eras/classical-1920.jpg) | [classical-1280.jpg](../../../app/src/assets/eras/classical-1280.jpg) | [classical.prompt.txt](../../../app/src/assets/eras/classical.prompt.txt) |
| Medieval | [medieval-1920.jpg](../../../app/src/assets/eras/medieval-1920.jpg) | [medieval-1280.jpg](../../../app/src/assets/eras/medieval-1280.jpg) | [medieval.prompt.txt](../../../app/src/assets/eras/medieval.prompt.txt) |
| Renaissance | [renaissance-1920.jpg](../../../app/src/assets/eras/renaissance-1920.jpg) | [renaissance-1280.jpg](../../../app/src/assets/eras/renaissance-1280.jpg) | [renaissance.prompt.txt](../../../app/src/assets/eras/renaissance.prompt.txt) |
| Industrial | [industrial-1920.jpg](../../../app/src/assets/eras/industrial-1920.jpg) | [industrial-1280.jpg](../../../app/src/assets/eras/industrial-1280.jpg) | [industrial.prompt.txt](../../../app/src/assets/eras/industrial.prompt.txt) |
| Machine Age | [machine-1920.jpg](../../../app/src/assets/eras/machine-1920.jpg) | [machine-1280.jpg](../../../app/src/assets/eras/machine-1280.jpg) | [machine.prompt.txt](../../../app/src/assets/eras/machine.prompt.txt) |
| Electronic Age (`modern`) | [modern-1920.jpg](../../../app/src/assets/eras/modern-1920.jpg) | [modern-1280.jpg](../../../app/src/assets/eras/modern-1280.jpg) | [modern.prompt.txt](../../../app/src/assets/eras/modern.prompt.txt) |
| Modern (`contemporary`) | [contemporary-1920.jpg](../../../app/src/assets/eras/contemporary-1920.jpg) | [contemporary-1280.jpg](../../../app/src/assets/eras/contemporary-1280.jpg) | [contemporary.prompt.txt](../../../app/src/assets/eras/contemporary.prompt.txt) |
| Future | [future-1920.jpg](../../../app/src/assets/eras/future-1920.jpg) | [future-1280.jpg](../../../app/src/assets/eras/future-1280.jpg) | [future.prompt.txt](../../../app/src/assets/eras/future.prompt.txt) |

## The set

A high terrace at the lower left, an old tree in the upper left corner, the city and its hill left of the centre, one road, the bay on the right and a rocky mountain behind it. These stay in place. The full prompts are beside the JPEGs.

| Era | Light | What the city is |
|---|---|---|
| Ancient | Dawn mist | A thatched village with a palisade and a hall on the hill, fields, goats, log boats and a plank bridge |
| Classical | Bright midday | A marble temple on the hill, red tiled roofs, a theatre, galleys and a stone bridge |
| Medieval | After rain | A castle and cathedral on the hill, town walls, timber-framed houses, a watermill and a procession |
| Renaissance | Late afternoon | A red-ribbed dome and bell tower, arcades, sailing ships, and an architect at work on the terrace |
| Industrial | Smoky sunset | An iron-and-glass hall, a steam train on a viaduct, chimneys, paddle steamers and horse-drawn cabs |
| Machine Age | Warm afternoon | Steel-framed towers under cranes, a car factory, Model Ts, trams and a biplane |
| Electronic Age (`modern`) | Blue afternoon | Stone skyscrapers, a radio mast, an ocean liner, propeller airliners and 1940s cars |
| Modern (`contemporary`) | Crisp day | Glass towers, a waterfront park, a cable-stayed bridge and container cranes |
| Future | Clear and bright | White towers with planted terraces, roof gardens, a tram on grass and a train over the bay |

The [earlier Machine Age prompt](../../../app/src/assets/eras/machine.art-pass-2.prompt.txt) stays as the reference for the Machine Age film.

## Contact sheet

The original stacked phone contact sheet (`era-key-art.png`) is no longer stored in the repository; inspect the live JPEGs in the table above.


## In the game

The takeover at 1000 × 600 and 1440 × 900, and the board repainted by era, are in [`in-game/`](in-game/) (captured by `app/e2e/era-takeover.spec.ts` during the October 2026 art pass). At that time the takeover listed new units and buildings, the era's three objectives, the crown race and how cities now looked; under current rules, eras open new mission pairs rather than three era objectives or a crown race. Return, Esc or Continue closes it at any moment.
