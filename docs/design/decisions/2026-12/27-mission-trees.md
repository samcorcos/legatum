# Mission trees replace Age cards and faction goals, as an opt-in beta

Sam, 2026-12-27 · [Issue #3430](https://github.com/samcorcos/legatum/issues/3430) · why victory needed changing: `27-investment-and-victory.md` (pull request #3436)

Replaced in part by [`27-two-missions-each-age.md`](27-two-missions-each-age.md): the tree's shape, how many missions there are and what each is worth.

**Decided by Sam.** Faction-specific mission trees become the way to earn VP in Standard games that switch the beta on. Age cards and the standalone faction goals stop scoring there. World wonders and captured capitals still score ("let's keep wonders and captured capitals worth VP for now"). He asked for flavourful trees for all 13 peoples, real historical research, paintings and their own screen, with EU4's mission trees as the model, "which are almost always at least somewhat inconvenient". On strategically inconvenient ambitions: "that's what we should do."

This reverses the earlier advice against faction mission trees. The objections were that a fixed list plays itself and that players repeat one best route. The design answers them this way.

**Design (agents' calls, open to change after playtests):**

- Three branches of four missions for each people, worth 1, 1, 2 and 3 VP. That is 21 VP against a target of 10, so a player chooses a route and leaves the rest.
- A chapter opens for everyone with its World Age, so the race keeps its pace and stays readable.
- You begin a mission in a city you choose, and every mission needs something that can only happen after that. An empire can't finish one by accident with what it already has. A building or road already there counts as done: the first design refused such a city, and in the first simulated game that closed a whole Swiss branch because every mountain town already had a Market.
- The place is the inconvenience: a small town, a distant one, a frontier under threat. No mission destroys what the player built. Russia's Scorched Earth and the Aztecs' New Fire are therefore not in any tree; the other peoples' goals live on as one mission each.
- The last two chapters score only while you hold the city, so rivals have somewhere to march.
- Waiting is limited in every tree (projects, garrisons, turns of Peace), and a test checks the limits.
- Every history card cites its sources in `docs/design/missions/<people>.md`, and says so when historians disagree.

**What would change our mind.** Compare games where the AI pursues missions with games where it ignores them. If the missions get done at about the same rate either way, they reward routine play, as the old Age cards did, and need harder choices. Also: one branch chosen nearly always, a people whose tree adds or removes more than its share of wins, or games ending far from turn 250.
