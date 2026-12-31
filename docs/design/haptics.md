# Game event → haptic map

This is the single source of truth for Legatum's haptics and the sounds that go with them. Every `feel.*` call plays its sound on every device. The vibration goes through the browser's Vibration API, which only Android browsers offer (a tablet, here), so everywhere else the call is a sound alone and Settings hides the Haptics switch. Add a row before adding a call anywhere. The semantic names are the `feel.*` functions in `app/src/feel/haptics.ts`; the "Pulse" column is the pulse there. "Viewer" means the local player whose screen is shown.

## Direct interactions (fire at the moment of user intent)

| feel call | Trigger | Pulse | Notes |
| --- | --- | --- | --- |
| `select` | Tap a unit, city or technology to select or inspect it | `selection` | Also used for segmented controls, lobby options and tab switches |
| `select` | Toggle Auto-explore on or off | `selection` | No feedback per automated move |
| `snap` | A point lands on the victory track in a mission's moment (`celebrate/VpTakeover.tsx`) | `selection` | Once per point |
| `preview` | First tap on a destination shows a path and forecast | `soft` | Subtle "armed" feeling |
| `commit` | A unit order is confirmed (move, found, air order, goal action) | `medium` | Attack confirm uses `rigid` instead |
| `queue` | A production or research choice is confirmed | `medium` | Its own sound (a page turn); a unit order is a cloak swish |
| `commitAttack` | Attack confirmed | `rigid` | |
| `purchase` | Gold spent on a Buy | `medium` then `success` | Only if the buy validates |
| `invalid` | A tap that can't do anything (unreachable tile, blocked action) | `warning` | Pair it with the visible reason; never error-buzz silently |
| `ready` | Ready / End turn pressed | `heavy` | Unready: `light` |
| `longPress` | Long-press opens context actions | `medium` | At the moment the menu appears |
| `select` (haptic only) | Tap any other button on the title screen | `selection` | `touchHaptic`: no sound on menu taps |
| `commit` (haptic only) | Tap the title screen's primary action (Single Player, Continue, Resume) | `medium` | `touchHaptic`: no sound on menu taps |
| `select` | The first tap of a two-tap action arms it: a synced game's × in the Account window (its second tap adds no `commit`) | `selection` | A second tap within about 350 ms of arming is a double tap: ignored, with no haptic (`ui/useTwoTap.ts`). The armed row says what the second tap does |

## Turn resolution (calls with no screen of their own fire when the turn result is applied, in narrative order, spaced about 120 ms apart, at most 4 of them, the most important win; the others fire as their screen opens)

A call that belongs to a full-screen alarm or a story card waits for it and plays as that screen opens, once, so it never comes before the fight it is about (#4451, `app/src/celebrate/feedback.ts`). `cityLost`, `cityCaptured`, `warDeclared`, `discovery` and `techComplete` are examples. It plays with the first such screen to open; closing the story early leaves the rest silent. `turnResolved`, `battleWon`, `battleLost`, `warning` and any call with no screen of its own play when the result is applied. The next turn replaces any that never played.

| feel call | Game event (core `Event`) | Pulse |
| --- | --- | --- |
| `turnResolved` | New planning turn begins | `soft` |
| `battleWon` | A viewer's unit won a battle or took no losses | `medium` |
| `battleLost` | A viewer's unit was destroyed | `heavy` |
| `discovery` | The viewer opened a ruin (all reward kinds and tiers; once per turn) | `light` then `success` |
| `cityFounded` | The viewer's city was founded | `success` |
| `cityCaptured` | The viewer captured a city | `success` + `heavy` |
| `cityLost` | The viewer lost a city | `error` |
| `techComplete` | The viewer completed research | `success` |
| `buildingComplete` | A viewer building completed (Great Work: see below) | `light` |
| `greatWork` | The viewer built a world wonder or a great deed's building, or completed a mission | `success` + `heavy` |
| `vpGained` | A mission scores again for the viewer | `medium` |
| `vpGained` | A treaty took effect for the viewer's team (an accepted Peace, Alliance or Open Borders offer, with any deal Gold); its moment card's tier sting voices it (`sting.notable`; `sting.major` for an Alliance) | `medium` |
| `vpLost` | The viewer lost a title | `warning` |
| `warning` | Bankruptcy disband forecast, a city starving, or an enemy adjacent to a city (first time only); Live game feedback stopped (at once for a blocked or missing mic; after 10 s of the speech service being offline, then every 5 min while it stays down) | `warning` |
| `greatWork` | The viewer's team reaches its victory target (`VictoryHoldStarted`) | `success` + `heavy` |
| `warDeclared` | Another empire declared War on the viewer's team (`WarDeclared`) or joined a War against it (`WarJoined`) | `error` then `heavy` |
| `warDeclared` | Another team, an ally included, reaches its victory target (`VictoryHoldStarted`) | `error` then `heavy` |
| `eliminated` | The viewer is eliminated | `error` then `heavy` |
| `victory` | The viewer's team wins | `success`, then after 180 ms `heavy`, then after 180 ms `rigid` |
| `defeat` | Another team wins | `heavy` |

## Multiplayer

Only `teamPing` is wired today.

| feel call | Trigger | Pulse |
| --- | --- | --- |
| `partnerReady` | A teammate or other human marks Ready | `light` |
| `allReady` | The last human readies and the turn begins resolving | `medium` |
| `seatTaken` | Your seat was taken over on another device | `warning` |
| `teamPing` | A teammate pings a tile (not your own pings) | `light` |

## Never

- Pan, drag, scroll or inertia; tooltip open or close; toast dismiss; any AI-only event the viewer can't see (fog: only use the viewer's filtered events); repeated identical events in one turn beyond the first.

