# Native deals, coalition and Score ledger (2026-12-21)

- The deal table's live answer on native comes from `Game::suggest_trade_gold_json` (the same quote the web asks
  for), cached per draft terms and cleared at end of turn (`crates/native/src/deal.rs`, `DealState`). Asking again
  for every stepper tap would re-run the AI's valuation each time; the cache keeps the page instant.
- The TS deal table, coalition move and Score ledger are ported to `crates/client/src/{deals,coalition,ledger}.rs`
  and checked against the TS in `app/src/client.wasm.test.ts`. No fixture save has deals on, so the parity test
  turns `diplomacy.deals` on and makes up `spare_supply` in the view; and moves a rival's VP to one short of its
  target to exercise the coalition.
- The ledger's Gold is `None` for a people that uses no Gold (the web shows 0); the parity test compares names and
  lines, not Gold.
- The duplicate-type check for new Swift types (does the name already exist in `mobile/ios/App/LegatumEngine/Sources`?) must not use `git grep`, which skips untracked files: run it
  after `git add`, or use `grep -r` over the sources, or a new file's clash goes unseen until the iOS build.
- (2026-12-22, UI review of #2389.) Three web wordings were wrong at the source and fixed there too, so web and
  native say one thing: the coalition button that also declares War read "Join the coalition" (now "Declare War and
  join"; the advisor compares against `DECLARE_AND_JOIN`, not a literal); the deal table used the faction as a
  singular subject ("Athens wants more"), now the people as a plural ("The Athenians want more", `dealSubject`); and
  "At War — make Peace first." carried an em dash. Changing a shared wording means updating the desktop deal
  table's tests and the e2e regexes that name the button.
- A paged `TabView` with a fixed `minHeight` inside a `ScrollView` clips pages taller than the cap; draw the current
  page into the scroll view and page with a drag gesture (`simultaneousGesture`, so vertical scrolling still works).
