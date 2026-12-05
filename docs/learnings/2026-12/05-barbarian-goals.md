# Barbarians with goals barely move early survival; the Celts gain most

Rules 99 gave raiders a purpose: pillage for camp plunder, attack cities whose Walls can't fire, burn a non-capital they break into or loot a capital, keep out of firing Walls, fall back to the camp to heal, and spend plunder on more raiders (army cap 6).

- **No early wipeout.** Paired 8-empire Hard census, 320 games, seeds 9100001+, master `a0bdfc2` vs the branch: cities per empire at T25 1.633 vs 1.632, T50 2.730 vs 2.715, T100 3.812 vs 3.728; empires with no city at T50 unchanged (0.825 vs 0.828 a game). Barbarians burned 1.49 cities a game, 0.14 before T50, and looted 0.28 capitals. They eliminated 6 empires in 320 games, all from T98 on, each one already down to non-capital cities.
- **They live longer and hurt more.** Barbarian units killed 100 -> 88 a game, empire units they killed 13.1 -> 16.9, Settlers captured 0.73 -> 1.23, cities brought to 0 HP 0 -> 4.7. Pillage is rare (2 a game): most raided cities have no Walls, so raiders attack instead of bleeding the land.
- **Early rush unchanged.** `rush_ladder --mode rush`, seeds 7001-7300, the same Hard AI under both rule sets: capital lost 87.0% vs 86.0%, cities lost 1.91 vs 2.02, win 2.7% vs 3.7%.
- **Faction spread.** Best/worst win share 7.2x -> 4.5x on this sample, but the Celts (whom barbarians never attack) move to the top (19.1% -> 21.9%). Watch the Celts in the next census before reading anything into the ratio.

Raw reports and the comparison script are kept outside the repo (`barb_compare.py` reads two `legatum-sim` report JSONs).

Follow-ups for the next census: (1) count burns and loots against the VP leader vs laggards, so raids read as pressure rather than a pile-on on the weak; (2) the Celtic share: if it keeps rising, deepen a Celtic drawback rather than weakening barbarians; (3) camp armies grow mostly from burn and loot Gold, not pillage, so check that a fallen capital does not snowball a camp. `raise_uprising` is a hook for a possible rebellion card and has no caller yet; delete it with the `uprisings` field if no card uses it. A loot animation (Gold carried off) is not built yet (#922): the loot shows only as a report line.
