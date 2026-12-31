## 2026-12-30: On the 3D map, words and numbers leave the fight in sight (Refs #3745)

**Problem.** "Destroyed" and the health numbers were placed for the end of the turn. In some directions they lay over the attacker as he struck, or
over a tank's muzzle.

**Decision.** 3D map only.

- **A label keeps its usual place unless that hides the fight:** a tenth or more of the space of the attacker where he strikes, of his weapon or
  muzzle, or of the body as it falls, or a twentieth of a flag. Then it takes the nearest place that shows them. If none does, it takes the one
  that hides the least.
- **The older rules come first.** It covers no banner and stays nearer to its own unit than to another. If no other place keeps to that, it stays where it was.
- **It does not move during the fight.** The place is chosen from the whole fight, including where the winner ends up.
- **A rival that goes out of sight after its fight counts too** (#4461). Labels keep off it while it fights, and its own number stays by the
  place where it was struck after the rival has faded.
- **A label still keeps off a city's sign that clears for the fight** (#4463). The sign does not move, and it is back 0.7 s after the blow. The
  label shows for at least 0.9 s, so it would end up over the city's name.
- Size, words, colours, the time "Destroyed" stays and the length of the playback do not change.

**Why.** The blow and the fall are what the player should see first. Most labels hid nothing, so most stay where they were.
