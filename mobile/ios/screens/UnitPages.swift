// The unit page for the screenshot tour (Pages.swift says what each line holds): a Hoplite with a promotion waiting,
// a ranged unit, which has all five figures, and a new game's Roman soldier, who can't found a city yet; and a Fighter's
// air wing page, down to its Disband.
let unitPages: [TourPage] = [
    TourPage("unit-page", open: { $0.openUnitPage() }, shown: { $0.snapshot?.unitPage != nil }),
    TourPage("unit-page-ranged", save: "p892-blue-rects-t117.current.legatum",
             open: { $0.selectUnit(82); $0.unitOrder("page", unit: 82) }, shown: { $0.snapshot?.unitPage?.tiles.count == 5 }),
    TourPage("unit-page-roman", save: nil, open: { await $0.playAsRome(); $0.openUnitPage() },
             shown: { $0.snapshot?.unitPage?.orders.contains { $0.key == "found" && $0.why != nil } == true }),
    TourPage("air-page", save: "p892-sea-rect-t141-air.current.legatum", open: { $0.openAir(230) },
             shown: { $0.snapshot?.airPage?.disband != nil }),
    // Five buttons on the tray: four orders and More.
    TourPage("unit-five-buttons", save: nil, map: true, open: { await $0.playAsRome() },
             shown: { $0.snapshot?.selected?.actions?.count == 4 }),
]

@MainActor
private extension NativeGame {
    /// The selected unit's page.
    func openUnitPage() {
        if let unit = snapshot?.selected?.id { unitOrder("page", unit: unit) }
    }

    /// No save here has a Roman player: start a game as Rome and select its soldier, who can't found a city yet.
    func playAsRome() async {
        setup.reset(faction: "Rome")
        newGame()
        await wait { self.screen == .game && !self.busy }
        for id in UInt32(0)...8 {
            selectUnit(id)
            try? await Task.sleep(nanoseconds: 300_000_000)
            guard let unit = snapshot?.selected, unit.isUnit, unit.id == id else { continue }
            if unit.actions?.contains(where: { $0.key == "found" && $0.why != nil }) == true { return }
        }
    }
}
