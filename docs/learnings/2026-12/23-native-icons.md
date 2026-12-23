# The web's icons on native pages come from the map's rasteriser (2026-12-23)

- iOS 15 can't draw an SVG, so native pages used SF Symbols in place of the web's icons. Converting the set to PDF or
  PNG would ship each icon twice. `legatum_icon` (`crates/native/src/icons.rs`) draws the file the app already carries
  for the map, and `GameIcon(name:size:)` (`NativeIcons.swift`) shows it in the foreground colour, by its web name.
- Every icon in the set is one colour (`currentColor`), so its alpha is the whole picture.
- The reward emblems (`app/src/assets/rewards`) are not in the web's `icons` folder; the apps get them beside the icons
  (`tools/release/app-dist.sh`). A treaty's star, an era's numeral, a resource's medallion and a wonder's painting are
  not icon files at all: `NewsGlyph` draws them.
- Resolve a unit's painting from its kind and its owner's people (`unit_orders::unit_art`), never from the name on the
  page: a level 3 veteran has a name of its own.
- `crates/native/tests/icons.rs` fails when a name written as a literal in Swift has no file. A name put
  together at run time is not checked: a debug build logs one that draws nothing.
