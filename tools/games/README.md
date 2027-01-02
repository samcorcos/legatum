# Automatic analysis of uploaded games

Every game played on the website is uploaded to a private R2 bucket (`infra/games`). The
[nightly deep review](#the-nightly-deep-review) analyses them. It replaced the quick review job on the developer's Mac,
which was turned off on 2027-01-01 (maintainer). The reports in `analyse_games.py` (`telemetry`, `perf-report`,
`meta-report`, `questions-report`, `workload`) are still in use.

## The quick review job (turned off)

The job's code, its ledger and its old reports remain. `install-mac.sh` would turn it on again. When on,
launchd (`io.legatum.game-analysis`) runs `analyse_games.py poll` every 15 minutes, which:

1. Lists the bucket through the games Worker's private read API (`GET /v1/read/games`, bearer token held in the
   Mac's keychain as `legatum-games-read` and on the Worker as the secret `READ_TOKEN`).
2. Updates `~/LegatumData/game-analysis/ledger.json`: every game seen, its latest upload (etag, turns, outcome)
   and which upload was analysed.
3. Analyses each game that is due:
   - finished or abandoned: once per upload;
   - still in progress but idle for 6 hours with new turns since its last report: a checkpoint report;
   - fewer than 10 turns: skipped; a game that fails 3 times on the same upload is left for a person. If the reviewer itself is down (a trivial canary call fails too, e.g. the Claude login expired), the failure does not count against the game: the run stops and you get one notification (`reviewer_down` in the ledger) until a review works again.
4. For each game, in `reports/<game id>/`:
   - `facts.md`: standings, wars, expansion, losses, key events, the AI incident detector, any rewinds
     (the player went back to an earlier turn; the upload holds only the kept line), and how many spoken notes (`live_feedback`) and legacy
     coach answers there are, without their words. `coach_answers`,
     `live_feedback`, `rewinds`, `perf` and `questions` exist only in the upload copy and are
     stripped before the engine reads a record. The replay uses the engine the game was played on: `game_dump` and
     `legatum-analyze` are built at the game's `engine_commit` and cached in `engine/bin/<commit>`.
   - `review.md`: a short coach-style triage written by Haiku (Claude Code) from `review_prompt.md` with
     `facts.md` and what the player said pasted in, headed as untrusted model output.
   - `events.jsonl`, `coach-answers.json`, `live-feedback.json`, `perf.json` (when present), `record.json.gz` (the upload, for replays).
5. Rewrites `reports/INDEX.md` (newest first) and shows a macOS notification.

Engine builds are heavy, so analysis waits while the Mac is on battery (`--force` overrides).

## The nightly deep review

`daily_games.py` prepares games for the [daily game analysis](../../docs/ops/loops/game-analysis.md), which gives each
one its own strong reviewer. It runs on the maintainer's server and reads the bucket with that machine's own Cloudflare
sign-in, so `wrangler` must be installed and signed in there. Its ledger and files are in `~/LegatumData/game-reviews`, apart from the Mac job's.

```sh
python3 tools/games/daily_games.py prepare --dry-run   # which games are new
python3 tools/games/daily_games.py prepare             # replay them and write games/<game id>/
python3 tools/games/daily_games.py finish <game id>    # after its review is written to the path `prepare` gave
```

These reviewers have tools, so no text from an upload may reach the files they read:

- The engine reads the orders and writes them back (`crates/sim/examples/tape_orders.rs`), so only what it knows is left. Names
  a player typed and the reasons attached to diplomatic answers are dropped.
- Every other field taken from the record is named in `safe_record` and is a number, a date or a word from a fixed list.
- A game counts only if the engine accepts the recording and the replay matches it on every turn.
- The engine's own names and sentences stay, except any that contain a name typed in that game. Players can rename units.
- Spoken and typed notes go to a model with every tool and connector off. The reviewer sees its summary, marked untrusted.
- Raw records stay in `private/`, readable only by this user, and are deleted after 30 days.
- At most 30 games a night, newest first, so junk uploads cannot use up the budget.

## How long each era lasts

```sh
python3 tools/games/era_pace.py [--weeks 4] [--since COMMIT]
```

Measures finished games of 100 turns or more, with every AI at Normal, against the
[pace target](../../docs/design/arc-of-history.md#the-pace-of-a-game). Use `--since` with the commit of the last change to
technology costs or Science, so that older rules don't count. It takes about a minute.

How it can be wrong:

- **It doesn't replay games.** It follows each seat's research queue, so an order the game refused still counts.
- **Some technologies are missing:** ones given to an empire, and ones researched towards a Research Goal after the queue ran out.
- **Late eras lean slow.** A game that ends early never reaches them. Games under 100 turns are left out, and so is an era
  in which the seat learned fewer than four technologies.
- **Without `--since` it mixes rules:** different technology trees, map sizes and numbers of empires.
- **Games, not people.** One person can upload many games, and nothing checks that an upload is honest. Seats an AI played for
  a person are left out.

## How far people get

```sh
python3 tools/games/how_far.py [--weeks 4] [--by day]
```

Prints one row for each week of builds, with shares of games and how many games each is a share of. Run it where
`daily_games.py` runs, in a clone with the whole history. It reads each new upload once and keeps its numbers in
`how-far.json`, so only the first run is slow (about 170 games a minute). It never touches the nightly ledger. The results
describe players: keep them off GitHub.

| Column | What it counts |
| --- | --- |
| builds of | The date (UTC) of the engine commit the game started on. A release that changes only screens keeps the older engine, so a website build can be newer than its row |
| games | Games with a person in them, played from turn 1, where at least one turn ended, and started at least two days ago |
| turn 10, 30, 50, 100 | Games in which that many turns ended |
| finished | Games played to a victory, a draw, an elimination or the turn limit |
| mission by turn 60 | Of the games in which 60 turns ended, on builds where missions are standard (from 2026-12-29): those where a person gave the order to begin one by then. It does not check that the game accepted the order |

- **Games, not people.** Nothing in an upload says whose it is, and the [privacy page](../../docs/privacy.md) promises no tracking,
  so never try to work it out from the device or the settings. Two rules limit what one person's repeats can do. A game
  counts only once a turn has ended, so starting again for a better map adds nothing. And a difference gets a mark only
  if it would still show with half as many games (`GAMES_AS_ONE`). One very busy person could still move a small row.
- **`up`, `down` and `=`** compare with the row above. `up` and `down` are evidence of a difference, not proof: with this many
  cells, expect an occasional one by chance. `=` means the difference could easily be chance, not that nothing changed. There
  is no mark on the first row, or where there are too few games on either side of a share to compare (`LEAST`).
- **Two days' wait.** It depends only on when a game started, so it favours neither short nor long games. A game can go on
  for longer, so the newest row can still rise.
- **Left out:** games with no turn ended, games that start in the middle, copies made by loading a saved file (the first game
  counts), and training games.
- **Not checked:** the games are not replayed, so a made-up upload counts if its turns add up. Settings are mixed, so a change in which
  map size or difficulty people choose can move a row.

## Measuring turn workload

Run this from the repository root with one save per game. It reads files locally, including compressed game records.

```sh
python3 tools/games/analyse_games.py workload game.legatum.json record.json.gz
```

In a JSON save, parse the `game` string and inspect `archive.turn_times[].workload` (solo or online host) and
`archive.guest_workloads[]` (online guests, keyed by `turn` and `player`). In a game record start at `turn_times` and
`guest_workloads`.
Each row belongs to the turn the player just finished. It shares the existing turn number, era and active seconds.
Solo turns and every connected human seat (host and guests) in an online game count. Observers, several people at one browser and
continued play after victory are excluded. Continue and loading a save restart the counters for the current turn.
That row carries `workload.partial: true` because inputs before the load are unknown. The report omits partial and
missing measurements from all totals, turn counts and percentiles. Fully measured turns with zero inputs still count.
A game stopped before End Turn has no row for the unfinished turn. Older builds with strict archive readers may
reject a save containing a field they do not know.

In an online game:

- **Guests submit compact totals on Ready.** Each guest sends its current turn's `active_seconds` and `workload`
  counts alongside its `ready` message. The host validates and bounds every field (dropping malformed payloads without
  blocking Ready), overwrites the staged counts on un-ready/re-ready, drops them on disconnect or AI stand-in, and
  writes them into `guest_workloads` when the turn resolves. Older saves without `guest_workloads` still load and
  report the host's rows as before.
- The first turn after joining or hosting starts, or after reloading the page, is partial. A host reload can also lose
  the host's `turn_times` row of the turn before it: the saved game gets that row only when the game is next saved.
- The host's inputs and active seconds run until the turn resolves, so they include what the host does while waiting for
  others; a guest's counts cover planning up to its latest Ready on that turn. A guest who has not pressed Ready when
  the turn timer expires gets no row for that turn, while the host still does.

| Measure | What it counts |
| --- | --- |
| `inputs` | Physical input activity. Clicks (including right-click), taps and key presses count even when the game takes no action. Excludes drags over 8 CSS pixels, canceled gestures, key repeats, Shift alone, Ctrl/Alt/Meta keys and combinations, and typing in text fields. Wheel scrolling and pointer movement add nothing. |
| `city_inputs`, `unit_inputs`, `map_inputs`, `report_inputs` | Subsets by input target, including keyboard focus. Other controls count only in the total. A city selected on the map is a map input. |
| `city_opens`, `end_turn_prompts` | Transitions to a different owned city selection or into End Turn confirmation. The game can select a city automatically. |
| `order_edits` | Changes to the pending list through the order editor, including changes later undone. One edit can affect multiple orders. |
| `production_edits`, `purchase_edits`, `unit_edits`, `skips`, `invalid_edits`, `cancellations` | Overlapping edit counts. Purchases include items, tiles and cities. A skip is also a unit edit. Invalid means a new order failed validation. A cancellation removes orders without adding replacements. |
| `decisions` | Changes to the pending list by kind (below), including changes later undone. One edit counts once for each kind it touches, so ordering a group is one decision. Removing an order is a cancellation, not a decision. Absent before 2026-12-31. |
| `empire_seconds` | Seconds in the Empire view. Reserved: nothing records it until that view ships (#4798). |
| `automated_orders` | Submitted orders added by the unit or city planners at Ready. The tape holds all submitted orders. |

| Kind of decision | Orders |
| --- | --- |
| `builds` | City builds, build automation, razing |
| `purchases` | Items, tiles and cities bought |
| `units` | Moves and every other unit or aircraft order that is not an attack, such as skip, sleep, settle, upgrade and promote |
| `attacks` | Ranged attacks, air strikes, pillaging, and a military unit's move onto a unit or city of the barbarians or another team, at War or not |
| `research` | Technologies, goals and what Science turns into |
| `diplomacy` | War, treaties, offers, gifts and the world market |
| `missions` | Missions and great deeds |
| `strategy` | Provinces (and Campaigns, in games before 2027-01-01) |

The kinds are set in `DECISION_KIND` in `app/src/turnWorkload.ts`.

The report covers all measured turns (`all_cities`), groups them by empire size, and repeats both within each era.
When guest workloads are recorded, it pools all measured human seat-turns in the top-level totals and adds a `by_seat`
list with the same breakdown per recorded human `player` id. It
gives the median and 90th percentile per turn (nearest rank) of inputs, of clicks and taps, and of decisions, in total
and by kind. `decisions.turns` is how many of the turns had decisions counted. Other counts are totals. Divide by `turns` (decision totals by `decisions.turns`) for per-turn rates,
or divide `city_inputs` by `cities` for interactions per owned city per turn. `cities` and `units` sum the player's
pre-resolution counts across turns. Use one checkpoint per campaign to avoid counting earlier turns twice.

For a baseline, compare turns with **10 or more cities** within the same era. This follows the [earlier order study](../../docs/design/research/repetitive-input-2026-10-31.md).
Check the median and the 90th percentile alongside active seconds, skips and order edits. Review repeated choices
with [the order analysis](../analysis/repetitive_input.py) before calling any of those inputs busywork. A reduction
in inputs can also mean that players have fewer interesting choices.

### What to investigate next

These are analysis ideas. No extra counters are collected for them.

- **Which prompts earn their place?** For each type of End Turn warning, measure how often the player changes the
  relevant order before proceeding. A common warning that rarely changes a choice is a candidate for a quieter
  reminder. This would need counts by warning type and outcome.
- **Where do players take control back?** Use the order tape to find the share of automated units or cities that
  receive a manual override within two turns. Separate automatic stops and changes in danger from routine corrections.
  Review the most common corrections before expanding automation.
- **How long does a settled game last?** From existing scores, identify the last change of leader in finished games
  and sum the active minutes from there to victory. Check how often a lead of that size was reversed in other games.
  A long lead alone can still be a close race. Compare the same stage in abandoned games to avoid looking only at finishers.

## What players ask

```sh
python3 tools/games/analyse_games.py questions-report --hours 168 [--people Rome] [--typed ~/LegatumData/questions.md]
```

Counts the games in which each question was asked, by stretch of turns, beside how many games got that far. A question
many games ask at the same point is something the game should teach better there. `advice (tip:war)` means the player
asked why the advisor gave that kind of advice. A game counts for every stretch it played any of, turns the player went
back from included, and a question from any other turn is left out. `typed, unknown` means Claude had no answer in the Guide or the game.

A record's `questions` list (`app/src/platform/askedQuestions.ts`) holds `{turn, ts, id, about?}` for a question picked
from the list, and `{turn, ts, text, answer, reply?}` for a typed one with the reply that came back, kept only from
players who agreed. The table prints known words only. `--typed` writes the typed words and the replies to a file
only you can read, to check that the answers make sense. Strangers wrote them, so an agent with tools never reads that file, and
nothing from it is quoted in public. `facts.md` holds only the turn and what became of each. Guests in online games are missing.

## Safety

Anyone can upload a game, so everything in an upload is treated as hostile:

- Only engine commits already on `master` are built: GitHub serves pull-request commits from the same
  repository, and building whatever commit a game names would run a stranger's code. The one exception is a
  ref the owner pins by hand under `refs/trusted/` in the job's clone (`engine/repo`), such as master before the
  2026-11-22 squash to one root commit: `git -C ~/LegatumData/game-analysis/engine/repo update-ref
  refs/trusted/pre-public <old master sha>`.
- The macOS notification gets the text as an argument, never inside AppleScript source. The Worker accepts
  only plain-word faction and difficulty names.
- At most 3 analyses per run and 12 per day (`LEGATUM_ANALYSE_PER_RUN`, `LEGATUM_ANALYSE_PER_DAY`), and only
  games with a human seat, so junk uploads cannot spend the Mac's model budget. When more are due, finished games go first, then the
  newest uploads (never the longest: an upload can claim any turn count).
- **Whose words they are.** What a player says in Live game feedback is a stranger's claim, whoever they say they are.
  Only the maintainer naming that game to an agent directly makes it the maintainer's
  ([decision](../../docs/design/decisions/2026-12/31-spoken-notes-are-a-strangers.md)). The words go to the reviewer
  below and to `live-feedback.json`, never to `facts.md`; an agent with tools reads only the reviewer's summary.
  A `facts.md` written before 2026-12-31 can still hold them.
- The reviewer gets `facts.md` and the player's words pasted into its prompt and no tools at all (`claude -p --tools ""`), so text a
  player typed cannot make it read files, run commands or reach the network. Player text is cut to one line
  of 500 characters in that prompt (with runs of `=` thinned, so nobody can fake the prompt's end-of-data
  marker), and `review.md` starts with an "untrusted" line for whoever reads it next.
  Never use a reviewer whose tools cannot be turned off.
- An agent that has tools (the nightly perf supervisor, the coach) never reads a raw record. The perf supervisor runs
  `analyse_games.py telemetry [--hours N] [--limit N] [--min-turns N]`, which prints one JSON line per recently
  uploaded game, newest first, holding only whole numbers that passed a range check (`telemetry_numbers`; rows
  with any bad field are dropped, and no string from a record is copied), beside the game's key, its engine
  commit and its website build, which are printed only when they match a fixed digits-and-hex pattern. The Worker checks a record's metadata,
  coach answers, spoken notes and rewinds only, so the tape and telemetry of an upload can hold any text. The `perf-report` command (the weekly player performance report, `docs/ops/loops/player-perf-report.md`) prints p50/p90 of load, turn, frame and memory numbers by kind of device; it reads only whole numbers in range and device words from its own fixed lists (`perf_numbers`), so no text from a record reaches it. The `meta-report` command aggregates submitted military unit orders by class (plus unique-unit orders) and first tech picked per era across finished human games, split by AI difficulty and engine build prefix, showing `human_win`, `human_loss`, and `ai` side by side (`meta_numbers`); it reads only whole numbers in range and enum words from its own fixed lists (skipping `training` mode, unfinished, AI-only, short, and `stand_ins` turns), and prints counts only with no flags below 15 games. The coach reads `facts.md`.
- `install-mac.sh --token` hands the token to `wrangler` and `security` on stdin, never as an argument, so it
  never shows in the process list.
- Every command has a timeout, so a crafted tape or a stuck model cannot hold the job's lock.

## Install the quick review job

It is turned off. Don't install it again unless the maintainer asks.

```
tools/games/install-mac.sh --token   # first time: new read token in the keychain and on the Worker, then the job
tools/games/install-mac.sh           # refresh the job after changing the script
tools/games/install-mac.sh --remove  # stop it (ledger and reports stay)
```

`--token` needs `CLOUDFLARE_API_TOKEN` for wrangler. Deploy the Worker with the read API first
(`cd infra/games && npx wrangler deploy`).

## By hand

```
python3 tools/games/analyse_games.py poll --dry-run           # what is due
python3 tools/games/analyse_games.py poll --only <game id> --force
python3 tools/games/analyse_games.py facts record.json.gz --events events.jsonl
python3 tools/games/analyse_games.py exclude <game id> --reason "misclicks, restarted"   # never analyse it
python3 tools/games/analyse_games.py include <game id>                                 # undo
```

An excluded game is never analysed (not even with `--force`) and moves to the "Excluded" table at the bottom
of `reports/INDEX.md`, so AI work does not learn from it. Use it for games the player abandoned because of
misclicks rather than decisions. It refuses to run while an analysis run holds the ledger.

Settings: `LEGATUM_GAMES_URL` (the Worker), `LEGATUM_REPO` (where to fetch engine commits),
`LEGATUM_GAMES_READ_TOKEN` (instead of the keychain).

Reports are a first pass. The full post-game review is the `legatum-game-coach` agent; the hill-climb work
replays the player's orders against changed AIs.

## Load and performance by device

Same credential. Prints a Markdown table (or `--json`) of the week's uploads.

```sh
python3 tools/games/analyse_games.py perf-report --hours 168
```

Add `--by-build` to split every row by website build (engine commit for older records). Rows are grouped by the device class in each record (a narrow desktop window counts as desktop); the engine load is shown for downloaded and cached visits separately.

## Unit-class and tech-order counts (`meta-report`)

Same credential (or pass local `RECORD.json[.gz]` paths to run offline without polling R2). Prints on-the-fly counts of submitted military unit orders by class (`Melee`, `Ranged`, `Mounted`, `Air`), unique-unit orders, and first tech picked per era directly from `record["tape"]` without replaying games, grouped by difficulty and engine build (`engine_commit[:10]`).

```sh
python3 tools/games/analyse_games.py meta-report --hours 168 --limit 500 --min-turns 10
```

Add `--json` for a single JSON object instead of Markdown tables. Options: `--hours N` (default `168`, ignored with local records), `--limit N` (default `500` matching finished human candidates after listing pre-filtering), `--min-turns N` (default `10`), and `--json`. Only fixed-list enum words and bounded whole numbers survive; every line shows its sample size, and groups under 15 games print counts only (percentages and `FLAG >60%` / `FLAG >80%` markers appear only at 15+ games).
