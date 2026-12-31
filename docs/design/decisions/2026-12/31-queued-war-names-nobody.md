## 2026-12-31: a War you have only queued does not reveal the empire (#4553)

- **Decision (design review of #4553, points 1 to 4):**
  1. The War plate gives no army points for an empire you have not met: "You haven't met this empire. Its army strength is
     unknown." The same goes for every other unmet empire the War would bring in. There is no zero, estimate or strength
     badge. Your own army, the armies of empires you know, who would join and the forecast of the attack stay.
  2. A War declaration that is only queued is not contact. The map, the cards, Rivals, the leader ribbon, the Diplomacy
     panel, the notice and the battle forecast keep the empire unknown and mark the order "War queued".
  3. An Athenian city says "+1 free technology" only once you have met Athens. The reward itself is unchanged.
     The attack forecast likewise says nothing of the fall of Constantinople before you have met Byzantium, since no other
     empire falls that way (the text #4129 added). Any unmet empire's original capital reads "+1 VP once it is yours":
     Byzantium's is yours when it falls, the others at Peace, and the line must not tell them apart.
  4. " · AI 2" tells two empires of one people apart only when you know both. The rules engine's own texts (treaty
     upkeep, why an order can't be given, who closed the borders) do the same, and a line that two teams read waits until
     both know both. Empire colours are unchanged.
- **Why:** a queued declaration can be cancelled for free, so declaring and cancelling named any empire and showed its Gold,
  army and cities. The other three gave the same facts away without a declaration.
- **Replaces:** the #2805 rule that every screen names an empire once you queue War on it.
- **What stays:** queueing War still shows the empire's own landmarks, such as the Walls of Constantinople
  ([28-landmarks-of-unmet-empires-stay-hidden.md](28-landmarks-of-unmet-empires-stay-hidden.md), the user, 2026-12-27).
  That still hints at who the empire is, and only the user can change it.
- **Not covered:** what an online host sends to guests (#4185).
