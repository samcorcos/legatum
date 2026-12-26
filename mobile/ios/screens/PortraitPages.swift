import SwiftUI

// The peoples' portraits at their fullest, for the screenshot tour (Pages.swift, from #2383, says what each line holds).
let portraitPages: [TourPage] = [
    TourPage("opponents-teams", save: nil, open: { $0.showOpponents() }, shown: { $0.setup.teamsOn && $0.setup.page != nil }),
    TourPage("people-picker", save: nil, open: { $0.showPeoplePicker() }, shown: { !$0.factions.isEmpty }),
    TourPage("people-card", save: nil, open: { $0.showPeopleCard("Rome", own: true) }, shown: { !$0.factions.isEmpty }),
    TourPage("people-card-inca", save: nil, open: { $0.showPeopleCard("Inca", own: true) }, shown: { !$0.factions.isEmpty }),
    TourPage("people-card-chosen", save: nil, open: { $0.showPeopleCard("Switzerland", own: true) }, shown: { !$0.factions.isEmpty }),
    TourPage("setup-random", save: nil, open: { $0.showRandomSetup() }, shown: { $0.setup.page?.lobby.slots.first?.faction == "Random" }),
    TourPage("people-card-random", save: nil, open: { $0.showPeopleCard("Random", own: false) }, shown: { !$0.factions.isEmpty }),
    TourPage("rival-offer", open: { await $0.openRival { $0.waiting == true } }, shown: { $0.snapshot?.empire?.waiting != nil }),
    TourPage("rival-offer-price", save: nil, open: { await $0.showPricedOffer() },
             shown: { game in game.snapshot?.empire?.waiting?.lines.contains { $0.contains("Gold") } == true }),
    TourPage("rival-answered", open: { await $0.acceptOffer() }, shown: { $0.snapshot?.empire?.answers.first?.answered == true }),
    TourPage("rival-war", save: "p892-blue-rects-t117.current.legatum", open: { await $0.openRival { $0.relation == "War" } }, shown: { $0.snapshot?.empire?.relation == "War" }),
    TourPage("race-queued", save: "p892-blue-rects-t117.current.legatum", open: { await $0.queueWar() }, shown: { $0.snapshot?.rivals?.rows.contains { $0.queued != nil } == true }),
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

    /// The people picker, as for an opponent.
    @MainActor
    func showPeoplePicker() {
        ScreenTourScene.show(PeoplePicker(game: self, title: "Choose an opponent", chosen: "Random",
                                          onPick: { _ in }, onClose: {}))
    }

    /// A people's card (Rome has one of the longest lines); Switzerland is the people chosen.
    @MainActor
    func showPeopleCard(_ people: String, own: Bool) {
        ScreenTourScene.show(PeoplePicker(game: self, title: own ? "Your people" : "Choose an opponent", chosen: "Switzerland",
                                          own: own, viewing: people, onPick: { _ in }, onClose: {}))
    }

    /// New game with Random people for you.
    @MainActor
    func showRandomSetup() {
        openSetup()
        setup.change(["m": "set_slot", "seat": 0, "patch": ["faction": "Random"]])
    }

    /// The page of the first rival whose race row `fits`.
    @MainActor
    func openRival(_ fits: (RivalRow) -> Bool) async {
        openRivals()
        await wait { self.snapshot?.rivals != nil }
        openEmpire(snapshot?.rivals?.rows.first(where: fits)?.team ?? -1)
        await wait { self.snapshot?.empire != nil }
    }

    /// Switzerland's Alliance offer in the turn 20 save with a Gold price (no fixture save carries one).
    @MainActor
    func showPricedOffer() async {
        guard let url = Bundle.main.url(forResource: "saves", withExtension: nil)?
                  .appendingPathComponent("p892-alliance-loop-t20.current.legatum"),
              let raw = try? Data(contentsOf: url),
              var save = (try? JSONSerialization.jsonObject(with: raw)) as? [String: Any],
              let text = save["game"] as? String,
              var played = (try? JSONSerialization.jsonObject(with: Data(text.utf8))) as? [String: Any],
              var setup = played["setup"] as? [String: Any],
              var diplomacy = played["diplomacy"] as? [String: Any],
              var proposals = diplomacy["proposals"] as? [[String: Any]],
              !proposals.isEmpty else { return }
        setup["deals"] = true
        played["setup"] = setup
        proposals[0]["gold"] = -40
        diplomacy["proposals"] = proposals
        played["diplomacy"] = diplomacy
        guard let changed = try? JSONSerialization.data(withJSONObject: played) else { return }
        save["game"] = String(decoding: changed, as: UTF8.self)
        guard let data = try? JSONSerialization.data(withJSONObject: save) else { return }
        launch { $0.openFile(data) }
        await wait { self.screen == .game }
        await openRival { $0.waiting == true }
    }

    /// A rival's page once you accepted its offer: one queued line in place of the offer's card.
    @MainActor
    func acceptOffer() async {
        await openRival { $0.waiting == true }
        guard let card = snapshot?.empire?.waiting else { return }
        answer(card.id, accept: true)
    }

    /// The race in a late game (places, two empires of one people), with an order queued toward one of them.
    @MainActor
    func queueWar() async {
        await openRival { $0.name?.hasPrefix("Switzerland") == true }
        guard let team = snapshot?.empire?.team else { return }
        declareWar(team)
        await wait { self.snapshot?.empire?.war?.queued == true }
        openRivals()
    }
}
