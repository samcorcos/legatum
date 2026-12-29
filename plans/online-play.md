# Online play: lobby, relay and the in-tab host

2026-11-21: two players should click **Multiplayer**, see hosted games in a lobby, click one and play. The game
list is the main way to join; a host can also share an invite link (2026-11-27). Players need no Terminal, LAN setup
or firewall changes. 2026-11-22: when the original native Tauri desktop app and `legatum-server` were dropped,
online hosting moved **into the host's browser tab**, in the WASM engine; the cloud only lists games and passes
messages, and there is no game server program anymore. (A thin offline Electron desktop shell wrapping the same
web build returned later—see [docs/design/decisions/2026-12/19-desktop-app-returns.md](../docs/design/decisions/2026-12/19-desktop-app-returns.md)—and keeps the same in-page WASM host.)

This file is the contract between the parts. `plans/lan-protocol.md` stays the contract for the game protocol
itself (the messages between a player's UI and the host), which did not change.

## Shape

```
guest tab                 --wss-->  Cloudflare Worker (infra/relay)  <--wss (dials out)--  host tab
  UI + RemoteClient                  Lobby DO: list of rooms                                 UI + BrowserHost (WASM):
  (app/src/remote.ts)                Room DO: one per hosted game, dumb pipe                 authoritative game, AI, save
```

- **Host Game** (`store.hostOnline`, `app/src/net/hosting.ts`) loads the engine's `BrowserHost`
  (`crates/wasm/src/host`: the old server's host, staging, protocol and admission logic, with no I/O),
  announces the room on the relay and holds one tunnel WebSocket (`app/src/net/browserHost.ts`). Every guest
  connection is multiplexed over it and is a non-local connection to the engine.
- The host's own UI talks to the same engine through an in-tab socket and in-tab status/admin calls
  (`LoopbackSocket` and `BrowserHost.fetch`, installed with `setLocalEndpoint` in `remote.ts`). It is the one
  `local` connection, so `RemoteClient`, the staging room and the host-only admin rules are unchanged.
- The guest points `RemoteClient` at the relay's room URL.
- The relay never parses game messages, holds no game state and makes no rule decisions.
- **Limits**: the game lives in the host's tab. Closing that tab (or its browser) ends the game for everyone
  (the relay drops the room after 120 s, or at once on `bye` when the host leaves through the menu). A reload of
  the host tab resumes the game in the same room from the save kept in `sessionStorage`; a reload of a guest
  tab rejoins its room and seat (a restarted device does too: see "Kept seat"). A new tab cannot take over a hosted game. To outlive the tab, the host
  saves to a file (game menu, host only) and later hosts from it (see "Save to file and host from a save"). A WASM panic (a host bug) stops the
  game: Rust's `catch_unwind` does not work in WASM.

## Relay HTTP and WebSocket API (Worker, `infra/relay/`)

Base URL `RELAY` (live: `https://relay.playlegatum.com`). All responses carry
`Access-Control-Allow-Origin: *` and `Cache-Control: no-store`; `OPTIONS` preflight is answered.

| Method | Path | Meaning |
| --- | --- | --- |
| GET | `/lobby` | `{ "rooms": [RoomInfo] }`, newest first, only rooms whose host tunnel is connected |
| POST | `/rooms` | Body `RoomAnnounce`. Creates a room. Response `{ "room": "<id>", "host_key": "<secret>" }` |
| GET (WS) | `/rooms/<id>/host?key=<host_key>` | The host tunnel. One at a time; a new one with the right key replaces the old |
| GET | `/rooms/<id>/api/status` | The host's last pushed `Status` JSON with `is_local` forced to `false`; 404 when the room is gone, 503 when the host is not connected |
| GET (WS) | `/rooms/<id>/ws` | A guest connection, piped to the host. Closed with code 1013 when the host tunnel is absent |

```
RoomAnnounce = { name: string (<= 80 chars; ignored: the relay lists the room as `listedName(room)`),
                 build: string (<= 40, the app's build label, e.g. "8.9.74"),
                 rules_version: number, protocol: number,
                 locked?: boolean (default false: the host set a join code) }
RoomInfo     = RoomAnnounce & { room: string, locked: boolean, players: number, humans: number, open_seats: number,
                 phase: "staging" | "playing", turn: number, updated_ms: number }
```

`protocol` is `ONLINE_PROTOCOL = 1`, bumped on any incompatible change to this file or to the game protocol.
`players/humans/open_seats/phase/turn` come from the host's `summary` control frames (below); the relay stores
them as opaque numbers and strings.

Limits (relay): at most 256 rooms, 8 guest sockets per room, 64 KiB per guest-to-host message, 1 MiB per
host-to-guest message, room id 10+ and host key 32+ random URL-safe characters. A room is deleted 120 s after
its host tunnel drops without returning, and immediately on a `bye` frame. Use the WebSocket Hibernation API.
Since the relay hardening (2026-11-22) it also caps rooms and creations per client address, guest sockets per address,
message rates (close 4029), 8 live rooms per network (IPv4 /24, IPv6 /48), lists every room under a name made from its id (never a typed one; 2026-11-25) and has a `LOBBY_OPEN` kill switch; `infra/relay/README.md` ("Limits and
kill switch") holds the numbers. Security review (2026-11-22): an IPv6 client counts as its /64 for every per-address limit,
the `build` label must match one of the forms the game makes (`buildOk` in `infra/relay/src/shared.ts`, 2026-11-25), a host `status` frame over 64 KiB is dropped, and
every relay answer carries `X-Content-Type-Options: nosniff`.

### Join code, one seat per connection and Remove (2026-11-22 security review)

The lobby is public, so a stranger could open a listed game, take every open seat and never press Ready, and the host
could not remove a connected player. The owner chose a short code typed once to lock a seat, and the game still shows in the list. Invite links
(2026-11-27) identify a game but never carry or bypass its code.

- **Join code (optional).** The host types 4 to 12 letters or digits in the "Private code · optional" field in the
  Host door, used by Host Game and Host a saved game (empty = an open game). The code lives only in the host engine
  (`BrowserHost.set_join_code`, `crates/wasm/src/host/mod.rs`) and in the host tab's `sessionStorage`
  (`legatum.online.joincode`, next to the room key, so a host reload keeps the game locked; a reload that cannot find
  the code does not reopen the game unlocked). It is never in a `Status`, `Summary`, staging state, view, save, game
  history or any frame, and it is never sent to the relay. The code is not case sensitive and is compared in time
  that depends only on its length (`credentials::matches`).
- **What the relay learns:** one boolean, `RoomAnnounce.locked` (strictly a boolean when present, default false),
  returned in every `/lobby` row. The lobby shows a lock mark and the word "Locked" on those rows.
- **Where the code travels:** an optional `code` string (the guest's UI sends at most 32 characters) on the guest's seat
  claims, `game_take` and `staging_take`. A claim on a locked game without the right code is refused with
  `join_code_needed` ("This game needs a private code.") or `wrong_join_code` ("That private code is not right."). A
  rejoin with the seat's own credential (`join`, or `staging_take` with its token) needs no code, and the host's own
  connection never needs it. After 5 wrong codes from one connection the host closes it (terminal error
  `too_many_codes`); a missing code is not a strike. The host also counts wrong codes for the whole game: after 10 in a
  minute (`CodeGuard`, `crates/wasm/src/host/mod.rs`) it checks no code, right or wrong, until the minute has passed, and
  answers `join_code_busy` ("Too many wrong private codes were tried in this game. Wait a minute, then try again.");
  like `wrong_join_code`, it is shown on the code box (2026-12-01). The guest types the code once in an inline box on the seat screen; it
  is kept in memory only. It takes focus on arrival. A `wrong_join_code` refusal is shown on that box (red box, hint "Wrong code. Check it with the host and try again.") until the player changes the text, on the Join screen and in the game room alike; it is not also raised as the screen's error notice (2026-11-25).
- **Limit:** every new connection starts with 0 strikes, but the game-wide limit above (10 wrong codes a minute, however
  many connections) bounds guessing; the relay's per-address socket and rate caps add to that (see Limits). While the
  limit holds, the right code also waits. A 4-character code is still weak over a long time; use 8 or more for a game
  you care about.
- **One seat per connection.** A guest connection that already holds or has claimed a game seat (`game_take` counts
  from the claim, before `join`) or holds a room seat cannot claim a game seat (refused: "You already have a seat in this
  game."). In a room, taking another seat already gave up the first, and still does. The host's own connection is
  unaffected.
- **Remove player (host only).** `game_remove` and `staging_remove` (`seat`) are local-only admin messages; a guest gets
  `host_only` (room) or an error (game). Removing closes the seat's connection (terminal error `removed`, "The host
  removed you from this game."), replaces its credential with one nobody holds so the old one is dead, clears its
  orders and Ready, and leaves the seat closed (reserved, not open): the same stranger cannot take it back. The host
  opens it again with the existing Open seat control. A removed in-game seat counts as joined and has no connection,
  so it never holds up turn resolution (as for any disconnected human seat; `Game::can_resolve`). The host's own
  seat cannot be removed. The guest's client stops retrying after `removed`.
- **Protocol:** `ONLINE_PROTOCOL` stays 1. A guest and host must already have the same build label to be listed as
  joinable, so an old guest never meets a new host; the new fields are optional. An old relay drops `locked` (the game is then
  listed without the lock mark, and the guest is still asked for the code when the host refuses its claim), so
  deploy the relay first.

### Limits

What the relay enforces (numbers from `infra/relay/src/shared.ts`; `infra/relay/README.md` has the tunables) and what
the player sees in the app. Player text never says "relay", "socket" or an HTTP code.

| Limit | Relay answer | The host or guest sees |
| --- | --- | --- |
| 6 room creations per 10 minutes per address | 429 with `Retry-After` (exposed to browsers by `Access-Control-Expose-Headers`; the body says "too quickly" too) | Host: "You have opened too many games lately. Try again in N minutes." (N from `Retry-After`, rounded up, at least 1; "Try again in a few minutes." when the header cannot be read). Host Game says "Try again in N minutes" and is not the primary; Join Game is. |
| 2 live rooms per address | 429, no `Retry-After` | Host: "Your internet connection already has 2 games open. Close one before hosting another." (the 2 mirrors `MAX_ROOMS_PER_IP` as `MAX_ROOMS_PER_ADDRESS`). Host Game says "Close one of your games first" and is not the primary. |
| 256 rooms in all | 503 | Host: "The game list is full right now. Try again in a few minutes." Host Game says "Try again" and stays the primary. |
| 8 live rooms per network (IPv4 /24, IPv6 /48) | 429 "Too many games are open from your network. Try again later." | Host: "Too many games are open from your network. Try again later." Host Game says "Too many from your network" and is not the primary (`refusalFor` kind `network`). |
| `LOBBY_OPEN=0` kill switch | 503 ("paused") | Host: "Hosting new games is paused. Try again later." Host Game says "Paused for now" and is not the primary. |
| Relay unreachable | no answer | Host: "Could not open your game. Check your internet connection and try again." |
| 4 guest sockets per address per room | WebSocket close 1013, reason "too many connections from one address" | Guest: "Too many people on your internet connection have joined this game. Close any extra windows, then join again." The app stops retrying. The game screen says "You are disconnected from the game." with Rejoin and Leave (as after the second 4029 below). Close 1013 for "host not connected" or "room is full" reconnects as usual. |
| Per-socket message and byte budgets | WebSocket close 4029 | Guest: "You are sending too much, too fast. Pausing for 30 seconds, then reconnecting." One retry; a second 4029 before any game state arrives stops it with "You are still sending too much, too fast. Wait a minute, then join again." The host's own tunnel just reconnects. |
| The list never shows a typed name | every room listed as two fixed words and a number from its id ("Amber Harbour 07", `listedName`) | Host: the name box is only "Your name" (it names the host's seat, never the list entry). Once the room is open, the game room shows an invite band above the seats with the listed name, the private code when locked, and Copy invite link. The same line is in the host's in-game menu foot and the Online chip's tip (`GameMenu.tsx`, `TopBar.tsx`). (`app/src/net/roomName.ts` mirrors the Worker's rule). `GET /lobby` also rebuilds the name from the id for rows an older relay stored, and leaves out rows whose build label fails `buildOk` |
| 60 s host heartbeat | room leaves the list | The app's tunnel sends a ping every 20 s, so nothing shows; a host whose tab sleeps drops off the list |

When the relay forgets a room while the host's tunnel is down, the host announces a new room; if that is refused, the
refusal above replaces the plain "Reconnecting…" note and the host keeps trying.

### Tunnel frames (host <-> relay), binary

`[conn: u32 big-endian][kind: u8][payload: bytes]`

| kind | direction | payload | meaning |
| --- | --- | --- | --- |
| 0 open | relay -> host | empty | guest socket `conn` connected (`conn` >= 1, never reused within a tunnel) |
| 1 data | both | UTF-8 text | one text message from/to guest `conn`, forwarded verbatim |
| 2 close | both | empty | guest `conn` closed / host asks the relay to close it |
| 3 status | host -> relay | UTF-8 JSON `Status` | `conn` = 0. Replace the cached `/api/status` body |
| 4 summary | host -> relay | UTF-8 JSON `{players, humans, open_seats, phase, turn}` | `conn` = 0. Lobby row |
| 5 bye | host -> relay | empty | `conn` = 0. Host is closing the room for good |
| 6 ping | host -> relay | empty | `conn` = 0. Keepalive; ignored by the relay |

When a new tunnel replaces an old one, or the tunnel drops, the relay closes every guest socket (1012); guests
reconnect by themselves. A browser cannot send WebSocket pings, so the host sends a `ping` frame (kind 6,
`conn` = 0, empty) every 20 s instead; the relay ignores unknown kinds, and the traffic keeps the tunnel alive.

### Large messages (host -> guest), inside `data` payloads

A `view` can exceed what one relayed message may carry. The host splits any guest-bound text longer than
`CHUNK_BYTES = 256 * 1024` UTF-8 bytes (split on character boundaries) into text messages

```
{"type":"chunk","id":<u32, per connection, increasing>,"i":<0-based index>,"n":<count>,"data":"<piece>"}
```

sent in order with nothing from the same connection interleaved. The guest's relay socket wrapper
(`app/src/relaySocket.ts`) concatenates the pieces and delivers the original text to `RemoteClient` as one
message (a message over 16 MiB of characters or 1,024 pieces is dropped); anything else passes through untouched. Guest-to-host messages are never chunked (64 KiB cap exists
already). The host's own in-tab connection never sees chunks.

## Host (`crates/wasm/src/host`, `app/src/net`)

- `NetHost` (Rust, no I/O) drives the host: `connect(local, now)`, `receive`, `disconnect`, `tick(now)` and
  `drain(now)`, which returns every connection's queued texts and closes. It keeps the old server's heartbeats
  and admission: a guest must join within 30 s (pings do not extend that), a seated guest silent for 120 s is
  closed (background tabs throttle timers, so this is longer than the old 60 s), at most 8 guests. The local
  connection is never timed out. `BrowserHost` is its wasm-bindgen wrapper; `online_rules_version()` exports
  the rules version.
- `app/src/net/browserHost.ts` is the transport: `POST RELAY/rooms`, the tunnel at
  `RELAY/rooms/<id>/host?key=`, the frame codec and chunking (`tunnel.ts`), a 1 s timer that ticks the engine,
  `status` and `summary` pushed when they change (the announce carries only `locked`, never the join code), the 20 s `ping` frame, reconnect with backoff (1 s to 30 s)
  keeping the room and key, and `bye` on leave. A browser cannot see why a WebSocket upgrade failed, so when a
  reconnect never opens, it asks `GET RELAY/rooms/<id>/api/status`: 404 means the relay forgot the room, and it
  announces a new one.
- Saves: the engine hands over the live game's save whenever it changes; `hosting.ts` keeps it (and the room
  key) in `sessionStorage` so a reload resumes. Game histories go to the browser's archive (`recordGameHistory`)
  like a local game's. Resumed seats get fresh credentials: the host reclaims its seat, guests take theirs again.
- Save to file and host from a save: the host's game menu offers Save to file, which writes the engine's current
  save (`BrowserHost.save_game`) in the normal `legatum-save` envelope with `online: true`. The engine save has the
  same format as a solo save. When online play is available, Load Game opens Multiplayer with a save containing more than one human seat selected; the player then chooses Host this save. Title > Multiplayer > Host a saved
  game picks a file and calls `hostOnlineFromSave`, which starts a new room with `new BrowserHost(save)`
  (`startHosting`'s `fromSave`; an unreadable chosen save is an error, never a fresh game). Seat names carry
  over. Seat credentials are not saved. `open_guest_seats` opens every seat but seat 0 (the host's, which
  `hostOnlineFromSave` takes at once), so guests join from the list and take their old seat with its saved name. A new room has a new id and key. It is a new game: its recording forks (a new game id, the file's as parent, so the file's own history stays in the archive), and no turn resolves, by Ready or by the turn timer, until each opened seat's player has joined once (the host can Remove a seat that will not be filled).
- Seat credentials are 256-bit random hex from `crypto.getRandomValues`.
- Kept seat (2026-11-25): `rememberSeat` also writes the last game seat's room, seat, name and credential to `localStorage` (`legatum.online.kept-seat`, `remote.ts::keptSeat`; never a lobby-room seat). After a restart the Join list marks that game "Your seat is here" and lists it even when it shows full; its button reads Rejoin and takes the kept seat straight back with the kept credential (the seat screen also offers "Rejoin as <name>"), so the host need not press Open seat. It is offered, never joined automatically. Best effort: if storage is blocked the host opens the seat as before.
- A dropped human: the host resolves the turn when every connected human is Ready (`disconnect` -> `resolve_if_ready`); the away empire gets no orders. The game screen names who is not connected and their empire by its faction (`app/src/awayPlayers.ts`); their seat row reads "Away" and Ready opens "End the turn without <name>?" (`EndTurnConfirmation.tsx`), primary "Wait for <name>". A drop never pauses the game by itself: a player who never returns would freeze it. Any seated player can pause and resume it by hand (2026-12-27, `plans/lan-protocol.md`).

## Build (`scripts/build-web.sh`)

- `VITE_LEGATUM_RELAY_URL` is baked in: the live relay by default, `LEGATUM_RELAY_URL` overrides it (`none` for a
  build without online play). The script writes the relay's https and wss origins into `dist/_headers`'s
  `connect-src`.
- The rules version comes from `crates/core/src/lib.rs` at build time (`vite.config.ts`), so the title screen
  knows it without loading the engine; a unit test checks it against the engine.

## UI (`app/src`)

- **Multiplayer menu** (2026-11-25): one "Your name" field (used for hosting and for the seat you take), then two doors side by side: Host (optional private code, Host Game or Host this save, and a saved-game link) and Join (the first two hosted games and Join Game).
- **Multiplayer > Host Game**: starts the in-tab host and lands in the
  existing staging room. In a running game the host's menu item is **End the game for everyone** (after a confirm);
  it sends `bye`, closes the room and returns to the title. A guest's item is **Leave the game (free this seat)**.
- **Multiplayer > Join Game**: a lobby list from `GET /lobby` (refresh every 3 s): the listed name (never a typed one),
  players, open seats, "Waiting in lobby" or "Turn N", and "Locked" with a lock mark for a game with a private code. One
  primary action per row: **Join**. On a locked game the seat screen asks for the code once ("Private code", seat buttons
  wait for it). The Hosted games screen shows the full list; the Multiplayer menu's Join door shows its first two rows. A row whose
  `build` differs from this build's (both known) shows "This game is on version X and you have Y. Update the
  older one to play together."; one whose `rules_version` or `protocol` differs, or whose build is unknown, shows
  "This game is on a different version from yours. Update both to the newest to play together." The note comes first
  in the row with an alert mark; neither can be joined. Empty state: "No games are being hosted right now."
- Joining sets the server base to `RELAY/rooms/<id>`: status from `<base>/api/status`, socket at `<base>/ws`
  through `relaySocket.ts`. Everything after that is the existing staging room and game.
- A build without a relay disables Multiplayer and explains that online play is unavailable.

## Tests

- Rust: the host's unit tests and `crates/wasm/tests/net_host.rs` (the old server protocol tests, driven synchronously).
- Vitest: `app/src/net/tunnel.test.ts`, `browserHost.test.ts` (fake engine and tunnel: routing, chunking, pings,
  backoff, re-announce, `bye`, the in-tab socket and admin calls).
- Playwright: `app/e2e/game.spec.ts` "Online: ..." plays host and guest in two browser contexts through the real
  relay under `wrangler dev` (the `relay` fixture), on the static build from
  `LEGATUM_RELAY_URL=http://127.0.0.1:8787 scripts/build-web.sh`.
