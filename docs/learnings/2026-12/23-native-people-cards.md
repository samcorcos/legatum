# Web words on native screens: one model, written out by a test

2026-12-23, #2713. The peoples' strengths, prices and goals exist only in TypeScript (`factionSheets.ts`, `data.ts`).
The native people card reads them from `app/public/guide/peoples.json`, written from `mobile/pregame/peopleCard.ts`, the
same function the web's roster and card draw from. A change to a sheet fails `peopleCardExport.test.ts` until the file is
refreshed (`PEOPLES_WRITE=1 npx vitest run src/mobile/pregame/peopleCardExport.test.ts`). Amounts go out already split
(number, icon, full words), so Swift has no copy of the splitter and VoiceOver still reads "+1 Gold".

An icon inside SwiftUI text (`Text(Image(uiImage:))`) is drawn at the image's own size: give the `UIImage` the screen's
scale, or a 14 pt icon comes out three times too big.

A page kept under another in a `ZStack` never appears again, so nothing that starts on `onAppear` sees the return to it: a
double tap on Back went back twice. `Under` (`NativePeople.swift`) takes no touches while covered, nor for 0.4 s after.
