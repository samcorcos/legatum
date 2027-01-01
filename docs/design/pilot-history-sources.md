# Sources for the first longer Guide articles

Checked 2027-01-01 for [#4945](https://github.com/samcorcos/legatum/issues/4945). The articles in `app/src/pilotHistory.ts` and `app/src/wonderHistory.ts` link to these sources. The game supplies its own rule lines.

## Keshig

- [The account of Genghis Khan in the University of Arkansas Grantham course reader](https://content.uagrantham.edu/academics/GU_HS315/Great_Commanders_Textbook.pdf#page=56) calls the guard the *keshik*. It distinguishes the day guard, night guard and battle escort, describes their horses, and explains how service taught young men to move and supply armies and prepared them for command.
- [Thomas T. Allsen, *Culture and Conquest in Mongol Eurasia*, chapter 15](https://www.cambridge.org/core/books/abs/culture-and-conquest-in-mongol-eurasia/cuisine/7A752DE65DD3125D63B8D8BEFCEA0CD2) describes the night guard’s duties under Genghis Khan and Ögödei, the title *ba’urchi*, authority within the household, Ked Buqa’s command in the 1250s (the sole source here for the decade) and two generations of Bolad’s family.
- [Encyclopaedia Iranica, “Sayyed Ajall”](https://www.iranicaonline.org/articles/sayyed-ajall/) explains forced displacement and loyalty to the khan among guards. The article questions which generation of this family entered the guard first, so the Guide makes no claim about that.
- [The archaeological study of Karakorum](https://www.cambridge.org/core/journals/antiquity/article/mapping-karakorum-the-capital-of-the-mongol-empire/6E86EC9807E3354074D101D1AA15056F) dates the reigns of Genghis Khan and Ögödei to the 1200s. The game places the Keshig in the Medieval era at Chivalry. See `KESHIG_KIND` and `unit_stats_for` in `crates/core/src/data.rs`.

## Karakorum

- [UNESCO, Orkhon Valley Cultural Landscape](https://whc.unesco.org/en/list/1081) locates the imperial capital in the Orkhon Valley in Mongolia and describes the pastures along the river.
- [“Mapping Karakorum, the capital of the Mongol Empire”, *Antiquity*](https://www.cambridge.org/core/journals/antiquity/article/mapping-karakorum-the-capital-of-the-mongol-empire/6E86EC9807E3354074D101D1AA15056F) is the source for the details. Its introduction and historical account cover the valley opening out, the camp in 1220, the palace in 1235, the court’s visits, trade, embassies, forced labour, Rubruck’s account of the inhabitants, Dadu and regional government. The authors describe the city’s decline in the early 1400s as probable. Their survey traces the buildings along the road beyond the east gate. The precise dates and distance here come from this paper alone.

## Bletchley Park

- [Bletchley Park, “The women of Bletchley Park”](https://artsandculture.google.com/story/the-women-of-bletchley-park-bletchley-park/qgVxQIAxvdB-JA?hl=en) gives the staff breakdown and duties. Rachel Hockenhull describes her work on Colossus from September 1944. Her experience is her own.
- [Bletchley Park’s D-Day account, page 1](https://bletchleypark.org.uk/wp-content/uploads/2024/10/FINAL-Bletchley-Parks-once-secret-D-Day-role-to-be-highlighted-on-D-Day-80.pdf) dates the Western Front Committee to October 1942 and reports its effect on planning. It gives the interval of under three hours from interception to dispatch on D-Day. This is the sole source here for those details. It does not say that Colossus produced those reports.
- [The National Museum of Computing, “Colossus”](https://www.tnmoc.org/colossus) describes the electronic machine and dates its operation at Bletchley Park to early February 1944. The [Electronics source notes](technology-history-sources.md) cover the related technology. The game links Electronics and the wonder in `crates/core/src/data.rs`.

## Crossbowman hover text

[Second Lateran Council, canon 29, 1139](https://documentacatholicaomnia.eu/03d/1139-1139%2C_Concilium_Lateranum_II%2C_Documenta_Omnia%2C_EN.pdf#page=4) names both crossbowmen and archers and specifies whom they were forbidden to attack. The short line in `app/src/ui/unlockLore.ts` no longer implies a universal weapon ban or assigns a motive.
