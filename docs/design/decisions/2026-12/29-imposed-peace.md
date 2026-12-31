# Limited wars (Beta): impose Peace on an enemy with no free city

**Changed 31 December 2026:** the War deadline mentioned below is gone ([decision](31-weariness-never-ends-a-war.md)). Imposing Peace is now the only way a war ends without the loser's signature.

User, 29 December 2026: “The end-of-war negotiations are going to be really important, especially thinking about AI behavior and what they will agree to. […] In Europa Universalis, if you basically control all of their cities, you can impose whatever terms you want, and the cost of those terms is really just the probability of everyone else immediately declaring war on you.” (issue 4124; extends [limited wars](29-limited-wars.md).)

**Decided.** When armies hold every city an enemy team owns, one of them yours, and your team still has a free city, you can impose Peace on it. It can’t refuse.

- **You choose from what you hold.** Each city you occupy is yours to keep or give back. The other cities occupied by either side in this War go home. A city a third army holds stays occupied. You can't demand a city nobody took.
- **It can be stopped.** The terms are checked again after that turn's battles. If the enemy wins back one city, from any army, by storming it or by killing a garrison nobody replaces, or founds one, the imposed terms lapse. Normal offers and the War deadline still apply. Both sides are told: the winner that it may impose, the loser that retaking one city stops it, with the garrisons it can see.
- **The price is the neighbours, not a score.** What stops a winner from keeping everything is the coalition it would unite. The table names the neighbours in reach, and says who is already at War, who is held by a truce and whether they would turn on an empire near victory first.
- **It is always an explicit order.** An ordinary offer never becomes an ultimatum. Neither side may be holding its victory target.

**How the AI judges it.** From the third conquest on, each point costs it the strength of the neighbours who could join, as a share of its own army. Beside weak neighbours it keeps more, beside strong ones it stops short. A loser still strong enough to win a city back won't sign it away early.

**Why not only wait for the deadline.** Letting the winner give cities back when the War runs out, two turns later, was played on the same 48 maps. It did about as well: neither choice clearly changed how many losers lived or how often a second front opened. Imposing was kept because it is what he asked for, and the winner acts on the turn it wins. If the rule ever has to shrink, that is the simpler version.

**Each kind of terms has its own name.** User, 29 December 2026, after taking Germany's only city on the live beta: “offer peace sounds like a weird way to put it... maybe language?” He approved these button names the same day, and the same words for offers coming in:

| What the terms do | Button | When it comes in |
| --- | --- | --- |
| Take the enemy team's last city, and it can't refuse | Annex Germany | Germany annexed you |
| Take its last city, and it can refuse | Demand Germany's surrender | Germany demands your surrender |
| Can't be refused, and leave it a city | Impose Peace | Germany imposed Peace on you |
| Ask for any of its cities | Send demands | Germany demands cities |
| Anything else | Offer Peace | Germany offers Peace |

The first two also say “Germany loses its last city and is out of the game.” That is what the engine does: an empire that owns no city is eliminated at the end of that turn, and its army turns rebel. A team of two is annexed only when both empires lose their last city; if one does, the line names that one. If a third army holds one of its cities, the terms don't end it and the table doesn't say so. One helper, `peaceAct` in `app/src/limitedWars.ts`, names them on every screen.

**The occupied-city look is approved.** User, 29 December 2026, after seeing the Limited wars map in 2D and 3D: “yes, the stripes look good to me for occupied cities”. That is stripes and a dashed outline in the legal owner's colour, over the holder's tint and border. Don't restyle it. (Corrected 2026-12-31: this first said the dashed outline was in the holder's colour.)

**The desktop peace table is temporary.** The same day he rejected its look (“this view feels more like a prototype than a final product”). A redesign of every desktop negotiation screen is separate work, so this change adds only what the new rules need there. The rules and wording live in `app/src/settlementDraft.ts` and `app/src/limitedWars.ts` for the redesign to reuse.

**What would change it:** beaten empires with several cities are usually wiped out by these terms, or most winners stop at exactly two conquests whatever their neighbours' strength.
