<p align="center">
  <img src="docs/media/banner.jpg" alt="Legatum. Empires rise and fall. Some are remembered. A painted river valley at dawn." width="100%">
</p>

<h3 align="center">A historical 4X on a hex map, built for fans of turn-based strategy and empire builders.</h3>

<p align="center">
  Real peoples, from Switzerland to the Aztecs. Play solo against one to seven AI empires, or with a friend on one team against six.<br>
  Everyone plans at once, the race to victory is always visible, and the AI gets no bonuses at any level.
</p>

<p align="center"><b><a href="https://playlegatum.com">Play free in your browser at playlegatum.com</a></b></p>

<p align="center">
  <a href="https://playlegatum.com/media/legatum-teaser.mp4">
    <img src="docs/media/teaser-poster.jpg" alt="Play the Legatum teaser: armies clash on a border, the map pulls back over eight empires, a new game's first turns, an empire growing, a new era, a battle forecast and the public score ledger." width="880">
  </a>
  <br>
  <sub>Click to watch the 40-second teaser, recorded from the running game. Sound on.</sub>
</p>
<!-- teaser-player -->

<p align="center">
  <a href="#why-its-different">Why it's different</a> ·
  <a href="#see-it">See it</a> ·
  <a href="#what-is-in-the-game">What is in the game</a> ·
  <a href="#play-it">Play it</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#determinism-and-simulation">Determinism and simulation</a> ·
  <a href="#how-it-was-made">How it was made</a> ·
  <a href="#roadmap">Roadmap</a> ·
  <a href="#contributing">Contributing</a>
</p>

---

Legatum is an original turn-based 4X strategy game built for players who enjoy hex-based empire builders—whether sprawling historical 4X games (*Old World*, *Humankind*, *Civilization*), streamlined tactical 4X (*Polytopia*), or public victory-point board games (*Twilight Imperium*)—while standing on its own rules. You found cities, research through nine eras, raise armies, make and break alliances, and race your rivals for victory points. A full game takes three to six hours.