## Celebration sound hooks

Each accepted `feel.*` call may carry `sting.minor`, `sting.notable`, `sting.major`
or `fanfare.legendary`. Tier hooks share the same debounce and four-call turn cap;
they do not add a second haptic or sound. A wired tier hook replaces the semantic
sound, otherwise the existing semantic sound plays. `discovery` and all four hooks ship CC0 Kenney sounds in the audio manifest: a
single pluck, short pizzicato, fuller pizzicato, and an orchestral Hit fanfare.
Interrupted celebrations cancel only their decorated beats; losses still play. Partner celebration cards have no haptic.

## Battle and land sound (no haptic)

These are heard, not felt, and are not `feel.*` events: the map schedules them itself (`app/src/feel/battleSound.ts`, `app/src/feel/sound.ts`).

| Sound | Trigger | Limit |
| --- | --- | --- |
| Bow, arrow hit | An archer or crossbow volley in the turn's battle animation leaves, and lands if it did damage | 2 each a turn |
| Catapult throw, stone hit | A stone shot leaves and lands | 1 throw, 2 hits a turn |
| Hooves, clash | A melee clash before gunpowder; hooves lead a mounted charge | 1 hooves, 2 clashes a turn |
| Death cry | A pre-gunpowder unit falls | 2 a turn |
| Soldier falls | A soldier of the gunpowder age or later falls (a second set of cries). A destroyed machine (tank, artillery, aircraft, drone) sounds the explosion instead; a Settler is silent | 2 a turn |
| Gunshot | A melee of rifle-armed units meets (the Industrial era or later) | 2 a turn |
| Musket | A musket volley leaves, or a melee of musket-armed units meets (the Renaissance) | 2 a turn |
| Drone | A combat drone flies in | 1 a turn |
| Cannon | A cannon fires | 2 a turn |
| Shell fire, explosion | Artillery or a tank gun fires, and its shell lands; a bomber's bombs land | 1 firing, 2 explosions a turn |
| Aircraft, jet | An aircraft's run, 1.5 s before its bombs are released: the propeller recording for the Biplane, Fighter and Bomber, the jet recording for the jets and stealth aircraft | 1 each a turn |
| Collapse | A city is razed | every one |
| Land and sea loop (birds, wind, cold wind, waves) | The land or sea under the middle of the map view, read every 1.5 s; two readings must agree | one loop, on the Effects bus at half level |

At most 10 battle sounds a turn, chosen by consequence in the order collapse, death, soldier falls, explosion, clash, gunshot, cannon, musket, shell fire, aircraft, jet, drone, stone hit, arrow hit, bow, throw, hooves. The same sound inside 160 ms is one sound. Battle sound follows the map-animation setting. The launch of a shot, an aircraft's engine and a Fighter's guns are heard only when the player can tell what fires; the sound of a hit plays either way (#4592).

Music follows the listener's era as well as its people: tracks marked `eras` in the manifest play only then (the 0 A.D. music in eras 1 to 3, the FreeCol and Unknown Horizons music in eras 4 and 5, the Musopen and Peabody orchestral recordings in eras 6 and 7, the Warzone 2100 music in eras 8 and 9), except a people's opening track, which stays in rotation all game. A new era never cuts the track that is playing.

The land and sea loop is one hook, `map/useLandSound.ts`. Battle sound is scheduled by the map against its battle animation clock (`playBattleSounds(battleSoundCues(plan, view), elapsed)`).
