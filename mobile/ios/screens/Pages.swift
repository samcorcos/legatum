// The native pages the screenshot tour opens (run.sh; mobile/README.md). One line per page: its file name, how to open it, and
// what is true once it is on screen (the tour fails when that never happens). `save` names a file in
// crates/wasm/tests/fixtures/saves; `save: nil` stays on the title. `map: true` waits for the map's
// paintings, for a page that does not cover the map; `keeps: true` starts from what the page
// before it left; `once: true` is taken at 390 points only, for a picture whose words and layout another page already
// shows at both widths; `slow: true` comes last, so a run cut short loses the fewest. These go before `open:`, where tour.py reads
// them. Another file here can hold more pages, in a `let <name>: [TourPage]` of its own.
let tourPages: [TourPage] = [
    // First, so a map that cannot start shows at once.
    TourPage("map", map: true, open: { $0.deselect() }, shown: { $0.snapshot?.selected == nil }),
    // Close enough for the units' miniatures, improvements and Ha Long Bay.
    // The screens over the map are those of `map`, so one width is enough.
    TourPage("map-near", map: true, once: true, open: { $0.deselect(); await $0.zoomIn() }, shown: { $0.snapshot?.selected == nil }),
    TourPage("title", save: nil, open: { _ in }, shown: { $0.screen == .title && !$0.refreshing }),
    TourPage("title-continue", open: { $0.backToTitle() }, shown: { $0.screen == .title && $0.saved != nil }),
    TourPage("setup", save: nil, open: { $0.openSetup() }, shown: { $0.screen == .setup && $0.setup.page != nil }),
    TourPage("settings", save: nil, open: { $0.openSettings() }, shown: { $0.sidePage == .settings }),
    TourPage("unit", map: true, open: { _ in }, shown: { $0.snapshot?.selected?.isUnit == true }),
    TourPage("production", map: true, open: { $0.openProduction($0.firstCity) }, shown: { $0.snapshot?.picker?.isResearch == false }),
    TourPage("research", map: true, open: { $0.openResearch() }, shown: { $0.snapshot?.picker?.isResearch == true }),
    TourPage("research-goal", open: { $0.openResearchGoal() }, shown: { $0.snapshot?.economy?.goalTechs != nil }),
    TourPage("city", open: { $0.openCity($0.firstCity) }, shown: { $0.snapshot?.cityPage != nil }),
    TourPage("report", open: { await $0.playTurn(); $0.openReport() }, shown: { $0.snapshot?.report != nil }),
    TourPage("race", open: { $0.openRivals() }, shown: { $0.snapshot?.rivals != nil }),
    TourPage("rival", open: { $0.openEmpire(await $0.firstRival()) }, shown: { $0.snapshot?.empire != nil }),
    TourPage("earlier-turns", open: { await $0.playTurn(); $0.openEarlierTurns() }, shown: { $0.sidePage != nil }),
    TourPage("moment-age", save: "p892-sea-rect-t141.current.legatum", open: { await $0.playToMoment() },
             shown: { $0.snapshot?.moment?.kind == "age" }),
    TourPage("moment-city-lost", save: "p893-unseen-attacker-2119.current.legatum", open: { await $0.playToMoment() },
             shown: { $0.snapshot?.moment?.kind == "city_lost" }),
]
