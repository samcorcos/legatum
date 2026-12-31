# History articles in the Guide

**2026-12-31 · the maintainer asked for it ([#4839](https://github.com/samcorcos/legatum/issues/4839))**

How to Play gets history articles, in the style of Civilization's Civilopedia. The first group is the five strategic resources and four goods. Technologies come next, in batches from the earliest eras on. Buildings, units and peoples may follow.

Choices made while building it (Claude's):

- The articles have their own chapter, History. A link in each resource's top-bar card, and in each technology's card in the tree, opens its article.
- An article is data: title, place, period, text and sources. World wonders and resources share one reader (`HistoryArticle`).
- What a resource does in the game is a separate line made from the live rules, so a rules change can't make an article wrong.
- An article has at least two sources, shown to the player. `docs/design/resource-history-sources.md` and `docs/design/technology-history-sources.md` say which source supports which claim. A claim that can't be confirmed is left out.
- No new rules, narration or paintings.
