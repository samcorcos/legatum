# Reference and search in How to Play

**2027-01-02 · the maintainer asked for it ([#5324](https://github.com/samcorcos/legatum/issues/5324))**

Sam tried to look up Combat Drones on https://playlegatum.com/ through How to Play and found no search, no command-bar shortcut outside a game, a flat layout, and articles that did not link to each other.

Design decisions (Mode C review on #5324):

- **Replace the `History` row with `Reference`:** How to Play keeps nine sidebar rows (all visible at 1000×600). `Reference` replaces the long scrolling History chapter with categorized browse grids (Units, Technologies, Buildings, Wonders, Resources) and focused entry pages that combine live stats, cross-links and historical articles. Existing `show('history', 'History of …')` links from in-game cards, cities and wonder reveals open the entry page directly. Peoples keep `The peoples` chapter; historical cities open from people entries and search.
- **One search engine, in and out of a game:** How to Play has a search box in its header, powered by the shared rules catalog (`ruleTopics`), `guideTopics` and `searchDestinations`, showing one result per named thing. Outside an active game (`screen !== 'game'`), `⌘K` / `Ctrl+K` opens How to Play with search focused. Inside a game, `⌘K` / `Ctrl+K` still opens the in-game Command Bar even when Guide search has focus. Pressing `Escape` clears a non-empty search query first; a second `Escape` closes the Guide. Opening with `?` or the button keeps focus on Close.
- **One rule for which game's rules apply:** `guideContext()` reads `views` only when `screen === 'game'`, so leaving a game never leaks the old game's people or rule switches onto the title screen. Outside a game, Reference and search show the default Industry rules with neutral standard names.
- **Multi-step Back stack:** Clicking cross-links or search results pushes the current location (section, entry, category, filter and scroll position) onto the Back stack. Clicking a sidebar chapter or closing the Guide clears the stack.
- **Ask Claude prompt preserved:** Structured stat blocks, category grids and link chips stay out of `app/public/guide/phone.json` so the live Ask Claude system prompt stays under its 200,000-character limit.
