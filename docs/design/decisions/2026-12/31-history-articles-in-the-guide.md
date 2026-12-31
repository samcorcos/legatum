# History articles in the Guide

**2026-12-31 · the maintainer asked for it ([#4839](https://github.com/samcorcos/legatum/issues/4839))**

How to Play gets history articles, in the style of Civilization's Civilopedia. The first group is the five strategic resources and four goods. Technologies, buildings, units and peoples may follow, one group at a time.

Choices made while building it (Claude's):

- The articles have their own chapter, History. A link in each resource's top-bar card opens its article.
- An article is data: title, place, period, text and sources. World wonders and resources share one reader (`HistoryArticle`).
- What a resource does in the game is a separate line made from the live rules, so a rules change can't make an article wrong.
- An article has at least two sources, shown to the player. `docs/design/resource-history-sources.md` says which source supports which claim. A claim that can't be confirmed is left out.
- No new rules, narration or paintings.
