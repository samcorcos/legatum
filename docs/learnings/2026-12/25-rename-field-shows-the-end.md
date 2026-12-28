# A rename field that selects its text shows the end of a long name

2026-12-25, #2428. `input.select()` scrolls a field to the end of its text, so on a 320 px phone a long unit name opened showing only its last letters. `openNameField` (`app/src/mobile/shared.ts`) selects backwards and scrolls to the start; the pages also hide the unit's picture while you type.

Also: a goal's status line says "Not built", not "Not built yet". The Walls of Constantinople and the Imperial Diwan can be built and then lost.
