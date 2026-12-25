# Only lines about an empire at Peace can name one you haven't met (2026-12-24, #2805)

- **Where to look:** `unmetTeam` counts an empire at War with you as met, so a line that needs a War can't give one away. A line about a rival at Peace can, because an ally's sight shows units and cities you have no contact with.
- **What it found:** the air target list and its "within reach, but at Peace" lines named such an empire, on the web and the iPhone, and called its Walls "Alpine Redoubt" or "Castrum" on the turn War is declared.
- **What it cleared:** `payDanger.ts` uses `ownerName` too, but its enemy units come from `isThreat`, which needs a War. It needed no change.
