# History articles in the Guide

**2026-12-31 · the maintainer asked for it ([#4839](https://github.com/samcorcos/legatum/issues/4839))**

How to Play gets history articles, in the style of Civilization's Civilopedia. The first group is the five strategic resources and four goods. Technologies come next, then buildings, units and peoples, in batches from the earliest eras on.

Choices made while building it (Claude's):

- The articles have their own chapter, History. A link in each resource's top-bar card, in each technology's card in the tree, and in the details of each building's and unit's row in a city, opens its article. A people's article opens from its entry in How to Play.
- An article is data: title, place, period, text and sources. Every group shares one reader (`HistoryArticle`).
- What a thing does in the game is a separate line made from the live rules, so a rules change can't make an article wrong.
- An article has at least two sources, shown to the player. `docs/design/resource-history-sources.md`, `technology-history-sources.md`, `building-history-sources.md`, `unit-history-sources.md` and `people-history-sources.md` say which source supports which claim. A claim that can't be confirmed is left out.
- No new rules, narration or paintings.
