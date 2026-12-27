# A mission that never finishes usually has a need the AI can't see

2026-12-27, #3520. With two missions an Age, Hard kept both hands full in about 80% of turns, yet games ran past turn 300 and few empires got beyond chapter 5. Choosing better was not the cure. A trace of what each old mission was still waiting for showed the same few deeds at zero for 100 to 200 turns, each for a reason the AI never looked at:

- **Roads.** Roadworks join cities within 8 tiles (12 with Railways), and a road over a rival's closed land doesn't count. The AI put `Road` and `Link` missions in cities no Roadworks could join, or built one and waited. It now works out which cities must build one (`road_hubs`), and turns the city down when none will do.
- **City size.** University and Bank need 5 citizens, Factory 6. The city's list leaves the building out, so the AI took it for "wait". It now grows the city first, and prices that.
- **Spent Gold.** `Treasury` counts from the Gold held when the mission began. Begun with 1,200 and spent, a mission for 900 asks for 2,100. The view now gives the true saving (`DeedProgress::saved`), and a hopeless one is begun again.
- **Forecasts that never aged.** A mission 100 turns old still said "16 turns left", so nothing could beat it. One that runs late now costs more each turn.

On the same 12 seeds the median end turn went from 303 to 284. That is a small sample, taken before the trees were final.

- Before changing how an AI chooses work, list its oldest unfinished jobs and what each waits for.
- An item missing from a city's list is not "wait": look for the rule that hides it (`building_min_population`, a technology, a missing step).
