## 2026-12-31: the coalition shows only the armies you know (#4644)

- **Decision:** the coalition's line and tooltip follow the War plate's rule for an empire you have not met
  ([31-queued-war-names-nobody.md](31-queued-war-names-nobody.md)): its army strength is unknown.
  - **A member you haven't met:** the figure adds up only the members you know and says so: "Pledged army points near them: at
    least 820 of 1,160. You haven't met every member." The tooltip has a row for each member you know, one row for the
    others ("army strength unknown") and no total.
  - **A leader you haven't met:** no figure at all: "You haven't met the leader. Its army strength is unknown." The tooltip
    gives each known member's whole army, without the distance to the leader, since that would tell where the leader is.
  - In both cases the tooltip says what is missing. It makes no claim about how close War is, since the leader starting to
    hold its victory target also starts it, whatever the armies.
- **Why:** the total included hidden armies, so subtracting the members you know gave the rest away.
- **What stays:** who the coalition is against, when it declares War and how AI empires decide. The figures are the same as
  before when you have met everyone in it. Someone watching an AI game still knows every empire.
- **Elsewhere:** the AI's own estimate changed separately (#4651). What an online host sends to guests still includes these
  armies (#4682).
