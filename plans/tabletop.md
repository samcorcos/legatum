# Tabletop: the plan for the 3D map

Refs #2353. Decision: `docs/design/decisions/2026-12/24-3d-map-is-a-tabletop.md`. 3D is the default since 2026-12-28 (`docs/design/decisions/2026-12/28-3d-is-the-default-map.md`). How to build
and test the 3D map: `map-surface.md`.

## One view, owned by the renderer

`crates/render` owns the camera: aim, zoom, lean, turn and field of view. It gives the matrix, turns a point on the board into a
point on the screen, and turns a point on the screen into a hex by following the line of sight to the ground. The browser
asks it and has no sum of its own. The page's present flat view is the 2D map's and stays there.

| What | How it is drawn |
| --- | --- |
| Ground, water, fog, fields, trees, mountains | Renderer. Ground that seldom changes is painted once into stored pages |
| Flat marks: borders, roads, movement range, selection, routes, target rings | Step 1 lays the page's own drawing on the ground as one picture. The renderer draws them itself later, where they need to be sharper |
| Towns, units, land works, camps, wonders | Solid models on the board |
| Names, badges, bars, icons and fight numbers | The page, placed through the renderer's view. Always upright and readable |

## Steps. Each one can be played

1. **First playable.** An ordinary game on the new board: the view leans and turns, marks lie on the ground, clicks pick the
   right hex, orders and End Turn work. Everything 2D shows appears, if need be as a stand-in carrying its 2D badge or icon, so a
   Settler never looks like a Warrior. Fog, city banners, health, hover cards, forecasts, lenses, moving to the next unit, the
   minimap (north up, with the view's outline and heading) and turn playback work. The user plays it.
2. **Everything recognisable.** Each unit class, town age and land work has its own solid shape, however plain.
3. **Quality in play order.** Ancient units and towns first, because every game starts there.
4. **Motion.** March and strike for each unit class.
5. **A whole game to victory** on this board, checked against 2D for the same hexes, picks and targets. Timing matrix, both
   browsers, reviews. An advisor lesson and a Guide entry teach leaning, turning and resetting. Then the Settings switch, once the
   user says yes.

Art first went only as far as the pieces a new game opens with and one solid model per unit class, so that the user could play step 1
and judge the normal view, the unit size and the controls. The full set of looks is built and lands with these packs.

## Controls

- Plain drag, wheel, pinch and the keys work as now, relative to the screen.
- Option-drag leans and turns. A press with Option held never selects, routes or orders: it is checked before anything else.
  Right-drag and Control-drag are not used, because a right press already orders a move.
- Visible buttons lean, turn and reset. Lean runs from straight down to 20 degrees above the horizon.

## Never hidden

- A unit's badge (class, owner, health), city banners, selection, movement range, routes, target rings and borders always show. A
  mark behind something solid shows through it as an outline.
- A piece or town standing in front of the hovered hex, the selected unit or a target fades.
- A garrison and a civilian with a soldier on one hex each keep their own badge, and each can be picked. Aircraft stay in their
  city; the selected one also stands over it with its own badge.
- The owner's colour never rests on the ring under a unit alone, which is thin from a low angle: the badge shows it too.

## Pass marks

- 2880 x 1800, opening to dense late game: 95 of 100 frames within 17 ms, 99 within 20, over three quiet 60-second runs. No
  hitch in fast panning, zooming, leaning or turning.
- The same point on the board gives the same hex, pick and target in both maps.
- In the normal view the player can find everything 2D shows. Turning is never needed to learn something.
- Both maps are built from the same seat view. No land shape, shore, shadow, tree, peak or mark depends on anything that seat has
  not seen. Unexplored land and all past the map's edge lie under one fog of war, with a soft edge (`docs/design/decisions/2026-12/27-3d-fog-of-war.md`), and remembered land looks plainly different from land in sight. Shores and edges beside
  unexplored hexes have their own test.

## The packs of solid models

The packs are in `assets/tabletop/`, and only a build with 3D copies them into the site. `app/src/assets/PROVENANCE.md` says how each
was made, and which script made it where that script is here. `tools/art/tabletop/natural_wonders.py` builds a natural wonder anew
inside the finished pack, and `works.py` beside it builds the whole pack of land works.
Its `SIZE` brings them to the scale of the towns' houses. Since #5051 the buildings, animals and carts of a plain Farm, Pasture, Mine and Quarry
are 1.5 times that (`larger`, `laid` in `kit.py`), and the last three have their own ground over the hex (`floors` in the manifest). The
board itself puts a Pasture's fence and herd round its byre (`Feet::fence`, `Feet::herd`). A work whose name ends in `-close` is the compact layout for a hex where
roads and rivers leave no room for all of it (`Feet::place` in `crates/render/src/board/works.rs`). What shows until a pack has loaded: `plans/map-surface.md`, "Reproduce locally".

Some units have their own figure in 2D but stand as the common one in 3D, with their badge to tell them apart
(`crates/render/src/board/cast.rs::piece`): the Russian Cossack (as the Cavalry), and the barbarian Scout, Pikeman,
Crossbowman, Arquebusier, Musketman, Rifleman, Trench Infantry, Infantry, Mechanised Infantry, Field Cannon, Howitzer, Artillery and
Rocket Artillery.

## Standing movement on the 3D map

The page gives the tabletop one clock in seconds. Zero means hold still. Map animations Off and reduced motion stop it,
and the page skips hidden time. A visible effect in `Board::crowd` reads `self.drawn` (in a shader, `board.seconds`) and
sets `self.ambient` when it needs another frame. The board clears that request before each draw. Check the camera and
the seat's current sight. Something drawn only for the sun or remembered from a previous turn cannot keep it running.
The page combines those requests with water on its existing slow idle tick.

No unit stands on a stone (#4521). The packs still hold one, and the renderer leaves it out as it loads them, lowers the figure onto
the land and draws a ring of light round it in its owner's colour (`rings.rs`).

A person without a standing clip breathes, each at a slightly different rate. The renderer makes two variations of the standing
pose when the pack loads. Both leave the legs untouched. Guns, vehicles and the rigid chariot stay still.

Aircraft and drones hover over their rings and lean a little, each in its own time (`flight.rs`). Their packs hold only a base and a body, so
the renderer finds the blades by their place when a pack arrives, gives each propeller and each drone of the swarm a bone, and
adds a standing clip after the pack's own poses. Turning blades would jump about on the slow clock. So while they turn they are
drawn into the hub, and a soft disc (`flight.wgsl`) shows instead, just as much of it as is missing of the blades. The blades
come back as the aircraft falls, and on a stopped clock. A pack rebuilt with its blades elsewhere needs its hubs moved in
`flight::FLEET`, and the tests there say so. Zoomed out below 0.6 device pixels to a map unit an aircraft asks for no frames.

Nearly every person has a standing clip of their own (#3404), which replaces the breath and never adds to it. The Barbarian
Spearman still breathes. `tools/art/tabletop/idle.py` writes it into a pack from the pack's own joints and a CC0 idle; run it again after
rebuilding one. The War Elephant and the horses with their riders have clips from the same script, with formulas of our own for the
animals: ears, trunk, neck, head and tail move, and legs, barrel and stone never do. Without a march, the War Elephant goes on
standing as it glides along. A clip named `idle` must loop, hold 3 to 255 rows and be the last in `poses.f32`, where the shader looks
for it. The renderer refuses a pack in which two clips share a row. With either kind, a march (`march::step`) and a
strike (`idle::kept`) blend with the standing pose at both ends, and a fall (`idle::kept`) only at its start.
Each unit has its own constant offset in its march (`march::apart`), so units that move together are out of step.

A builder that rolls a forearm or a hand for each row alone can turn it over between two rows. `tools/art/tabletop/roll.py`
spreads such turns out in a finished pack (#3551); run it before `idle.py`. `app/src/map/tableStrike.test.ts` refuses a pack in which
the body still snaps.

A wonder's falling water runs down its model, and its spray (`spray.rs`) hangs over the foot of the falls; both go by the same
clock, and only where the seat sees the hex now. Far off neither can be seen to move, so neither asks for frames.

From close by a town is drawn from a second, finer pack (`close.rs`, #4454): `town-ancient-close` so far. It has a model of the same name,
outline and height for every lot, dressings that stick out of it (`lot+a` to `lot+d`), the pieces of the Walls, and a list `fill` of what stands
in the gaps (`plan/fill.rs`). Above 1.6 page pixels to a unit it grows out of the lighter town, which stays drawn until nothing of it shows: `out_of_light.py` works out where each
corner starts, and `close.rs` over which zoom each piece grows. `tools/art/tabletop/cities/ancient_close.py` makes it. **For another
age**, write such a module, add it to `AGES` and, with the pack it grows out of, to `LIGHT` in `build.py`, and to `close::TOWNS`. The
build refuses a house with another outline or height than its lighter copy, and the board refuses a pack that lacks a house, `wall`,
`gate` or `fill` (`close::check`). Its houses, temple and Walls must have
the colours of the lighter ones, which a test in `close.rs` compares for every pack in `TOWNS` (#5104). On the page a town that comes near is laid out a step a frame, and shows once it is whole (`Board::spread`); one that changes in view keeps its old houses until the dust hides them, and is then laid out at once.

How near a town counts as is `close::nearness`: never more than the zoom in the middle of the view, so a view that leans at play zoom
shows nothing of it. The ground between the houses goes by the same number (`lived_in` in `ground.wgsl`). That look is laid on in every
frame and never kept in the ground's pages: a page is painted once for a whole range of zooms, so the change would come at one blow.

An Ancient town without Walls is a village (`plan/village.rs`, #4781): a few paths worn into the grass, houses along them, gardens, and one
path that leads out of the hex. The path stays when a road comes. Ancient houses, large Classical city houses and Medieval houses use 1.5 times the original scale
(`towns::houses`), and there are fewer of them (`HOMES`, by the town's people). `Layout` holds every place there is on a hex, in one fixed
order, worked out once from the land alone. People, roads, sides that are shut and Walls only choose from it (`Layout::show`), so a town
that grows only adds to what stands, and the board keeps the layout (`Board::layouts`) until the shore by it changes. The temple, the hall
and the palace keep up to three places, for different roads. In a few towns none of them is free, and the building is left out. When Walls
go up, the houses they leave out are gone, and so are those in the way of a great building that has to move in. Others fill the gaps, and no
grass is left between them. Of 768 layouts tested, 70 then have fewer houses than before, by 7 at most, and 69 of those have two or more
roads. `walls_go_up_round_the_houses_that_stand` checks that each ordinary house that goes stood outside the Walls or on a great building's
ground. The hall and the temple may move for the same reasons, and the temple also to leave room for the garrison. In 18 layouts, on two
hexes, the palace is left out, because a road runs through every place it has inside the Walls. A first layout takes longer than the rest, so
`Board::get_ready` lays out at most one early town a step. The page takes as many steps as fit in its time for a turn, and can then give
control back to the browser. It draws the map again once all of them are done.
No house moves for the ground that people have worn bare (`plan/worn.rs`): it is laid last, as the shortest way through no house from the
temple to a path of the town, and from the gate when no road comes in by it. Pens, plots and trees then stand on what is still empty inside
the Walls. `EARLY` tells ground.wgsl to paint such paths as warm, dry earth with a firm edge, which no town of another age has. To look at plans without a graphics chip, draw the places that `village::plan` returns.

For Medieval towns, `plan/streets.rs` paves the main street from the gate and a market at the original chapel plot.
On 18 of 60 tiles checked with an east–west road, cottages separated the two paved areas. The last channel of the
yard map gives signed distance to the paving edge. The `COBBLES` bit tells `ground.wgsl` to use that edge to stop the country road
at the gate. In an open town, the paving breaks up where it meets the road. The ground page and close view share the outline.
A new road updates the yard even if all the houses stay in place.

A unit can have a finer copy (`close_units.rs`, #4543): a pack `unit-<name>-close` with a mesh, a skin and paint, and no poses, because it
bends by those of `unit-<name>`. It grows out of the lighter copy with the zoom, and never cuts over (`growing` in `models.wgsl`): each corner
also has a start on the coarser copy, which `grow.py` works out as the pack is written. **To add one,** write
it with `pack.py` and `poses_of`, check it with `tools/art/tabletop/close_check.py`, and add the piece to `close_units::PIECES`.

Units and towns share what brings their finer packs and takes them away (`CloseUnits` in `close_units.rs`). `packs_close` names a pack once a view that
is already drawn comes near something that has it. All together may take 128 MB of graphics memory, and one of them 32 MB. A pack is let go of after
30 seconds in which nothing near had it, and with a town's pack go the towns laid out from it. Their shaders are made after the first picture, one a frame
(`warm_close`), and until then the lighter copies stay. Both grow by the same shaders: `growing_still` for a town, `growing` for a unit. On Low
(`Board::shows_close`) no finer pack is fetched or drawn, and those that are here go.

Every town flies one or two pennants in its owner's colour (`flags.rs`, #3646), which the page sends with each town in
`update_cities`. They stream with the wind that sways the woods (`wind.wgsl`). `ROOFS` names the places a pole can stand on
each kind of town: picked by eye in the older ones, because the highest thing on a lot is often a tree or the cross of a church. **A new town pack, or
new houses in an old one, needs its row there**; a test fails for an open town without a clear roof. They are larger
than the towns' scale on purpose (`28-3d-pennants-are-larger-than-life.md`), and grow farther off: at normal zoom the cloth is 20 page
pixels long. A pole goes to the back of its town only when no other place is clear, because the name plate hangs there.

A boat rides the swell (`afloat.rs`): it tips and lifts in the beat and the way of the surf, less beside a town, and
rolls a little in its own time. Where its hull meets the water lies a thin broken line of foam (`afloat.wgsl`), which a still map
shows too. It lies level under way and as it goes down, and rides on through a shot. The page isn't told, so its badge stays put.

Going aboard or ashore, the figure and the boat are both on the map for a moment (#4464, `31-3d-boarding-at-the-waterline.md`). The
boat waits just off the beach, and one fades into the other past the water's edge. Where each is follows only from how far the unit has gone.

The water at a finished built wonder stirs too (#3652): the Marib Dam, Grand Canal, Suez Canal, Venetian Arsenal,
Bletchley Park, Great Library and Kennedy Space Center. `tools/art/tabletop/landmark_water.py` marks it in the packs, with
the way it runs; run it again after rebuilding one. `stirred` in `models.wgsl` moves light over the wonder's own paint, so
on a stopped clock the picture is the paint alone. The canal's barges and the Arsenal's galley are parts that move, like
those of a Quarry. A building site, a wonder that is only remembered, and one on land the seat does not know hold still.

A small fire burns in the hearth of a Barbarian Camp (`crates/render/src/board/campfire.rs`, `campfire.wgsl`), only where the seat sees
the camp now. The renderer draws the flames and their light on the ground, and `models.wgsl` puts the same wavering light on the camp. It asks
for 8 Hz, fades out where a map unit is under 0.7 to 0.4 of the page's pixels, and then asks for nothing. It never smokes.

Visible water keeps the shared 8 Hz cadence. On a dry board, a breathing figure requests only 4 Hz on that
same clock. A page without a visible effect can rest.

One wind blows over the board, the way the sea's swell runs. Trees, hedges and tufts of grass bend with it, and their shadows
with them (`wind.rs` says how far, `wind.wgsl` when). A plant asks for 8 Hz while it is in view, in sight and large enough for
its top to move about half a device pixel. Anything else the wind carries should drift the same way.
The same gusts pass over ripe crops as light alone (`crops.wgsl`), in streaks. The page's painter knows each plot, so it paints a mask
beside the paint that tells how much of a gust each place shows (`crops.rs`, half a page's size, about 13 MB). A frame reads it only on a
farm in sight that a gust is passing. The light is neutral and brings no colour. Green crops show it less. Ploughed plots, banks and
ditches, roads, yards, water and the land beside it, burnt farms and remembered land do not show it at all. A farm in
sight and in view asks for the same 8 Hz where a map unit is more than 0.65 of a device pixel. Farther out the gust has faded and asks for none.

Land just found comes out of the fog of war in under a second (`unveil.rs`). Each new hex counts as partly unknown for a
moment, so the fog's own soft edge draws back over it. The board asks for full frames meanwhile (`Board::painting`), and for
none afterwards.

Every improvement but the plain Farm has parts that move while it is in sight and not pillaged: a hoist, an ore cart, a nodding pump, cattle that look up. The works'
pack lists their poses over one round of 24 seconds, and a corner names its part. `works::moved` picks the poses for a tile, and asks for
8 Hz while a map unit is at least a device pixel.

## What is new comes in a puff of dust

A new land improvement, a founded or grown town, a wonder and each stage of its building appear behind a puff of dust
(`crates/render/src/board/settling.rs` says when, `dust.rs` where each part of the dust is, and `spray.wgsl` draws it). Nothing
slides, grows or is ever half out of the ground (decision `2026-12/31-3d-buildings-come-in-a-puff-of-dust.md`). The dust hides the
place after 0.14 seconds and is gone after 1.2. Until it hides the place, what stood there before still shows: a wonder's last
stage, another kind of work, or the whole old town with its pennants (`Models::set_aside`). A town that grows has dust all over,
since in the later ages its old houses make room for the new ones. New Walls on their own have none: the page runs its light along them. Ancient and Medieval
towns also have dust then, because the ring can displace houses. The dust
also takes the contact shade off what it hides, or the edges of a building would show on top of it.
In a Medieval town, the old streets and gardens stay visible with the old buildings until the dust hides them.
They then change together to show the latest town. Without dust they change immediately. A farm's fields and the
streets of towns in other ages still change at once.
Fishing boats and other works at sea raise none. An upgraded improvement
changes at once: the seat is told of its own upgrades alone, so one shows or goes as well when a city changes hands. A camp, a
ruin and a Royal Tomb also stand there at once: their rows don't tell a tomb that moves from a new one, and the page does not
hold a tomb back until the turn's production. Several things in one frame set off up to 0.15 seconds apart.

The renderer decides what is new: the row has changed, and the hex was in sight on the last frame and still is. So there is no
dust in a game that opens, on land that comes back into sight, for another player, or as the view moves. What goes out of
sight in its dust has none when it comes back. A new wonder or town may need a pack that is still loading: it has its dust if
the pack comes within 2 seconds, and otherwise simply stands there when it comes. A town already standing keeps its old buildings
while the next era loads, even in fog. Its dust starts when the pack arrives, however late, if the town is in sight
on that frame and was in sight on the last one. Dust ends with what it was for: once that
is gone, is something else, or lies hidden under a tomb or a wonder's site, there is none for it. A new age counts only
where it changes the look of a town (`towns::look`): one that brings no new house starts no dust and ends none. The page keeps
the turn's order by sending each change at its own moment (`playedBoard.ts`). It calls `look_away` when it goes back to an
earlier turn. While dust is in view, `Board::rising` asks for the next frame at once. On a stopped clock there is none.

## Walking on the 3D map

A foot soldier normally takes two passing steps per hex. Each foot swings twice per round of the arms
(`twice` on both feet, `gait.cycles` 0.5). Run `tools/art/tabletop/steps.py` after building the pack and its
idle poses. The Settler takes two shorter steps in a full round per hex (`gait.cycles` 1, `walk.py`).
A horse also goes through a full round.

An ordinary march row (clip 1) carries progress and total distance in hexes, plus the distance the wheels
have rolled. A wait splits the last hex into two parts so a foot lands at the edge. A soldier waiting for
someone else's kill takes two steps on each half. Three other row numbers use the same march animation.

- Clip 6 counts single steps after a win. The renderer halves the count for a pack with `twice`. With
  time for a full advance, the winner takes two steps onto the empty hex and one more as he turns back.
- Clip 7 closes a soldier's stride when a blow interrupts the march. The wheel travel slot carries the
  milliseconds left before the blow. Over the last 210 ms the legs ease back to the standing pose.
- A march number below zero (-1, -6 or -7) is the same march, fading: the fade slot then says how much is gone. A unit going
  aboard or ashore sends it, with a second row for its boat (`shoreOf` in `unitPoses.ts`).

The page keeps its usual move and combat times. Legs follow the steps across bends, while the ring eases
along the path. At either end the figure blends with its current standing pose.
The gun crew steps independently of the wheels. See #3390 and the 27 December note on the tabletop march.

## Caravans

Loaded caravans go along the roads where the seat's own goods travel (#3389). The core says which way and how much
(`crates/core/src/caravans.rs`, `PlayerView::caravans`), for the picture alone: Food is pooled, so it picks the nearest
giver for each city that gains, and a deal between empires runs between their nearest connected cities (for Food, on the network the forecast uses). The page sends
the routes after the roads they follow (`caravanPacket`), and `leaks` checks them.

`crates/render/src/board/caravans.rs` keeps everyone on the road from frame to frame. Ten Food send one every 12 seconds and
thirty send three times as many; 1 to 3 Food, which is what most cities send, all send one every 30 seconds, or nobody would notice them. The most on the whole map is about 90, and the
sending aims to take no stretch of road or town gate more than four fifths of the time. With more goods than that every road
sends fewer by the same share, so these times are the shortest. Nobody waits on the road, so nobody can jam: all go at a
steady pace, and one sets off only at a moment when its whole way will be clear of everyone already on the road or booked to
leave who goes the same way (`compare`, `clear`). A road between busy ones may so send fewer than its share. They keep to the
right, make way for one coming towards them and bear out round a piece. They follow the course the ground paints (`bridges::course`). They are drawn only on hexes in sight, and not on a
natural wonder, whose road has a course of its own. While one is in view it asks for 12 frames a second, and while a
road with goods is in view with nobody on it, for 3, so that the next one sets off. A closed road with nobody left on it asks for none.

Each has one size, which never changes (`caravans::size`). It leaves and enters a town through a covered gateway (#4440), one on each side of
the town that goods use. `Caravans::lay` finds the place: past the last house beside the road, in the wall of a walled town, and
before a bridge or on its foot (`Plan::edge`). A house it would touch makes way (`plan::under_gateway`). In a town and its gateway nobody shows: the part still inside is cut off (`CUT` in `models.wgsl`). A gateway takes one at a time, so
`compare` also keeps two that go opposite ways apart there. At the edge of the land in sight, and on a natural wonder, one fades instead.
`tools/art/caravans/gates.py` makes the four gateways (`assets/tabletop/caravan-gates`): mud, stone, brick and concrete, by the town's age.

One pack holds the four models (`assets/tabletop/caravans`): the packhorse to the Medieval era, the wagon to the Industrial era,
the lorry through the World War era and the semi after it. `tools/art/caravans/tabletop.py` builds it with Blender. The two horses walk with
the legs of the Horseman's march, at the stride their speed asks for.

A scholar with a donkey cart comes along the same roads from each empire that makes the seat's current research cheaper (#4757,
`caravans::scholars`, `PlayerView::scholars`): by a road chosen only from what the seat knows, from the capital or else the
nearest known city on an open road, and shown only on land in sight. `caravanPacket` sends him in the same rows,
with his empire's colour in `scholar`, while that empire's goods still go by horse (until the Machine Age). He goes at 3 units a second to the horses' 3.5, and an
empire never has two out. One on his way moves to the new route where that still has the hex he is on, or is gone. His pack is `assets/tabletop/scholars` (`tools/art/caravans/scholar.py`), wanted only while there is one. Four strides of
the donkey turn the wheels exactly twice, so they don't slip. The cloth on the cart takes the owner's colour as a unit's paint does. The words
on the tile card come from `app/src/scholars.ts`.

Nobody goes to or from a place that is fought over or besieged (#4465). The page works out which hexes those are from the seat's own view
and events (`app/src/map/shutRoads.ts`) and sends them with the routes. Nobody sets off on a road through one. Whoever is on the way
there ends its trip in the nearest open town on its road. If that is behind, it turns round in a loop where there is room
(`Caravans::turn_back`) and drives back on a road of its own (`Way::back`). Those on a road that goods no longer take finish their trip. Decision: `docs/design/decisions/2026-12/31-3d-caravans-keep-away-from-fights.md`.

A scholar turns back from a town under attack by the same code. He is gone at once only when his empire's road closes.

## Fish

A small school swims just below the surface of each Fish hex in sight (`crates/render/src/board/fish.rs`, `fish.wgsl`). The
renderer draws the fish itself, so there is no pack. The page sends the tiles where the seat sees Fish now, and the board
checks its sight again: remembered water has none. The school goes round open water in its own hex:
`Haunt::find` tries the whole bodies of the outermost fish and the ripple all the way round, against the hex's edge, the shore,
the Fishing Boats and the pens of Aquaculture. That search is kept for each hex, and done again only when its ground,
its work or the seat's sight of it changes. A ship on the hex hides the fish under it. Now and then a faint ring spreads from
one of the fish. There is no jump: it would last about five frames of the slow clock. On a stopped clock the fish are there and
hold still. Far off they fade away as they get shorter than about three of the page's pixels (not the screen's, so that a plain
screen and a sharp one show the same). While any show, `Board::ambient` asks for 8 Hz, also where the flat map is too far
out to count its water. Once they are gone they ask for no frame. Beside
unknown land they go into the fog of war with the water.
