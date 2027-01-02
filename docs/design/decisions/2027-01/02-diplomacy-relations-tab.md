# Diplomacy shows Relations as a top tab and third-party ties inline

2027-01-02, [#5367](https://github.com/samcorcos/legatum/issues/5367). Supersedes placing the relations table in a collapsed footer disclosure at the foot of Diplomacy ([01-empire-view-trade-and-diplomacy.md](01-empire-view-trade-and-diplomacy.md) and [01-empire-sections-beside-the-map.md](01-empire-sections-beside-the-map.md)).

Playtesting after the old Diplomacy window was removed (#5311) showed that hiding the relations table in a collapsed footer with empire names stripped out made third-party Wars and Alliances effectively invisible — especially when choosing a target for a subsidy mission (giving Gold to an empire at War with another empire).

- **Two sub-tabs at the top of Diplomacy:** `Empires` and `Relations` (`app/src/map/EmpireDiplomacy.tsx`). Choosing **Wars and Alliances** (`Relations`) in the command bar opens the `Relations` tab directly.
- **Plain-text pair lists above the matrix:** The `Relations` tab leads with **Active Wars** and **Alliances** between met empires (`since turn N`), with clickable links to each empire's page, followed by the full relations matrix.
- **Wide-panel toggle for full names:** When the window has room, **Show names** / **Hide names** widens the panel using the same `wide` mode as Cities and Army (`app/src/map/EmpireView.tsx`), showing full empire names in the matrix rows.
- **Third-party ties on every empire row and page:** Each met empire row shows its known Wars and Alliances with other met empires inline, and each empire's own page includes an **Other Wars and Alliances** section with clickable empire links (`app/src/map/empireDeals.ts::knownTiesOf`). Unmet empires stay hidden for both players and single-empire observers.
