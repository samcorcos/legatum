import Foundation

// The unit page for the screenshot tour (Pages.swift says what each line holds): a Hoplite with a promotion waiting,
// a ranged unit, which has all five figures, and a new game's Roman soldier, who can't found a city yet; a Fighter's
// air wing page, down to its Disband; and unit trays with five buttons, a blocked order, and a Roman Colonia veteran.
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
    // A blocked order in the unit tray: muted reason and dashed grey ring, never red.
    TourPage("unit-blocked-order", save: "look-cards.current.legatum", map: true,
             open: { game in
                 game.selectUnit(10)
                 await game.wait { game.snapshot?.selected?.id == 10 }
             },
             shown: { game in
                 guard let selected = game.snapshot?.selected, selected.id == 10 else { return false }
                 return selected.actions?.contains(where: { action in action.key == "found" && action.why != nil }) == true
             }),
    // Tallest Roman tray: level-3 veteran on a Colonia site, with the Settle key, Colonia line and five buttons.
    TourPage("unit-roman-colonia", save: nil, map: true,
             open: { game in await game.showRomanColonia() },
             shown: { game in
                 guard let selected = game.snapshot?.selected, let lens = game.snapshot?.lens else { return false }
                 return selected.id == 14
                     && selected.promotion == nil
                     && selected.actions?.count == 4
                     && selected.actions?.contains(where: { action in action.key == "found" && action.why == nil && action.sub != nil }) == true
                     && lens.settle
                     && lens.coloniaKey != nil
             }),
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

    /// Open `siege-constantinople` edited to a Roman level-3 veteran standing on a legal Colonia site, so the unit tray
    /// carries the Settle key, the Colonia line and five buttons (Found city +2 VP, Explore, Fortify, Skip turn, More).
    func showRomanColonia() async {
        guard let url = Bundle.main.url(forResource: "saves", withExtension: nil)?
                  .appendingPathComponent("siege-constantinople.current.legatum"),
              var save = jsonObject(try? Data(contentsOf: url)),
              let text = save["game"] as? String,
              var played = jsonObject(Data(text.utf8)),
              var players = played["players"] as? [[String: Any]], !players.isEmpty,
              var setup = played["setup"] as? [String: Any],
              var setupPlayers = setup["players"] as? [[String: Any]], !setupPlayers.isEmpty,
              var units = played["units"] as? [String: Any],
              var veteran = units["14"] as? [String: Any] else { return }
        players[0]["faction"] = "Rome"
        played["players"] = players
        setupPlayers[0]["faction"] = "Rome"
        setup["players"] = setupPlayers
        played["setup"] = setup
        veteran["xp"] = 90
        veteran["promotions"] = ["Bulwark", "HoldTheLine", "Stalwart"]
        veteran["pos"] = ["q": 13, "r": 19]
        veteran["moves_left"] = 2
        veteran["acted"] = false
        units["14"] = veteran
        played["units"] = units
        guard let changed = try? JSONSerialization.data(withJSONObject: played) else { return }
        save["game"] = String(decoding: changed, as: UTF8.self)
        guard let data = try? JSONSerialization.data(withJSONObject: save) else { return }
        launch { engine in engine.openFile(data) }
        guard await wait({ self.screen == .game && !self.busy }) else { return }
        try? await Task.sleep(nanoseconds: 200_000_000)
        await wait { !self.busy }
        selectUnit(14)
        await wait { self.snapshot?.selected?.id == 14 && self.snapshot?.lens?.coloniaKey != nil }
    }

    private func jsonObject(_ data: Data?) -> [String: Any]? {
        data.flatMap { try? JSONSerialization.jsonObject(with: $0) } as? [String: Any]
    }
}
