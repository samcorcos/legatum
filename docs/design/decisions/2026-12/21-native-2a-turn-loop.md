# Native app, Phase 2a: the turn loop on the native map

Date: 2026-12-21 (Claude's plan for Phase 2, within the maintainer's native-client decision of 2026-12-20)

**Decision.** The first native screens (`plans/native-client.md`, Phase 2a) cover one turn loop and nothing else:
start or continue a game, select a unit, see its reach and route, move, attack, found a city, choose a build and a
research, end the turn. Diplomacy, reports, the Guide, settings, online play and the advisor stay in the web
screens for now.

- **Behind a test switch.** An iOS Settings toggle, "Native game screens (test)", default off. Off, the app is
  unchanged (the web view). On, the app opens native SwiftUI screens and never creates the web view. A menu row goes
  back to the classic screens, and a native start failure falls back to them.
- **Rust owns the UI state; Swift draws it.** Selection, the pending orders, route previews and what still needs a
  decision live in Rust: the logic is a new crate, `crates/client` (`legatum-client`), pure functions over a
  `PlayerView` ported from the web's TypeScript (reach, route preview, tap meaning, the order plan, founding,
  pickers, the save envelope). The native session answers each tap with a small JSON snapshot that SwiftUI renders;
  the heavy `PlayerView` never crosses into Swift. The same crate is exported to the web, and a parity test keeps
  the TypeScript and Rust copies in step until the web adopts the Rust ones.
- **Saves outside IndexedDB.** Native screens keep their autosaves as files (Application Support), in the same
  `legatum-save` envelope the web writes, so a file loads in either. The web UI mirrors each autosave to that folder
  when it runs on the native engine, so a game played in the classic screens continues natively.

**Why.** The native app must play a whole Standard game in Lockdown Mode with no web view and turn transitions
under 1 s (`20-native-client-plan.md`). The turn loop is the core of every game, so it comes first and proves the
architecture before the other screens. Keeping the logic in Rust means one copy for iPhone, Android later and the
web, tested on Linux without a phone; Swift stays a thin, replaceable renderer. The switch lets TestFlight testers
try the native screens without risking their games, and the mirrored saves mean nobody loses a game in progress.
No player-visible change until the switch is turned on.