It is source-available (free for personal and non-commercial use) and in active development. It runs in the browser on a laptop or desktop, solo or online with friends. There is no stable release yet; see [Status](#status).

## Why it's different

These are the design rules the project holds itself to. Where the game falls short of one, that is a bug.

- **Familiar on purpose.** If you have played turn-based 4X strategy games, you already know the basics: found cities, pick research, queue production, fight on hexes. Where Legatum differs—simultaneous turns, a public victory-point race, and an AI with zero bonuses—the change is deliberate.
- **Nobody waits.** Turns are simultaneous. Every empire, human or AI, plans at the same time, and the engine resolves all the orders together in fixed stages.
- **No hidden maths.** Yields, costs and combat strengths open into a breakdown. Attacks, advances and Peace offers show a forecast before you commit.
- **The race is always visible.** Victory points (VP) are public from turn one. Every empire's missions and the rival capitals it holds are on one screen. A team that holds its target for ten turns wins, so a leader is on a clock everyone can see.
- **Thirteen peoples, each with its own history to play.** Switzerland, India, Byzantium, Germany, the Celts, the Mongols, Sparta, Athens, the Aztecs, Egypt, Rome, Russia and the Inca each have a signature strength, a drawback that pays for it and a tree of 16 missions drawn from its real history. <!-- peoples-count -->
- **An AI that plays by your rules.** Easy, Normal and Hard get no extra yields, no cheaper costs, no stronger units and no extra sight. Each AI empire plans from the same fogged view a player in its seat would have. A harder level decides better. The exact scope is under [What the AI can see and do](#what-the-ai-can-see-and-do).
- **Strategy with a counter.** Rushing, expanding wide, expanding behind strong defences, building an economy and playing diplomatically are each designed to have an answer, so the best plan depends on your people, the map and your neighbours. Expansion, by settling or by conquest, is the core loop. Staying small is deliberately weak.
- **Close to the end.** A leader can pull ahead, but tech diffusion can cut a technology's cost by up to 55% when other empires know it, a public warning names whoever is closest to winning, and the Hard AI will go to war to contain them.
- **The next action is obvious.** The aim is one clear primary button on each screen and a reason on anything you cannot do.

## See it

These clips and pictures are recorded from the running game.

<p align="center">
  <img src="docs/media/loop-opening.webp" alt="A new game: the capital trains a Scout, the first units explore, and the map opens up over nine turns." width="880">
  <br><sub>Your capital is already standing on turn 1. Send your units exploring and the map opens up, with discoveries along the way.</sub>
</p>

<p align="center">
  <img src="docs/media/loop-war.webp" alt="A turn resolves on a border at turn 203: riflemen and archers attack, smoke rises, and three units are destroyed." width="880">
  <br><sub><b>Every order resolves at once.</b> Ranged fire, then movement and melee, for every empire together. Before you commit, a forecast card shows both strengths and the exact damage each side takes.</sub>
</p>

<p align="center">
  <img src="docs/media/loop-late-map.webp" alt="A turn-203 map of eight empires, zoomed out and back in." width="880">
  <br><sub><b>A map at turn 203.</b> Eight empires, roads, borders and a city under attack.</sub>
</p>

<p align="center">
  <img src="docs/media/loop-era.webp" alt="A new era fills the screen: the Industrial Era, with its new units and buildings, then the two missions its Age opens." width="880">
  <br><sub>A new era takes over the screen: what it brings, how your cities change, and the two missions it opens.</sub>
</p>

<table align="center">
  <tr>
    <td width="50%"><img src="docs/media/loop-race.webp" alt="The strip of leaders on the map opens into the Score ledger: every empire’s missions and rival capitals, and its victory points." width="100%"></td>
    <td width="50%"><img src="docs/media/loop-research.webp" alt="The research tree in the Machine Age: each technology with what it unlocks, and a panel with what you gain." width="100%"></td>
  </tr>
  <tr>
    <td valign="top"><sub><b>The race is always visible.</b> Every empire’s score is on the map, and one ledger shows where each point came from.</sub></td>
    <td valign="top"><sub>The research tree shows what every technology unlocks, and the side panel says what you gain.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/media/loop-diplomacy.webp" alt="Diplomacy: India declined an Alliance offer, with its reason and a table of what counted for and against it." width="100%"></td>
    <td width="50%"><img src="docs/media/loop-factions.webp" alt="The faction picker: the peoples, each with a sheet of strengths and the price that pays for them." width="100%"></td>
  </tr>
  <tr>
    <td valign="top"><sub><b>Diplomacy shows its reasoning.</b> When an empire refuses an Alliance, you can see what counted for and against it.</sub></td>
    <td valign="top"><sub><b>Choosing a people.</b> Every strength is paired with the price that pays for it.</sub></td>
  </tr>
</table>

## What is in the game

- **A hex map.** Fog of war, terrain, resources, improvements you build from a city's production list, roads, eight natural wonders (real ones, such as Mount Fuji and Victoria Falls), barbarian camps and ruins.
- **Nine eras, 54 Industry technologies.** Research can run ahead: a technology needs its own prerequisites and every technology from before the previous era. Ancient and Classical units need no resources. From the Medieval era on, almost every new combat unit needs Steel, Munitions, Machines or Microchips (Pikemen need none). Early Siege equipment uses Steel. Your cities make these from Iron, Niter, Coal, Oil and Silicon. The older tree, kept for comparison simulations, has 51 technologies. <!-- eras-count -->
- **Three land unit classes and aircraft, no navy.** There are no ships: with Sailing, land units can cross coastal water, where they fight without terrain or fortification bonuses. Until the World War era the melee line beats mounted units and mounted units beat ranged units, each by a bonus the forecast shows. Aircraft arrive with Flight in the Machine Age.
- **Diplomacy with Peace, Alliance, Open Borders and War.** Trade Gold, Food and strategic resources by road. Goods can cross peaceful borders even when your units cannot. Allies defend each other and choose whether to join an attack, a call to arms is one decision card, and a public warning shows when rivals line up against a leader.
- **Asymmetric peoples.** Each has its own rules, units or buildings, and a drawback that pays for them.
- **A public victory race.** A team wins by holding its VP target for ten turns: 10 VP for one empire, 20 for a team of two. VP come from missions, 1 VP each: every people has two for each Age from the Classical to the Future, and the later ones count only while you hold their city. A rival's original capital is also worth 1 VP while you hold it. A team also wins when it is the only one still holding an original capital of its own.
- **Solo or together.** Single Player is you against one to seven AI empires (five by default). Multiplayer is online: Host Game lists your game for others and Join Game shows publicly listed hosted games, including full and locked games. Every seat starts on its own team; give two seats the same team number to play together against the AI empires.
- **Art and sound.** The painted art is AI-generated (see [How it was made](#how-it-was-made)). The music and sound effects are third-party works plus one original CC0 drone sound (`tools/audio/build_original_fx.py`): CC0 recordings by Kenney, Freesound contributors (`bruno.auzet`, `Blankened`, and others) and the Peabody Symphony Orchestra; Public Domain orchestral recordings from Musopen via Wikimedia Commons (Machine Age & World War eras); music, battle sounds and land sounds from 0 A.D. by Wildfire Games under CC BY-SA 3.0; later-era music from FreeCol (CC BY 4.0), Unknown Horizons and the Warzone 2100 soundtracks (CC BY-SA 3.0); music for the Aztecs by Alexandr Zhelanov under CC BY 3.0 and 4.0; and three Freesound recordings under CC BY 4.0 and 3.0. Zero GPL audio files are shipped. Credits are in the game.
- **A post-game report.** The victory race over time, empires over time, an event timeline and a statistics table.

## Play it

**[Play in your browser](https://playlegatum.com).** Nothing to install. Single player against the AI and online games work there. It is built for a laptop or desktop, has a phone layout, and is tested most in Chrome. The first load is about 7 MB. Your game is autosaved in that browser, and Menu → Save to file gives you a copy to keep. The game's record is also uploaded to the project, without player names; see [Privacy](#privacy).

### Build it from source

You need [rustup](https://rustup.rs/) (the checked-in toolchain file installs Rust 1.98.1, rustfmt, clippy and the WebAssembly target), [`wasm-pack`](https://wasm-bindgen.github.io/wasm-pack/installer/) 0.15.0, Node.js 22 (see `.nvmrc`), npm and Python 3 (the build and test scripts use it).

```sh
git clone https://github.com/samcorcos/legatum && cd legatum
nvm use                          # or install Node.js 22 by another method
scripts/build-wasm.sh            # builds the engine as WebAssembly into app/src/wasm-pkg
cd app && npm ci && npm run dev  # serves the game at http://localhost:5173; open that in your browser
```

The first engine build compiles the whole Rust engine with full optimisation and takes several minutes (often 5 to 15); later builds are much faster. `scripts/build-web.sh` builds the static site into `app/dist`, the same files Cloudflare Pages serves. `scripts/build-wasm.sh --dev` gives a slower-running engine sooner, for a quick look. If the build fails while downloading `wasm-opt`, run `LEGATUM_WASM_NO_OPT=1 scripts/build-wasm.sh` to skip that optimisation step.

### Online games

Online games need no server program. When a player picks Multiplayer, then Host Game, the game runs in that player's browser tab, in the same engine as single-player games. The tab lists the game on the Legatum relay, a small Cloudflare Worker (`infra/relay`) that only keeps the list of hosted games and passes messages between players. The game gets a name in the list (such as Golden Harbour 42), and the host can copy an invite link from the game room. Other players pick Join Game, or open the invite link, and join. The host's tab makes every decision, runs the AI empires and keeps the save. Everyone needs the same version of the game. Keep the host's tab open while you play: closing it ends the game for everyone unless the host saved it (Menu → Save to file, then Multiplayer, then Host a saved game to carry on; players join the newly hosted game from Join Game and take their former seats). Reloading it resumes the game, and a guest who reloads goes back to their seat. A host can lock a game with a private code, which players type once to take a seat, and can remove a player from a seat. A game holds up to 8 players. The contract is [plans/online-play.md](plans/online-play.md).

New to the game? How to Play in the app covers the rules, and [docs/rules/](docs/rules/) is the code-checked reference for how everything works.

## How it works

Legatum is one deterministic Rust engine, `legatum-core` (`crates/core`), with thin hosts around it, so there is only one copy of the rules:

- **The browser game** (`app/`) is a TypeScript interface with a 3D hex map and a 2D one, with the engine compiled to WebAssembly (`crates/wasm`) and running in the page.
- **Online games** run in the host player's tab, in that same engine; a small relay passes messages between players.
- **The simulation runner** (`legatum-sim`, `crates/sim`) plays AI-only games in parallel on every core.
- **The AI** (`crates/ai`) reads the same view a player in its seat would have and returns orders, like any other player.

A turn is a pure function: the state, every player's orders and a seed go in, the next state comes out. Every empire, human or AI, plans at the same time. When all are ready, the engine resolves the turn in fixed stages:

1. Surprise wars begin.
2. Ranged units fire.
3. Units move and fight in melee, in rounds.
4. Cities are founded.
5. Cities grow, and Gold, research and borders update.
6. Victory points are scored, and the next turn begins.

Nobody waits for a slow player, and any game can be replayed exactly.

### What the AI can see and do

The game offers three AI levels: Easy, Normal and Hard. For all three:

- **Same view.** An AI seat is given a `PlayerView`, the fogged view a player in that seat would see, and returns orders (`Brain` in `crates/ai/src/lib.rs`, `Session::ai_orders` in `crates/wasm/src/session.rs`). What it remembers about rivals is built from its own earlier views. Of an empire it has not met it knows what you would: its victory points, and not its people, Gold or army (`crates/core/src/view/unmet.rs`).
- **Same rules.** AI difficulty changes decisions only. Map setup gives rival human players extra room where possible. No level changes yields, costs, combat strength, starting units or sight.
- **The level changes decisions only** (`crates/ai/src/difficulty.rs`). Easy keeps smaller armies, attacks only with a big edge and lets about one planned order in five lapse. Hard keeps a bigger army, adds strategic plans (`crates/ai/src/plan.rs`), and runs a search stack that commits to a victory plan, searches joint army moves on contested fronts on the real engine, and scores positions with a fitted value function, all from the seat's own fogged view (`SearchConfig::live_hard` for live games and `SearchConfig::fast_hard` for headless sims in `crates/ai/src/search/mod.rs`).

Two research tools in this repository can read the full game state: a search diagnostic in the simulator, and the battle-study code that produces training data for future AIs. Each needs its own setup flag, which no player level sets. The simulator can also run Hard with a forward search that plays candidate plans on the real engine from the seat's own fogged view.

AI strength is measured. A change to the Hard AI merges only after it plays recorded human wins, checked into the repository, and is no worse than the current AI at stopping the human's early conquests and at keeping pace in the city race, with some of the games held back from tuning (see [the human gate](docs/sim-results/human-bench/README.md)). It is not yet as good as a strong human, which is why that work is first on the [Roadmap](#roadmap).

## Determinism and simulation

The engine uses integer maths only, seeded random streams for each purpose and no dependence on map iteration order, so the same state, orders and seed give the same result on every machine and in the browser.

- **Cross-target check.** In the last full cross-target run (2026-09-26, on an earlier rules version), 30 games (2,398 turns) were played natively in debug and release and in WebAssembly. Every recorded turn hash matched, including after saving and loading in the middle of a game. The report is [docs/sim-results/2026-09-26-cross-target-determinism.md](docs/sim-results/2026-09-26-cross-target-determinism.md), and `scripts/wasm-tape-check.mjs` re-runs the idea against fixed tapes.
- **Replays are exact.** Every game records its orders and a per-turn state hash. Pinned tapes in `crates/sim/tests/` fail when any rule change moves an outcome, and `tools/sim/repin.sh` makes an intended change explicit.
- **Fast enough to measure with.** In the 2026-10-24 performance pass, a late turn of an eight-empire game (End Turn plus the next view) took about 22 ms on one native thread, down from 40 ms. The method and history are in [docs/sim-results/perf/](docs/sim-results/perf/). Large batches run on rented many-core machines.
- **Balance and AI quality are numbers.** `legatum-sim` plays AI-only games in parallel and writes win rates, pacing and per-people results. Past reports are in [docs/sim-results/](docs/sim-results/). Positions in `scenarios/` measure the AI in short windows; war positions cut from recorded games can also be compared with the human result.

```sh
cargo run --release -p legatum-sim -- --games 20 --players 4 --map-size small --label smoke
```

The crate map, the turn pipeline and the determinism rules are in [ARCHITECTURE.md](ARCHITECTURE.md).

## How it was made

Legatum is built largely with AI coding agents (Claude, ChatGPT/Codex and Gemini), and all of its painted art and cinematics are AI-generated. Earlier painted sets come from OpenAI's image models through ChatGPT/Codex; newer map improvements, terrain/water/quarry pieces, barbarian raiders, spritesheet keyframes and the era, wonder and unit-introduction cinematics come from Google Gemini image and video models (Antigravity, Google Flow, Gemini Omni Flash and Veo). The icons and heraldry are SVG authored or generated by scripts in this repository. Every asset's origin is tracked in [app/src/assets/PROVENANCE.md](app/src/assets/PROVENANCE.md), and the working files are public so that other people can learn from them:

- [CLAUDE.md](CLAUDE.md) and [docs/ops/multi-agent.md](docs/ops/multi-agent.md) are the standing briefs the agents work under: the design pillars, multi-agent peer-review and peer-merge coordination, and the review gates.
- [.claude/skills/](.claude/skills/) holds what an agent loads before a task: the code-checked rules reference, and the design, faction, UI, art and workflow notes with the decisions behind them.
- [docs/learnings.md](docs/learnings.md) is a digest of the engineering log; the unedited log, with every bug cause, balance finding and dead end, is in [docs/learnings/](docs/learnings/).
- [docs/neural-tactical-ai.md](docs/neural-tactical-ai.md) documents our offline cloud-GPU experiments (not yet shipped in the browser AI): training a quantized MLP evaluator (`#1103`, Draft PR `#1120`) and an Entity-Attention tactical combat policy (`#1122`) against harvested gameplay positions and synthetic sieges, the reward-hacking traps we hit, and the target path to deterministic integer Rust/WASM.

[docs/README.md](docs/README.md) indexes the rest, including the simulation reports and playtest reviews.

## Status

Pre-release and moving fast. Rules, content and balance change often, and a save from an older rules version is never migrated: the hosted site opens it in the build that made it if that is still kept, or else in the newest kept build with the same rules, and refuses it with a clear message when there is neither. The web build is the only way to play. It is played through a short game in Chromium before every deploy; other browsers and the Rust crates on other systems should work but are not routinely tested.

## Privacy

The hosted game uploads ordinary play for AI measurement and bug reports.

- **What is sent:** the game's record: the setup, every turn's orders, the score each turn, how long turns took, and how smoothly the game ran each turn (frame times, input delay and how many units were on screen, with the size of the map canvas). Performance data includes how long loading took (the title screen, the game engine, the terrain art, making the map and drawing it the first time), the rendering mode, a CPU core-count range, rounded pixel density and viewport size, the kind of device in broad categories only (phone, tablet or computer; the operating system family such as iOS or Windows; the browser family such as Safari or Chrome; and whether it runs in a browser tab or the app), the browser's rounded memory figures where it offers them, whether a new local game began in the phone layout, and how many earlier visits on the same device closed before loading finished or showed the error screen. No browser version, device model or physical screen size is sent (only the rounded window and map canvas sizes above). Player names are replaced with "Player 1", "AI 2" and so on before anything leaves your browser, and the server refuses a record with any other name.
- In single-player games we also count clicks, taps and key presses per turn, including how many go to the map, city and unit panels and turn report. We count order changes, automated orders, city selections and End Turn prompts to see where play gets repetitive. These counts leave out which keys you pressed, what you typed and where you pointed.
- **Live game feedback:** off unless you turn it on, and in an online game only the host can. Your browser's speech service turns your voice into text. In Chrome that service is Google's, so the audio goes to Google. Legatum uploads only the text, with the turn and what you had selected. Voices near the microphone can be picked up too.
- **The iPhone app's own game screens** (the app's test switch, TestFlight builds) send the same record to the same server, with the same game key kept on the phone, but no performance data. Live game feedback there is off unless you turn it on, and uses Apple's speech recognizer (on the phone where it can; otherwise Apple's servers); only the text is kept, with the turn and what you had selected.
- **Going back a turn:** if you load an earlier turn, the record keeps only the turns you played, plus when you went back and from which turn to which.
- **What is not sent with game uploads:** no account, no email, no cookies and no tracking. Legatum keeps no request logs. To limit abuse, the upload server remembers a scrambled form of your internet address until the end of the day (UTC), which cannot be turned back into the address, and nothing else about you. Each game is sent with a random key made for that game alone, kept in your browser, so that nobody else can replace its record; the key is not shared between your games.
- **Optional accounts & cloud saves:** signing in is optional and only used to continue your games across devices. If you sign in, the accounts service (`infra/accounts`) stores your email address, hashed sign-in sessions, and up to 10 synced games privately. When you delete a synced game, it keeps that game's id for at least 90 days to stop another device uploading it back. The iPhone app's new game screens keep your sign-in in the iPhone's Keychain, on that phone only, until you sign out, delete your account or the session ends. Deleting the app does not remove it; after a reinstall the new screens clear it when they first start. Account data is never joined to the anonymous game uploads above, and you can permanently delete your account and all synced games at any time from **Account → Delete account**.
- **Who can read it:** the records are stored privately and only the maintainer can read them. They may be used to train and test the game's AI.
- **Sign-in emails and synced games:** [Resend](https://resend.com) delivers the sign-in code, so it receives your email address. Asking for a code stores your address, even if you never enter the code. A synced game is your full save, including any names you typed and any live feedback text. Names are replaced only in game uploads, not in synced games.
- **Questions to Claude:** only on the website, and off until you say yes. If you type a question in the command bar and agree to have Claude answer, your question and the chat so far go through our server to [Anthropic](https://www.anthropic.com), which makes Claude, with facts from your game that you can already see: your people, the turn, your technologies, and things such as your cities and what they build, units, Gold and VP. That includes your cities’ names. This covers solo and online games. In an online game, only your own questions are sent, with facts you can see yourself. Once you say no or turn this off, the chat so far and anything you ask while it is off are never sent, even if you turn it on later. Questions answered on your device before you have chosen are part of the chat if you then say yes. We don’t add any player’s name, your account or game id, but anything you type in the question is sent. Our server does not keep or log questions or answers; Anthropic handles them under its own [commercial terms](https://www.anthropic.com/legal/commercial-terms) and may keep them for a limited time. To limit use, the server counts questions against a scrambled form of your internet address for that day (UTC). It deletes the count when the next question from anyone arrives on a later day. The chat stays in the open page and is never saved. **Settings → Let Claude answer typed questions** turns this off. Choosing a question the bar suggests is answered on your device and sends nothing by itself; if you then type a follow-up for Claude, that question and answer go with it as part of the chat. The desktop app doesn’t offer this.
- **Send feedback:** what you write there is public. It becomes an issue on this repository that anyone can read, with the details the form shows you first: your people, the turn, the kind of game, the game's id (single player only), the version, and your browser, system and window size. We add no name, account or email. The game id lets the maintainer find that game's uploaded record. To limit abuse, the server counts submissions against a scrambled form of your internet address for that day (UTC).
- **Turning it off:** regular hosted games upload automatically. Builds from source, and the project’s own automated test sessions, upload nothing.

## Roadmap

Direction, in rough order of how soon it matters:

- **An AI that plays like a strong human.** The AI is being tuned against milestones recorded from human games, and it has not reached its targets yet. This comes before faction balance work, because balance numbers mean little while the AI is weak.
- **Faction balance.** The aim is that the best people's win rate is at most 1.5 times the worst's, checked on about 2,000 games plus held-out seeds. It is not met yet: the 2026-12-11 census of all thirteen peoples ([results](docs/sim-results/2026-12-11-census-thirteen-factions-rules136.md), 2,080 games) has India at 10.3% and the Inca at 4.9% of wins (214 wins to 102), a ratio of about 2.1. Among the other twelve peoples in that census, Rome is lowest at 6.2%, and India to Rome is 1.66 (214 to 129). Balance changes add drawbacks or deepen a weak identity; they do not flatten strengths.

## Contributing

Issues and pull requests are welcome from anyone. The maintainer decides what merges. [CONTRIBUTING.md](CONTRIBUTING.md) covers setup, the test commands and the rules the project holds to: one engine, determinism, pinned tapes, versioned saves and an AI with no bonuses. Please also read [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) and [SECURITY.md](SECURITY.md).

## Licence

Legatum's source code is source-available under the [PolyForm Noncommercial License 1.0.0](LICENSE): free for personal, educational, hobbyist, modding and non-commercial self-hosting use; commercial use requires a separate licence from Sam Corcos. All original artwork, cinematics, game writing and the Legatum name and branding are **All Rights Reserved** ([LICENSE-ART](LICENSE-ART), to the extent rights exist). Commits on `master` prior to the commit that first applies this licence remain available under their original MIT (code) and CC BY 4.0 (art) licences. The music and sound effects are third-party works (plus one original CC0 drone sound), spanning CC0, Public Domain (Musopen orchestral recordings), CC BY-SA 3.0 (from 0 A.D. by Wildfire Games, https://www.wildfiregames.com/, from Unknown Horizons and from the Warzone 2100 soundtracks by LupusMechanicus), and CC BY 4.0 or 3.0 (from FreeCol, Alexandr Zhelanov and Freesound), credited in [app/public/audio/CREDITS.md](app/public/audio/CREDITS.md) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). The walk of the 3D map's foot soldiers, and the way its Spearman, Archer and Rifleman stand, come from CC0 animations by Quaternius (https://quaternius.com). The 3D map's War Elephant is adapted from ["Elephant"](https://sketchfab.com/3d-models/elephant-e0755e38063b4de0b152be78c6da99b5) by SDPM Esare, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The cattle in the 3D map's Pasture and Ranch are adapted from ["Cow"](https://sketchfab.com/3d-models/cow-99d333e3b4e4470a8d7d38436489c001) by Josué Boisvert, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The interface bundles the Cormorant and Libre Franklin typefaces under the SIL Open Font License. Dependencies are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Legatum is an independent original project and is not affiliated with, endorsed by, or derived from any third-party game or publisher. Any game titles mentioned above are trademarks of their respective owners and are cited solely to describe the broader strategy genre.
