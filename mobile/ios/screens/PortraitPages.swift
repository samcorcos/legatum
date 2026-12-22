import SwiftUI

// The peoples' portraits at their fullest, for the screenshot tour (Pages.swift, from #2383, says what each line holds).
let portraitPages: [TourPage] = [
    TourPage("opponents-teams", save: nil, open: { $0.showOpponents() }, shown: { $0.setup.teamsOn && $0.setup.page != nil }),
    TourPage("people-picker", save: nil, open: { $0.showPeoplePicker() }, shown: { !$0.factions.isEmpty }),
    TourPage("rival-offer", open: { await $0.openWaitingRival() }, shown: { $0.snapshot?.empire?.waiting != nil }),
]

extension NativeGame {
    /// The Opponents page with Teams on: you are Switzerland (the longest name), one opponent is chosen, the rest are random.
    @MainActor
    func showOpponents() {
        openSetup()
        setup.change(["m": "set_slot", "seat": 1, "patch": ["faction": "Byzantium"]])
        setup.teamsOn = true
        ScreenTourScene.show(OpponentsView(game: self, setup: setup, picking: .constant(nil), onDone: {}))
    }

    /// The people picker for an opponent, so Random people is in it.
    @MainActor
    func showPeoplePicker() {
        ScreenTourScene.show(PeoplePicker(game: self, title: "Choose an opponent", allowsRandom: true, chosen: "Random",
                                          onPick: { _ in }, onClose: {}))
    }

    /// The page of the first rival whose offer waits for an answer.
    @MainActor
    func openWaitingRival() async {
        openRivals()
        await wait { self.snapshot?.rivals != nil }
        openEmpire(snapshot?.rivals?.rows.first { $0.waiting == true }?.team ?? -1)
    }
}
