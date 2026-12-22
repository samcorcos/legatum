// The unit page for the screenshot tour (Pages.swift says what each line holds): a Hoplite with a promotion waiting,
// a ranged unit, which has all five figures, and a new game's Roman soldier, who can't found a city yet.
let unitPages: [TourPage] = [
    TourPage("unit-page", open: { $0.unitOrder("page") }, shown: { $0.snapshot?.unitPage != nil }),
    TourPage("unit-page-ranged", save: "p892-blue-rects-t117.current.legatum",
             open: { $0.selectUnit(82); $0.unitOrder("page") }, shown: { $0.snapshot?.unitPage?.tiles.count == 5 }),
    TourPage("unit-page-roman", save: nil,
             open: { await $0.playAsRome(); $0.selectUnit(3); $0.unitOrder("page") },
             shown: { $0.snapshot?.unitPage?.orders.contains { $0.key == "found" && $0.why != nil } == true }),
]

@MainActor
private extension NativeGame {
    /// No save here has a Roman player: start a game as Rome, whose soldier is unit 3.
    func playAsRome() async {
        setup.reset(faction: "Rome")
        newGame()
        await wait { self.screen == .game && !self.busy }
    }
}
