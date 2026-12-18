# Game 2 log (Perfection, Normal)

Start wall-clock: 19:15:13

## Setup

### Title -> game mode list (setup-01)
Title screen: NEW GAME, MULTIPLAYER; bottom: Settings, High Score, Throne Room, About; NEWS button top right.
GAME MODE screen (setup-01) offers three cards plus a link:
- PERFECTION: "Show your skills on the global hiscore in the classic 30 turns game."
- DOMINATION: "Play until there is only one tribe left, with no time limit."
- CREATIVE: "Set up your own game and play however you like."
- "Boot Camp" text link at the bottom (tutorial).

### Tribes (setup-02, setup-03, 04-09)
Tribe picker comes BEFORE game settings. "Regular Tribes" (12) and "Special Tribes" (4), plus RANDOM TRIBE button and Bundles (Great Bundle "Save 45%", Mighty Mega Bundle "Save 50%") and "Restore Purchases".
- Free (no lock): Xin-xi, Imperius, Bardur, Oumaji.
- Locked regular: Kickoo, Hoodrick, Luxidoor, Vengir, Zebasi, Ai-Mo, Quetzali, Yadakk. Kickoo card shows price $0.99 (setup-04).
- Locked special: Aquarion ($0.99, setup-05), Elyrion (name shown in glyphs), Polaris, Cymanti.
- Each tribe card: art, 2-line flavour, start tech + start stars, and a second locked "skin" icon. Free tribe start bonuses:
  - Xin-xi: Climbing tech, 7 stars (setup-06)
  - Imperius: Organization, 5 stars (setup-09)
  - Bardur: Hunting, 5 stars (setup-07)
  - Oumaji: Riding, 6 stars (setup-08)
  - Kickoo (locked): Fishing, 5 stars. Aquarion (locked): builds land buildings on water, flooded terrain.

### Creative setup screen (setup-10 to setup-19) - not used, logged for ranges
One screen, sideways-scrolling pickers (tap a neighbour to step one notch):
- Game Mode: PERFECTION ("Get the highest possible score before the time runs out."), DOMINATION ("Wipe all the other tribes from the face of the Square. There can be only one."), INFINITY ("Play however you like, forever and ever").
- Opponents: 0..3 selectable (numbers up to 7+ are drawn but would not select past 3; likely capped by tribes owned - unverified).
- Difficulty: EASY, NORMAL, HARD, CRAZY.
- Map Type: DRYLAND, LAKES, PANGEA, CONTINENTS, ARCHIPELAGO, WATER WORLD.
- Map Size: TINY (121 tiles), SMALL, NORMAL (256), LARGE, HUGE (400), MASSIVE (900).
- Summary line e.g. "1 opponents, 256 tiles map". START GAME button.

### Perfection setup (setup-22 .. setup-30)
After tribe pick, Perfection shows only two pickers (no map type/size):
- Opponents (default 1; numbers 1..7+ drawn), Difficulty (EASY default, NORMAL, HARD, CRAZY).
- Summary: "1 opponents, 256 tiles map, 30 turn limit / Difficulty bonus: X%".
- Difficulty bonus seen: 1 opp: Easy 100%, Normal 120%, Hard 140%. 3 opp: Normal 150%, Hard 170%, Crazy 210%. Map stayed 256 tiles with 1-3 opponents.
PICKED: Oumaji (free; Riding, 6 stars), 1 opponent (default), Normal (120% bonus). Map: 256 tiles, type chosen by game.
Taps title->start (minimal path, excluding my exploration): NEW GAME, PERFECTION, Oumaji, PICK, NORMAL, START GAME = 6 taps.

## Turn 0 (game counter "0/30") - wall clock 19:19
Screenshots: start-01, start-02 (intro popup), turn-00, t00-rider-sel, unit-rider-card, t00-a..g, techtree-01..06, city-menu-01
- Intro popup "Mighty Leader!": "You have been chosen to rule the Oumaji tribe. Explore the world and expand your empire, but watch out for the other tribes. Objective: Get the highest possible score before the time runs out." [OK]. No other tutorial prompts.
- Top bar always visible: Score 520 | Stars (+2) 6 | Turn 0/30. Bottom bar: Settings, Game Stats (badge "1st"), Tech Tree, End Turn (big check, bottom right).
- Start: 1 city (Dorlim, capital, level 1, "2" star income shown beside name, 2 unit-slot dots), 1 Rider (10 HP) on the city. Visible: small patch of desert with ~12 fruit (green cactus fruit), fish in water to N/W, rest fog. Map edge (black space) visible to the SE: we start in a corner.
- Rider card (unit-rider-card): cost 3, Land, DASH/ESCAPE/FORTIFY, HP 10, Atk 2, Def 1, Move 2, Range 1. "0/3 to become a veteran."
- Tech tree (techtree-01..06): radial, my tribe icon centre, 5 tier-1 techs around it (Riding owned/green; Hunting 5, Organization 5, Fishing 5, Climbing 5; tier-2 Roads 6 and Free Spirit 6 shown priced because Riding owned). Others grey with names only: Hunting->Archery->Spiritualism, Hunting->Forestry->Mathematics; Fishing->Ramming->Aquatism, Fishing->Sailing->Navigation; Climbing->Meditation->Philosophy, Climbing->Mining->Smithery; Organization->Farming->Construction, Organization->Strategy->Diplomacy; Riding->Roads->Trade, Riding->Free Spirit->Chivalry. Footer: "Tech costs increase for each city in your empire."
Actions:
1. Rider move 2 tiles east (free). Revealed: a village (huts) SE of rider, a ruin to the east, map edge. Score 520->535 (exploring).
2. City -> Rider -> TRAIN (3 stars). Score 535->550. Stars 6->3.
3. End Turn.
Meaningful decisions: 3 (where to scout, train rider vs warrior vs buy Organization, which tech later). Taps: ~8 (excluding info/tech-tree browsing ~10).
Wanted but could not afford: Organization (5) to harvest the many fruit, in the same turn as a second rider.

