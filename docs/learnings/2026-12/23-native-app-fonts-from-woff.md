# The iPhone app sets its text in the map's `.woff` files (2026-12-23)

Issue #2711. The native screens used Apple's fonts although the app already carried Cormorant and Libre Franklin.

- **No second copy as `.ttf`.** Apple does not document `.woff` support for registering a font, so `legatum_font_unpack`
  (`crates/native/src/fonts.rs`) unpacks the file with the reader the map already letters with, and
  `NativeFonts.swift` registers the result. Two weights the map did not need were added to `app/public/terrain/fonts`
  (Cormorant 600, Libre Franklin 500); `nativeFonts.test.ts` checks them against the web's package.
- **`Font.custom(_:size:)` grows with Dynamic Type; `.system(size:)` does not.** The screens are laid out at fixed
  sizes, so the faces are made as a `CTFont`, which stays fixed. Bold Text is honoured by hand, one weight heavier
  (the italic quote face has no heavier file).
- **Cormorant is small and its digits hang.** Its lower case is 0.39 of the point size (Libre Franklin's 0.53), so a
  13 pt heading in it is unreadable: `Atlas.title` gives Libre Franklin below 19 pt. Lining digits need the `lnum`
  feature switched on.
- **The Latin subset of Libre Franklin has no fixed-width digits** (no `tnum`), so `.monospacedDigit()` does nothing on
  it. The web's `tabular-nums` has no effect on that face either.
- **Each weight is a family of its own in these files** ("Libre Franklin Medium"), so `.bold()` and
  `.weight(.semibold)` cannot find the bold one. Ask for `Atlas.strong`; a test in `crates/native/src/fonts.rs` fails on
  the others.
- **A font that fails to load is silent**, because Apple's stands in. Debug builds log it, and the simulator screenshot
  tour fails (`GameFonts.missing`).
- **The apps carried each web face twice**, as `.woff2` and as the `.woff` fallback no app engine reads.
  `app-dist.sh` now takes the fallback out of the built styles.