## Turn 1
Screenshots: turn-01, t01-a..g
Start: stars 5 (+2/turn), score 550, cities 1, units 2.
Actions:
1. New rider (city) moved 2 SW (free). Revealed a second village to the W, palms, oasis; floating "+5p" per tile revealed.
2. Rider 1 moved onto village SE of capital. Banner: "Entering Village! Will be ready to capture next turn" (one-line top popup, auto-dismiss).
3. Tech tree -> Organization -> popup "This tech will enable the following: Harvest Fruit" -> RESEARCH (5 stars). Banner "Oumaji discovered the secret of Organization". Unaffordable techs get a red ring.
4. End turn.
Score 550->585 (exploration +5/tile, tech). Stars 5->0.
Decisions: 3 (scout direction, village vs ruin for rider 1, which tech). Taps: ~8.
Wanted but could not afford: harvesting fruit this turn (Organization took everything); the ruin east of the village is unexplored.

## Turn 2
Screenshots: turn-02, t02-a..j
Start: stars 2 (+2), score 685, cities 1, units 2. Game Stats badge showed "2nd" at turn start (AI ahead), back to "1st" after capture.
Actions:
1. Rider 1 (on village) -> tap -> bottom panel "Tap 'Capture' to add this city to your empire" -> Capture (free). FIRST EXPANSION: new city Ghsilim (level 1, income 1) on turn 2, cost 0 stars, 2 turns of one rider. Score 685->965 (+280). Income +2 -> +3.
2. Fruit tile next to Dorlim -> "Field, Fruit / Extract this resource to upgrade your city" -> Harvest Fruit (2) -> confirm card "Produces 1 population for Dorlim" -> DO IT. Score +5. Stars 2->0. Resources that can be harvested glow.
3. Rider 2 moved onto the west village ("Entering Village!"). Tapping a fish tile showed "Research Fishing to extract this resource" (greyed Fishing button).
4. End turn.
Decisions: 3 (capture, which fruit to harvest, rider 2 route). Taps: ~9.
Could not afford: more fruit harvests (2 each; ~10 visible fruit), Fishing (5) for the many fish.

## Turn 3
Screenshots: turn-03, t03-a..p, levelup-L2-dorlim, task-popup-park
Start: stars 3 (+3), score 985, cities 2, units 2.
Actions:
1. Rider 2 captured west village -> city Yelim (free). Score 985->1,265. Income +3->+4.
2. Tapped a fruit: card said it would feed Yelim, not Dorlim -> BACK (fruit tiles belong to the nearest city's border; the confirm card names the city).
3. Harvest fruit for Dorlim (2). Dorlim -> LEVEL 2. Popup "Dorlim level up! Dorlim upgraded to level 2 and its production has increased (+1 star). You also get to pick an additional reward:" WORKSHOP (+1 star/turn) or EXPLORER. Picked EXPLORER (free auto-moving scout). Income +4->+5. Score 1,265->1,440.
4. Popup "You got a new Task! Create a level 5 city to get Park of Fortune" [OK] (first task/monument hint).
5. Explorer auto-revealed the land to the SW: green land, a third village, mountain, orange fruit, cherry trees (another tribe's terrain) and a ruin. Score ->1,485.
6. Rider 1 moved toward the east ruin; a desert "pyramid" hill tile blocked the direct path, so it stopped beside the ruin. Revealed a lighthouse-like tower further east.
7. End turn (1 star unspent).
Decisions: 4 (which city gets fruit, Workshop vs Explorer, rider route, save 1). Taps: ~14 (two mis-taps while panning).
Could not afford: Fishing (5) and a third rider (3).
- (late turn 3) Popup 'You got a new Task! Find all four lighthouses to get Eye of God' (task-popup-lighthouses). Score 1,505.

## Turn 4
Screenshots: turn-04, t04-a..l
Start: stars 6 (+5), score 1,510, cities 3, units 3 (2 riders + explorer; explorer moves on its own).
Actions:
1. Rider 1 moved onto the ruin. Bottom panel: "No actions left. Press 'Next Turn' to move this unit again." (examine must wait until next turn).
2. Ghsilim city panel hint: "Build a road to connect this city to your capital." Trained Rider in Ghsilim (3). Score +15.
3. Rider 2 moved from Yelim 1 tile SW toward the SW village (mountain blocks the direct path).
4. Tried fruit SW of Yelim: "This resource is outside of your empire" (no harvest button). Harvested Yelim fruit instead (2) -> Yelim 1/2 pop. Spotted another village south of Yelim.
5. End turn. 1 star left.
Decisions: 4 (train where, rider 2 route, which fruit, save vs spend). Taps: ~16 (a lot of panning: map is wider than the phone screen at the default zoom).
Could not afford: Fishing (fish around all three cities), Climbing (blocks paths; mountains).

## Turn 5 - Game Stats check
Screenshots: turn-05, stats-t05, stats-moreinfo, t05-a..w, tip-popup-move, levelup-L3-dorlim
Start: stars 6 (+5), score 1,530, cities 3, units 4 (3 riders + explorer).
GAME STATS (stats-t05): "Game Mode: Perfection (Normal)", icons "256 Continents", "Perfection", "More info". Scores: Oumaji 1,530 (Ruled by Anonymous, 3 cities); "Unknown tribe" 995 (Unknown ruler, 1 city) - opponent not met yet, but its score and city count are shown. Tasks 2/7 listed: Metropolis 2/5 "Create a level 5 city"; Explorer 1/4 "Find all four lighthouses". More info: game ID, game version 124, turn, difficulty Normal, bonus 120%.
Actions:
1. Rider 2 moved onto the SW village ("Entering Village!").
2. Tapping rider 3 brought up "Here's a Tip! You should move this unit. Select the unit and tap any of the BLUE targets (These suggestions can be switched off in the menu)". So the PINK HEART bubble over a unit/city = the game's suggestion of what to act on next.
3. Rider 1 on ruin -> Examine -> "Population: You meet a nomadic tribe that settle in your capital!" (+3 pop) -> Dorlim LEVEL 3. Reward choice at level 3: CITY WALL or RESOURCES (5 stars). Picked Resources: stars 6->11. Income +5->+6. (levelup-L3-dorlim)
4. Rider 3 moved 2-3 tiles SW from Ghsilim toward the southern village.
5. Tech: tier-1 now 7, tier-2 10 (3 cities). Researched Fishing (7). Score +100.
6. Harvested fruit for Ghsilim (2) -> Ghsilim 1/2.
7. Harvested fruit for Yelim (2) -> Yelim LEVEL 2 -> picked WORKSHOP (+1 star). Income -> +8 expected.
8. End turn, 0 stars.
Decisions: 7 (examine, reward x2, rider route, which tech, which harvests). Taps: ~22.
Could not afford: fish harvests (Fishing bought but no stars left); Climbing; a rider for the cherry-blossom direction.

## Turn 6
Screenshots: turn-06, t06-a..v
Start: stars 8 (+8), score 1,755, cities 3, units 4.
Actions:
1. Rider 3 moved onto south village ("Entering Village!").
2. Rider 2 captured the far-west village -> 4th city Kebasi. Score 1,755->2,035. Income +8->+9.
3. Harvested 2 orange fruit for Kebasi (2+2) -> Kebasi LEVEL 2 -> Workshop. Income -> +11. (One tap landed on a mountain: "Mountain - You need to research Climbing to be able to move here".)
4. Fish tile now shows two buttons: Fishing (2) and Port (7, red ring = unaffordable). Fished for Dorlim (2) -> 2/4; fished for Yelim (2) -> 1/3.
5. Rider 1 (east corner, beside lighthouse) turned back SW; the east is a dead-end corner of the map.
6. End turn, 0 stars.
Decisions: 6 (capture, 3 harvest targets, reward pick, rider 1 route). Taps: ~20.
Could not afford: Port (7), Climbing (7), more units. Every star is going into city growth; all unspent resources are visible.

## Turn 7
Screenshots: turn-07, t07-a..zc, levelup-L3-kebasi
Start: stars 11 (+11), score 2,095, cities 4, units 4.
Actions:
1. Rider 1 (east corner) moved 2 SW back toward the centre (east is the map edge).
2. Rider 3 captured the south village -> 5th city Dorke. Score 2,095->2,375. Income +12.
3. Harvested fruit for Dorke (2). Score +5.
4. Opened tech tree: with 5 cities tier-1 techs cost 9, tier-2 cost 14 (was 5/6 with 1 city, 7/10 with 3). Looked at Climbing: "Movement, Defense Bonus" only - BACK, not worth it now.
5. Fished for Yelim (2) -> Yelim 2/3; Kebasi ocean fish (2) and 2 more Kebasi fish (2+2) -> Kebasi LEVEL 3 -> City wall or Resources -> Resources (+5 stars). Income +13.
6. Rider 2 sits in Kebasi (peninsula, no land exits) as garrison.
7. End turn with 6 stars saved (toward a 14-star tech).
Decisions: 6. Taps: ~30 (several camera auto-pans moved tiles under my finger; selecting the right fish took retries).
Could not afford: Roads/Free Spirit/Sailing (14); still no contact with the other tribe; the explorer has stopped revealing.
Note: tapping a unit that has a pink heart over it again pops the "Here's a Tip!" box every time.

## Turn 8
Screenshots: turn-08, t08-a..j
Start: stars 19 (+13), score 2,435, cities 5, units 4.
Findings: panning shows our land is the SE corner of the map (black space S and E). The white triangle pattern everywhere else is fog, not ice. Our land is ringed by dark "Ocean": tapping it says "Ocean - You need to research Sailing to be able to move here". So all further expansion needs boats.
Actions:
1. Rider 3 moved from Dorke into the cherry-blossom land next to the southern ruin (move range showed ~12 blue marks).
2. Researched Sailing (14): "Scout" unit + "Movement" (ocean). Score 2,435->2,635.
3. End turn with 5 stars (to build a Port, 7, next turn).
Decisions: 3 (save vs spend, Sailing vs Climbing/Roads, rider route). Taps: ~14.
Could not afford: Sailing + Port together (21 > 19).
First time stuck: from turn 8 the land is full; expansion is blocked behind a tech + building.

## Turn 9
Screenshots: turn-09, t09-a..m, building-port-card
Start: stars 18 (+13), score 2,635, cities 5, units 4.
Actions:
1. Built PORT on water by Kebasi (7). Card (building-port-card): "Produces 1 population for Kebasi. Port creates trade routes through Ocean, Water and Wetland to any other Port within a 5 tiles radius. Units that move here will turn into boats that can move on water."
2. Rider 2 moved onto the port -> became a boat instantly (score +15 from reveal). Next turn it can sail.
3. Rider 3 moved onto the southern ruin (examine next turn).
4. Built PORT by Dorlim (7) -> Dorlim 3/4.
5. Trained rider in Dorlim (3). City panel: "City lvl 3 - Choose a unit to train." Only Warrior (2) and Rider (3) offered.
6. End turn, 1 star.
Decisions: 5. Taps: ~18.
Could not afford: Roads (14) to link cities; ocean fish outside borders cannot be harvested at all.

## Turn 10 - wall clock 19:35
Screenshots: turn-10, stats-t10, t10-a..q, unit-scout-card, first-contact-xinxi
Start: stars 14 (+13), score 2,675, cities 5, units 5 (4 riders incl. 1 raft, explorer gone/idle).
GAME STATS (stats-t10): Oumaji 2,675 (5 cities); Unknown tribe 2,180 (3 cities). Tasks 2/7: Metropolis 3/5, Explorer 1/4.
Actions:
1. New Dorlim rider moved onto Dorlim port -> became a Raft.
2. Kebasi raft: unit panel "Raft (Rider)" with button "Upgrade to Scout" (5). Scout card (unit-scout-card): Water unit, DASH/CARRY/SCOUT/STATIC, HP 10, Atk 2, Def 1, Move 3, Range 2. Upgraded (5).
3. The scout's wider sight revealed the enemy: popup "You meet Xin-xi - Their leader Shayoszu bows in awe of your mighty civilization. The discovery of this sprawling tribe gives you a one time trade boost of 7 stars!" [7 stars button]. FIRST CONTACT turn 10, by sea, NW of Kebasi. Two Xin-xi warriors visible on a ruin/mountain just across the water. (first-contact-xinxi)
4. Scout sailed to an island village N of Kebasi and landed (became a rider again; score dipped 2,745->2,720 - unit type change seems to change score).
5. Rider 3 examined the southern ruin -> "New Friends! You encountered a mighty Swordsman who decided to join your tribe!" (free unit).
6. Researched Free Spirit (14): enables "Field Temple" and "Disband". Navigation now shows 19.
7. End turn.
Decisions: 6 (upgrade or not, attack warriors vs grab village, which tech, ruin). Taps: ~22 (lost the camera once panning).
Could not afford: Roads too; Navigation (19).

## Turn 11
Screenshots: turn-11, t11-a..x, stats-t11-xinxi-named, levelup-L4-dorlim, unit-swordsman-card
Start: stars 15 (+13), score 3,005, cities 5, units 6 (incl. new Swordsman).
Note: overnight a Xin-xi Swordsman (20 HP) appeared beside their 2 warriors across the strait from Kebasi.
Actions:
1. Captured the island village N of Kebasi -> 6th city Keyeji. Score 3,005->3,285. Game Stats now names the opponent: "Xin-xi - Ruled by Shayoszu (bot), 3 cities" 2,265 vs Oumaji 3,285 (6 cities).
2. Fished twice for Keyeji (2+2) -> Keyeji LEVEL 2 -> I tapped EXPLORER (meant to compare; kept it). The explorer revealed a large new desert area to the north with 2-3 villages, a ruin and a lighthouse.
3. Dorlim then levelled to 4 on its own (port trade route Dorlim<->Kebasi added population). Level-4 reward choice: POPULATION GROWTH or BORDER GROWTH. Picked Population growth (+3 pop). (levelup-L4-dorlim) Score -> 3,600. Income +16.
4. Dorlim raft: buttons "Disband Raft" and "Upgrade to Scout" (5). Upgraded and sailed 3 tiles west.
5. Trained a rider in Dorlim (3).
6. Swordsman card: Land, veteran, DASH, HP 20, Atk 3, Def 3, Move 1, Range 1, cost 5 (Swordsman needs Smithery to train; this one came free from a ruin). Left it near Dorke.
7. End turn, 3 stars.
Decisions: 7. Taps: ~30.
Could not afford: Roads (14) to connect Yelim/Ghsilim/Dorke to the capital; Navigation (19).

## Turn 12
Screenshots: turn-12, t12-a..ze, task-popup-bazaar, levelup-L5-dorlim, task-complete-metropolis, monument-park-card
Start: stars 19 (+16), score 3,660, cities 6, units 7.
Actions:
1. Built PORT by Keyeji (7). Popup "You got a new Task! Connect 5 cities to your capital to get Grand Bazaar" (task-popup-bazaar). Port trade routes count as connections.
2. The new trade route fed Dorlim -> LEVEL 5. Level-5 reward choice: PARK (250p, +1 star) or SUPER UNIT. Picked Park. (levelup-L5-dorlim)
3. Popup "Metropolis was completed - You can now construct Park of Fortune! This epic monument will bring wealth and glory to the nearest city." (task-complete-metropolis). Score 3,660->3,925.
4. Scout 1 sailed NW to scout; Dorlim rider moved onto Dorlim port (boat).
5. Monument: tile action "Park of Fortune" (0 stars): "Produces 3 population for <city>. Is worth 400 points of score. Can only be built once." (monument-park-card). Built it on a field tile in Kebasi's border -> score 3,970->4,375. Kebasi -> LEVEL 4 -> Population growth / Border growth: picked Border growth (score +200 -> 4,575).
6. Fished for Keyeji (2) -> Keyeji LEVEL 3 -> Resources (+5 stars).
7. Tech check: with 6 cities tier-1 = 10, tier-2 = 16, tier-3 (Navigation, Chivalry) = 22. Unaffordable shown with red ring. Saved 15 stars.
8. End turn.
Decisions: 8 (3 reward picks, monument placement, port site, scout route, save vs spend). Taps: ~35.
Could not afford: Roads/Farming/Strategy (16) this turn after the port.
Note: level 5 came on turn 12; level-ups now cascade from port trade routes without any harvest.

## Turn 13
Screenshots: turn-13, t13-a..z
Start: stars 35 (+20), score 4,615, cities 6, units 8.
Actions:
1. Keyeji raft -> Upgrade to Scout (5) -> sailed 3 tiles NE onto an island village ("Entering Village!").
2. Swordsman moved 1 N; rider moved 1 tile (forest slows it).
3. Researched Roads (16): enables Road and Bridge. (A mis-tap afterwards opened the Mining info card: "Mining (locked) 16 / Mine 5: Produces 2 population. Must be on a tile with Metal.")
4. Road card: "Build roads to connect cities with the capital. Connected cities get 1 population as a reward. Roads also give a movement bonus for all units. Can be done even outside of your territory." 3 stars per tile.
5. Road x2 Yelim<->Dorlim (3+3): the game drew the link including an existing bridge-like piece -> Yelim LEVEL 3 -> Resources (+5).
6. Road x2 Dorke->north (3+3) -> Dorke connected, grew to 2/... pop.
7. Game Stats (opened by a mis-tap): Oumaji 4,865 (6 cities) vs Xin-xi 2,335 (3 cities). Tasks 3/7: Metropolis Complete!, Explorer 2/4, Network 3/5 "Connect 5 cities to your capital".
8. End turn, 5 stars.
Decisions: 7. Taps: ~40 (tile targeting on the iso grid is error-prone at this zoom).
Could not afford: road to Ghsilim (needs ~3 tiles = 9).
- Dorke LEVEL 2 popup appeared only when I pressed End Turn -> Workshop (+1).

## Turn 14
Screenshots: turn-14, t14-a..zi, task-complete-network, monument-bazaar-card
Start: stars 28 (+23), score 4,915, cities 6, units 8.
Actions:
1. Scout on the NE island village captured it -> 7th city Mubasi. Score 4,915->5,195.
2. Fished for Mubasi (2) -> LEVEL 2 -> Workshop.
3. Built Port at Mubasi (7) -> trade route -> popup "Network was completed - You can now construct Grand Bazaar!" (task-complete-network).
4. Fished for Mubasi (2) -> LEVEL 3 -> Resources (+5).
5. Scout 2 sailed NW next to a village on the northern desert coast (capture next turn).
6. Built Grand Bazaar (0 stars; "Produces 3 population for Ghsilim. Is worth 400 points of score. Can only be built once.") next to Ghsilim -> score 5,300->5,700, Ghsilim LEVEL 2 -> Workshop.
7. Road on the tile between Dorlim and the bazaar (3), road on the bazaar tile itself (3) -> Ghsilim connected -> LEVEL 3 -> Resources (+5).
8. Tech prices with 7 cities: tier-1 11, Navigation 25. Researched Climbing (11).
9. End turn, 8 stars.
Decisions: 9. Taps: ~40.
Could not afford: Navigation (25).
Note: income has gone from +2 (turn 0) to +30 (turn 14); score 520 -> 5,800.

## Turn 15 - Game Stats check
Screenshots: turn-15, stats-t15, t15-a..q
Start: stars 38 (+30), score 5,900, cities 7, units 8.
GAME STATS (stats-t15): Oumaji 5,900 (7 cities); Xin-xi 2,725 (3 cities). Tasks 3/7: Metropolis Complete!, Explorer 2/4, Network Complete!
Actions:
1. Scout 2 landed on the north-desert coast village beside a lighthouse ("Entering Village!"); revealed fruit fields there.
2. Mubasi rider moved onto Mubasi port (boat).
3. Tech: Mining (18) researched (score +200). Saw Trade 25 (Market + crown icon), Meditation 18, Hunting 11.
4. Built MINE on Mountain/Metal by Kebasi (5): "Produces 2 population for Kebasi."
5. Moved rider onto the mountain (Climbing) and swordsman west toward Kebasi.
6. End turn with 15 stars saved toward Trade.
Decisions: 5. Taps: ~22.
Could not afford: Trade (25) together with Mining.

## Turn 16
Screenshots: turn-16, t16-a..w
Start: stars 45 (+30), score 6,085, cities 7, units 8.
Actions:
1. Captured the north-coast village by the lighthouse -> 8th city Onlimlim. Score 6,085->6,365.
2. Harvested 1 fruit (2) for Onlimlim; a second fruit tap landed off-target (the action-button positions shift with how many actions a tile has: Harvest/Road/Temple vs Fishing/Port vs Mine, so a fixed-position tap macro mis-fires).
3. Built MINE on desert mountain metal (5) -> Onlimlim LEVEL 2 -> Workshop.
4. Built PORT at Onlimlim (7) -> trade route.
5. Tech: Trade (28 with 8 cities): enables Market (5: "Produces 1 star for each nearby Windmill, Forge, Sawmill each turn. You can only build one Market per city.") and "Wealth" task: "Gather 100 stars to get Emperors Tomb". Researched it (score +300). Stars 31->3.
6. End turn.
Decisions: 5. Taps: ~35.
Note: Trade turned out to be a score buy, not an economy buy: I have no windmills/forges/sawmills for markets. The Wealth task (bank 100 stars) now competes with spending every turn.

## Turn 17
Screenshots: turn-17, t17-a..i, unit-warrior-card
Start: stars 36 (+33), score 6,725, cities 8, units 8.
Situation: THREE Xin-xi warriors (one fortified on a mountain ruin) now stand on the green land between Keyeji and Kebasi, partly inside my border. Tapping a port south of Kebasi shows "Port - Xin-xi" with a red border: Xin-xi has a city somewhere in the fog to the SW, reachable by sea.
Actions:
1. Keyeji -> Warrior card (unit-warrior-card: Land, DASH/FORTIFY, HP 10, Atk 2, Def 2, Move 1, Range 1, cost 2) -> TRAIN (2) as garrison. (First tap on the unit icon only opens the card; TRAIN is a second tap.)
2. Swordsman: checked its moves; no route toward the Xin-xi port by land; left it beside Kebasi as a guard.
3. Deliberately saved stars: plan is to hold 100 stars at once for the Wealth task (Emperor's Tomb, 400 points).
4. End turn with 34 stars.
Decisions: 4 (garrison vs attack, unit type, save vs spend, whether to chase the hidden Xin-xi city). Taps: ~15.
Could not do: reach the Xin-xi warriors (they are across water from my land units; my boats are in the north).

## Turn 18
Screenshots: turn-18, t18-a..f
Start: stars 67 (+33), score 6,735, cities 8, units 9.
Situation: now TWO Xin-xi ports linked by a trade route in the water south of Kebasi; their city is still hidden in the fog. One Xin-xi warrior left on the green land west of Keyeji.
Actions:
1. Spent nothing on purpose (67 + 33 income = 100 next turn for the Wealth task).
2. Onlimlim rider moved 2 tiles SW toward a village and a ruin on the north desert.
3. End turn.
Decisions: 2. Taps: ~12.
First time I chose to do nothing with my stars: the 100-star task makes banking the right call.

## Turn 19
Screenshots: turn-19 (= task-complete-wealth), t19-a..zh, monument-tomb-card
Start: stars 100 (+33), score 6,735, cities 8, units 10.
Actions:
1. Popup at turn start: "Wealth was completed - You can now construct Emperors Tomb!" (holding 100 stars at turn start is enough; the stars are not consumed).
2. Built EMPERORS TOMB (0 stars; "Produces 3 population for Onlimlim. Is worth 400 points of score.") next to Onlimlim -> score 6,735->7,135 -> Onlimlim LEVEL 3 -> Resources (+5).
3. Tech spree (prices now: tier-1 12, tier-2 20, tier-3 28 with 8 cities):
   - Hunting (12) - partly by accident while panning, +100 score.
   - Meditation (20): Mountain Temple + task "Pacifist: Make no attacks for 5 turns to get Altar of Peace" (new task popup).
   - Philosophy (28): Mind Bender, LITERACY ("reduces the price of all technologies by 33%", shown as a footer on the tech tree), and task "Genius: Discover all available technologies to get Tower of Wisdom". After it: Forestry 14, Navigation 19, Archery 14, Ramming 14.
   - Navigation (19): Bomber + Gather Stars ("Instantly gives you 8 stars. Can be done even outside of your territory. Must be done by a unit on a Starfish tile.")
   - Forestry (14).
   Score 7,185 -> 8,295 from techs alone (roughly +100 per tier-1, +200 tier-2, +300 tier-3).
4. Onlimlim rider moved onto the last north-desert village ("Entering Village!").
5. Fished for Keyeji (2).
6. Not attacking the Xin-xi warriors standing in my territory: the Pacifist task rewards 5 turns without attacks, and they do no damage just standing.
7. End turn, 10 stars.
Decisions: 10 (which monument tile, 5 tech picks, attack vs pacifist, rider, harvest). Taps: ~45.
Note: from turn 19 the tech tree is the main score sink; techs add score directly, cities only through population.

## Turn 20 - wall clock 19:57 - Game Stats check
Screenshots: turn-20, stats-t20, stats-t20b, t20-a..j
Start: stars 44 (+34), score 8,295, cities 8, units 10.
GAME STATS (stats-t20, stats-t20b): Oumaji 8,295 (8 cities); Xin-xi 3,880 (5 cities). Tasks 6/7: Metropolis Complete, Explorer 2/4, Network Complete, Wealth Complete, Pacifist 1/5, Genius 14/25 ("Discover all available technologies").
Actions:
1. Techs: Archery (14), Ramming (14), Farming (14). Score 8,295 -> 8,895. Remaining unresearched: Spiritualism 19, Aquatism 19, Mathematics 19, Chivalry 19, Strategy 14, Smithery 19, Construction, Diplomacy.
2. Raft at Mubasi (now offers Upgrade to Scout 5 / Rammer 5 / Bomber 15) moved onto a starfish tile.
3. End turn, 2 stars.
Decisions: 3 (Genius race vs growth: chose techs because they pay score immediately and feed the 400-point task). Taps: ~18.
Plan stated for the analyst: the last 10 turns are a checklist (finish 25 techs, hold Pacifist to 5, gather starfish), not exploration.

## Turn 21
Screenshots: turn-21, t21-a..f
Start: stars 36 (+34), score 8,895, cities 8, units 10.
Situation: a Xin-xi boat appeared south of Kebasi; one Xin-xi warrior still idles on the green land.
Actions:
1. Raft on starfish -> tap starfish bubble -> Gather Stars: +8 stars instantly (36->44); three star icons fly to the counter. No score change.
2. Techs: Mathematics (19), Spiritualism (19). Score 8,895 -> 9,495. Genius ~19/25.
3. End turn, 6 stars.
Decisions: 3. Taps: ~12.
Could not afford: a third tech this turn.

## Turn 22
Screenshots: turn-22, t22-a..i
Start: stars 40 (+34), score 9,495, cities 8, units 10.
Situation: a Xin-xi BOAT (15 HP) now sits on Xin-xi's port right next to Kebasi, plus a Xin-xi warrior south-east of it and 3 warriors + 1 boat (10 HP) around Keyeji. My swordsman's attack mark appeared on the boat (red ring) - first real chance of combat.
Actions:
1. Swordsman: chose NOT to attack (Pacifist task running) - moved it into Kebasi as garrison instead.
2. Rider moved off the mountain into the cherry land toward the Xin-xi warrior near Dorke (blocking).
3. Techs: Strategy (14), Construction (19). Score 9,495 -> 9,995. Left: Chivalry 19, Diplomacy 19, Smithery 19, Aquatism 19.
4. End turn, 7 stars.
Decisions: 4 (attack vs pacifist is the real tension now). Taps: ~14.

## Turn 23
Screenshots: turn-23, t23-a..e
Start: stars 41 (+34), score 9,995, cities 8, units 10.
FIRST COMBAT (received): during Xin-xi's turn their boat attacked my warrior in Keyeji: warrior 10 -> 6 HP (no popup, just the HP badge on the unit changing). A Xin-xi boat (5 HP) and raft (10 HP) are next to Keyeji; 3 warriors on the green land.
Actions:
1. Warrior in Keyeji: offered "Select a red mark to attack!" on the 5-HP boat, or Recover. Chose RECOVER (Pacifist task still running; city not in danger from a 5-HP boat).
2. Techs: Chivalry (19), Smithery (19). Score 9,995 -> 10,595. One accidental tap opened "Climbing (completed)" info, closed it.
3. End turn, 3 stars. Left: Diplomacy 19, Aquatism 19.
Decisions: 3 (attack vs recover is the meaningful one). Taps: ~14.
Could not afford: Diplomacy + Aquatism (38) this turn.
- (end of turn 23, while 'Waiting for Shayoszu...' banner showed) popup 'You got a new Task! Kill 10 enemies in battle to get Gate of Power' (task-popup-gate-of-power) - unlocked by Chivalry/Smithery.

## Turn 24
Screenshots: turn-24 (= task-complete-pacifist), t24-a..z, unit-defender-card, diplomacy-reveals-capital
Start: stars 3 shown, then income animates in city by city (star icons fly from each city to the counter) -> 37 (+34), score 10,580 (down 15 from 10,595), cities 8, units 10->9.
Popup at turn start: "Pacifist was completed - You can now construct Altar of Peace!" (task-complete-pacifist).
FIRST UNIT LOST (turn 23->24, enemy turn): my rider in the cherry land near Dorke was killed by Xin-xi (a warrior now 8 HP and a swordsman 15 HP stand there). No popup or report; the only signals were a -15 score change and the unit missing. The enemy swordsman is now adjacent to the empty city Dorke.
Actions:
1. Farm on Crop beside Dorke (5): "Produces 2 population for Dorke". (Farming had been researched for score; this is the first time I noticed the crop tiles.)
2. Dorke city menu now lists many units: Archer 3, Defender 3, Mind Bender 5, Swordsman 5, Catapult (cut off), plus Warrior/Rider off-screen. Trained DEFENDER (3) in Dorke as garrison. Card (unit-defender-card): Land, FORTIFY, HP 15, Atk 1, Def 3, Move 1, Range 1; in the city it shows "Defense 3 (x1.5)".
3. Mine on the mountain metal by Dorke (5) -> Dorke LEVEL 3 -> chose CITY WALL this time (enemy adjacent) instead of Resources.
4. Lumber Hut on forest beside Dorke (3) ("Produces 1 population"). Forest tile actions: Clear Forest, Road 3, Lumber Hut 3, Burn Forest 3, Forest Temple 15.
5. Could not find a Field tile inside a border near Dorke for the Altar of Peace (tiles outside borders say "This resource is outside of your empire"; mountain tiles only offer Mountain Temple) - postponed.
6. Researched Diplomacy (19): score 10,655 -> 10,960; the camera jumped to the Xin-xi CAPITAL "Guyo" on the ice SW of my land, revealed for the first time (diplomacy-reveals-capital). Only Aquatism left for Genius.
7. End turn, 2 stars.
Decisions: 8 (defend vs ignore, which unit, wall vs resources, where to put the altar, spend on tech vs buildings). Taps: ~40.
Could not do: Altar placement (no free field in border on screen); Aquatism (19) together with Diplomacy.

## Turn 25 - Game Stats check
Screenshots: turn-25, stats-t25, stats-t25b, t25-a..z, task-complete-genius, monument-tower-card, monument-altar-card
Start: stars 33 (+31), score 10,960, cities 8 (+1 this turn), units ~10.
GAME STATS (stats-t25b): Oumaji 10,960 (8 cities); Xin-xi 5,645 (7 cities). Tasks 7/7 listed: Metropolis Complete, Explorer 2/4, Network Complete, Wealth Complete, Pacifist Complete, Genius 24/25, Killer 2/10 ("Kill 10 enemies in battle"; the 2 is presumably kills already credited, though I made no attacks - unexplained). Xin-xi went from 5 to 7 cities between turns 20 and 25.
Situation: a Xin-xi swordsman (20 HP) sits on a ruin in the north desert, next to my rider who had entered the village there.
Actions:
1. Rider captured the north-desert village -> 9th city KEKEYE (score 10,960 -> 11,240).
2. Researched AQUATISM (21) = last tech -> "Genius was completed" (task-complete-genius). Score -> 11,540. All 25 techs researched.
3. Built TOWER OF WISDOM (0) on a field next to Kekeye -> +400 (11,945) -> Kekeye level 2 -> Workshop.
4. Built ALTAR OF PEACE (0) on a crop field next to Kekeye -> +400 (12,400) -> Kekeye level 3 -> CITY WALL (enemy swordsman adjacent).
5. Harvest fruit (2) and fishing (2) for Kekeye -> Kekeye level 4 -> Population growth -> Kekeye level ~4 with pop 5 bar shown.
6. A second fruit tap hit a tile with only Destroy Building/Road (the Tower tile) - no cost.
7. End turn, 6 stars, score 12,505.
Decisions: 7 (tech, two monument placements, two level-up rewards, harvest targets). Taps: ~35.
Note: three monuments (1,200 points) were built in one turn in a freshly captured level-1 city; monuments also add population, so they push the host city up levels (3 level-ups in one turn).

## Turn 26
Screenshots: turn-26, t26-a..zm, building-windmill-card
Start: stars 42 (+36), score 12,120 (DOWN from 12,505), cities 8 (was 9), units ~9.
CITY LOST: Xin-xi captured MUBASI (my level-4 island city) during their turn 25. No popup or event report; I found it by seeing Mubasi drawn red with a Xin-xi flag and the score down 385. A Xin-xi boat (15 HP) sits next to it. My raft was outside my territory and "You can only upgrade ships inside your territory", so I could not convert it to a Rammer to strike back this turn.
Also learned: my Keyeji warrior shows "Warrior (1/3 kills)" - it killed an attacker while defending, which explains Killer 2/10 without my attacking. Kills on defence do not break Pacifist.
Actions:
1. Raft moved back into my waters near Onlimlim (so it can upgrade next turn).
2. Keyeji warrior: Recover.
3. Discovered the glowing tiles across my desert are CROP; after Farming (researched turn 20 for score) I had never built a single farm until turn 24. Farms (5 each, +2 pop): 5 built this turn around Dorlim, Dorke and Yelim.
4. Windmill (5) next to the farms ("Produces 1 population for each nearby Farm, Aqua Farm. One per city").
5. Dorke level 4 -> BORDER GROWTH (+235 score in one tap: territory is scored) -> Dorke level 5 -> PARK (+250p).
6. Yelim level 4 -> Border growth (+95).
7. End turn, 2 stars, score 12,795.
Decisions: 9. Taps: ~45.
Could not do: retake Mubasi (no attacker in reach). Lesson for the analyst: border growth was worth more points than any building this late.

## Turn 27
Screenshots: turn-27, t27-a..ze, combat-first-attack
Start: stars 37 (+35), score 12,780 (-15 overnight, cause not visible), cities 8, units ~10.
Threats seen: Xin-xi boat (15 HP) next to my CAPITAL Dorlim whose only nearby unit was a 5-HP raft on the port (the city tile itself was empty); Xin-xi boat (8 HP) next to Kebasi; Xin-xi ship (10) by Mubasi.
Actions:
1. Farms (5 each): one by Dorke, two by Kebasi, one by Ghsilim -> Kebasi level 5 -> PARK (+250p) (score 12,795 -> 13,075).
2. FIRST ATTACK OF THE GAME (turn 27 of 30): Kebasi swordsman (13 HP, veteran) attacked the adjacent Xin-xi boat (8 HP). Result: boat 8 -> 1 HP, my swordsman 13 -> 7 HP from the counter-attack (combat-first-attack). No damage forecast was shown before the tap; the result appears only as changed HP numbers.
3. Capital defence: raft on Dorlim port -> RECOVER (5 -> 9 HP). Trained DEFENDER (3) in Dorlim (city level 5 offers Archer 3, Defender 3, Mind Bender 5, Swordsman 5, Catapult 8).
4. Rider moved next to the east lighthouse (Explorer still shows 2/4; reaching it did not trigger anything visible).
5. Windmill (5) next to the Ghsilim farm.
6. End turn, 9 stars, score 13,115.
Decisions: 9. Taps: ~45.
Could not do: retake Mubasi (needs a land unit; 3 turns left). Lesson: I built no army for 26 turns; by the end, every Xin-xi boat was a threat I could only answer with garrisons.

## Turn 28
Screenshots: turn-28, t28-a..u, combat-first-kill, enemy-capturing-city, building-temple-card
Start: stars 41 (+32), score 11,870 (DOWN 1,245 from 13,115), cities 7 (was 8), units ~10.
SECOND CITY LOST: Xin-xi captured KEKEYE, the city holding my Tower of Wisdom and Altar of Peace. A Xin-xi unit with 40 HP (a Giant / super unit, my reading of the "40") plus a 20-HP swordsman, a warrior and a boat stand around it. The City Wall I picked there on turn 25 did not save it. The monuments' 800 points appear to have gone with the city (score -1,245). No popup again.
Actions:
1. Onlimlim (next to Kekeye): trained DEFENDER (3).
2. Raft moved onto a starfish tile outside my border (gather has to wait for next turn).
3. Kebasi swordsman (7 HP) attacked the Xin-xi swordsman on Kebasi's mine, which showed 1 HP -> KILLED it; my swordsman stepped onto the mountain (combat-first-kill). My first kill by attacking.
4. Kebasi was left empty -> trained DEFENDER (3) there.
5. YELIM: a Xin-xi swordsman (15 HP) is standing IN Yelim; tapping it says "This enemy is capturing your city!" (enemy-capturing-city). Nothing of mine could reach it this turn, so Yelim will fall.
6. Built WATER TEMPLE (20) in Dorlim waters: "Produces 1 population... worth 100 points of score. Water Temple give 100 points every 2 turns." -> Dorlim level 6 -> PARK (+250).
7. End turn, 15 stars banked for a temple next turn. Score 12,275.
Decisions: 9 (defend which city, attack odds, temple vs farms, park vs super unit). Taps: ~40.
Note: temples are by far the best late score per star (100 points for 20 stars vs about 10 points for a 5-star farm) and I found them only on turn 28.

## Turn 29
Screenshots: turn-29, t29-a..j
Start: stars 45 (+30), score 11,350 (DOWN 925 from 12,275), cities 6, units ~10.
THIRD CITY LOST: Xin-xi took YELIM (the city the swordsman stood in last turn). Xin-xi ships (10 HP each) sit next to Keyeji and Yelim. Mubasi, Kekeye and Yelim are all now red.
Actions:
1. Raft on starfish -> Gather Stars +8 (45 -> 53).
2. Built two WATER TEMPLES (20 each) in Kebasi's waters: +105 each (11,350 -> 11,560); Kebasi level progress up.
3. End turn with 13 stars (nothing worth more than a few points left within reach).
Decisions: 3. Taps: ~15.
Could not do: retake any lost city (no attackers anywhere near).

## Turn 30 (final)
Screenshots: turn-30, stats-t30, stats-t30b, t30-a..i
Start: stars 40 (+27), score 11,650, cities 6 (Keyeji has a Xin-xi warrior inside it, being captured), units ~9. The End Turn button now reads "Finish Game" (green).
GAME STATS (stats-t30b) before the last moves: Oumaji 11,650 (6 cities); Xin-xi 9,015 (10 cities). Tasks: Metropolis, Network, Wealth, Pacifist, Genius Complete; Explorer 2/4; Killer 4/10.
Actions:
1. Two WATER TEMPLES (20 each) in Kebasi's waters: 11,650 -> 11,860. Tapping an older temple shows "Water Temple level 1/5 - Next level in 1 turns" (temples level up over time).
2. 0 stars left. Pressed Finish Game.
Decisions: 2. Taps: ~12.

## End of game
Screenshots: end-01 (score breakdown with "Great! New top result!" and "Amazing! New personal all time high!" banners), end-02 (same screen with VICTORY header).
Wall clock: end 20:20 (start 19:15, turn 0 19:19, turn 10 19:35, turn 20 19:57). Total about 65 minutes.
End screen: "VICTORY - We have reached the end of time."
- Army & Territory 2,360 (8 units, 72 tiles empire)
- Science 5,500 (25/25 technologies researched)
- Cities 2,200 (6 cities)
- Monuments & Temples 1,800 (3 monuments, 5 temples)
- Difficulty Bonus 2,372 (120%)
- FINAL SCORE 14,232. 2 of 3 stars; the caption under the stars is partly hidden behind the SHOW HISCORE button (it appears to read "30,000 needed for next star"; partly unreadable).
- Final in-game ranking (Game Stats, turn 30): Oumaji 11,650 vs Xin-xi (bot) 9,015 -> 1st of 2. Xin-xi's final score after its bonus was not shown.
Not tapped: "SHOW HISCORE" (may lead to an online leaderboard) and "Log in to submit high scores" (forbidden).

### Totals
- Turns: 30/30 played.
- Techs: 25/25.
- Cities: peak 9 (turn 25); ended with 6. Lost Mubasi (t25-26), Kekeye (t27-28), Yelim (t28-29); Keyeji was being captured on turn 30.
- Monuments: Park of Fortune, Grand Bazaar, Emperor's Tomb, Tower of Wisdom, Altar of Peace built (5); 3 counted at the end because Tower and Altar were lost with Kekeye. Tasks completed 5 of 7 (Explorer 2/4, Killer 4/10 not done).
- Units trained (counted from the log): about 8-9 (warriors, defenders, scouts, riders, swordsman). Units lost: at least 1 rider (turn 23-24); others not tracked.
- Attacks made: 2 (turn 27 hit, turn 28 kill), both in the last 4 turns.
- Actions: roughly 250-300 meaningful actions across the game, about 900-1,000 taps (estimate from per-turn counts, not a precise tally).
### When the winner looked obvious
Oumaji led from about turn 11-13 (Game Stats at t15: well ahead). The gap was 8,295 vs 3,880 at t20 and 10,960 vs 5,645 at t25, then narrowed fast in the last 5 turns (11,650 vs 9,015 at t30) as Xin-xi took 3-4 of my cities with boats, a 40-HP unit and swordsmen while I had built almost no army. Xin-xi ended with 10 cities to my 6.
