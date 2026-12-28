import LegatumEngineC
import SwiftUI

// The top bar and the turn button (TopBar.swift, TurnFoot.swift) and This turn (NativeTurnList.swift) for the screenshot
// tour (Pages.swift says what each line holds). The widest top bars and Ready online are made up from a save's own
// snapshot (`madeUp`): no save here holds them.
let topBarPages: [TourPage] = [
    TourPage("top-bar-alarm", save: "p893-unseen-attacker-2119.current.legatum", map: true, open: { $0.deselect() },
             shown: { $0.snapshot?.world?.alarms.isEmpty == false && $0.snapshot?.selected == nil }),
    TourPage("top-bar-widest", save: "lists-long.current.legatum", open: { await $0.showWidestTopBars() },
             shown: { _ in TopBarCases.made }),
    // The sheets the two medallions over the map open: advisor tip and rings hide while open.
    TourPage("lens", save: "p893-zoom-scout-t34.current.legatum", map: true, open: { await $0.showMapTool(.lens) },
             shown: { $0.mapTool == .lens && $0.snapshot?.lens?.settle == true && $0.snapshot?.selected == nil && $0.advice == nil && $0.ringed == nil }),
    TourPage("world-map", save: "p893-unseen-attacker-2119.current.legatum", map: true,
             open: { await $0.showMapTool(.world) },
             shown: { $0.mapTool == .world && $0.snapshot?.world != nil && $0.snapshot?.selected == nil && $0.advice == nil && $0.ringed == nil }),
    TourPage("gold", save: "p892-blue-rects-t117.current.legatum", open: { $0.openGold() },
             shown: { $0.snapshot?.top?.goldPage != nil }),
    TourPage("this-turn", save: "lists-long.current.legatum", open: { $0.openThisTurn() },
             shown: { $0.snapshot?.turnList?.page != nil }),
    // The units skipped, a city is next, then research.
    TourPage("this-turn-city", save: "p892-sea-rect-t141.current.legatum", open: { await $0.openThisTurn(on: "city") },
             shown: { $0.snapshot?.turnList?.page != nil && $0.snapshot?.decisions.first?.kind == "city" }),
    TourPage("this-turn-research", save: "p892-blue-rects-t117.current.legatum",
             open: { await $0.openThisTurn(on: "research") },
             shown: { $0.snapshot?.turnList?.page != nil && $0.snapshot?.decisions.first?.kind == "research" }),
    TourPage("this-turn-orders", save: "p894-rects-t36.current.legatum",
             open: { await $0.openOrdersGiven(); await $0.scrollToEnd() },
             shown: { $0.turnOrdersOpen && $0.snapshot?.turnList?.page?.orders.isEmpty == false }),
    TourPage("this-turn-cancelled", save: "p894-rects-t36.current.legatum",
             open: { await $0.cancelLastOrder(); await $0.scrollToEnd() },
             shown: { $0.turnOrdersOpen && $0.snapshot?.turnList?.page?.orders.contains { $0.putBack != nil } == true }),
    // The map's paintings first, not `map: true`: the notice leaves after 6 seconds.
    TourPage("undo", save: "p892-blue-rects-t117.current.legatum",
             open: { await Paintings.arrive(atLeast: 15, atMost: 60); await $0.skipUnits(1) },
             shown: { $0.snapshot?.turnList?.undo != nil }),
    TourPage("this-turn-ready", save: "lists-long.current.legatum", open: { await $0.showReadyTurn() },
             shown: { _ in TopBarCases.made }),
]

/// The made-up screens on show.
@MainActor
enum TopBarCases {
    static var made = false
}

@MainActor
extension NativeGame {
    /// The game with one of its map tools open; the Lens on Settle, its longest sheet.
    func showMapTool(_ tool: MapTool) async {
        deselect()
        if tool == .lens { setLens("settle") }
        await wait { self.snapshot?.selected == nil && (tool != .lens || self.snapshot?.lens?.settle == true) }
        mapTool = tool
    }

    /// The unit in hand is one that needs orders.
    private var hasWaitingUnit: Bool {
        guard let snapshot, let unit = snapshot.selected, unit.isUnit else { return false }
        return snapshot.decisions.contains { $0.kind == "unit" && $0.id == unit.id }
    }

    /// Choose the first promotion on offer for every unit that has one: the turn button asks for them before the units.
    func choosePromotions() async {
        while let first = snapshot?.decisions.first, first.kind == "promotion", let id = first.id {
            next()
            await wait { self.snapshot?.selected?.id == id && self.snapshot?.selected?.promotion?.open == true }
            guard let perk = snapshot?.selected?.promotion?.choices.first?.perk else { return }
            unitOrder("promote", unit: id, ["perk": perk])
            // The same unit may come next for its orders.
            let chosen = await wait {
                let now = self.snapshot?.decisions.first
                return !self.busy && (now?.kind != "promotion" || now?.id != id)
            }
            guard chosen else { return }
        }
    }

    /// Skip up to `count` waiting units, one after another.
    func skipUnits(_ count: Int) async {
        await choosePromotions()
        for _ in 0..<count {
            guard snapshot?.decisions.first?.kind == "unit" else { return }
            // A game opens, and a Skip leaves it, with a waiting unit in hand: that one is skipped. Next would move on
            // to another, and a Skip that names a unit no longer in hand does nothing.
            if !hasWaitingUnit {
                await wait { !self.isSettling }
                next()
                await wait { self.hasWaitingUnit }
            }
            // The tap guard ignores orders for a moment after the selection changes.
            await wait { !self.isSettling }
            guard hasWaitingUnit, let unit = snapshot?.selected?.id else { return }
            let left = snapshot?.decisions.count ?? 0
            send(["m": "skip", "unit": Int(unit), "on": true])
            await wait { !self.busy && (self.snapshot?.decisions.count ?? 0) < left }
        }
    }

    /// This turn once every waiting unit is skipped, so `kind` is what the turn button names. The save for research has
    /// its queue emptied: no save here waits for it.
    func openThisTurn(on kind: String) async {
        await skipUnits(80)
        if kind == "research" {
            send(["m": "set_research_queue", "techs": [String]()])
            await wait { !self.busy && self.snapshot?.decisions.first?.kind == kind }
        }
        openThisTurn()
        await wait { self.snapshot?.turnList?.page != nil }
        ScreenTourScene.log("First of \(kind): \(snapshot?.decisions.first?.kind ?? "nothing")")
    }

    func openOrdersGiven() async {
        await skipUnits(3)
        openThisTurn()
        await wait { self.snapshot?.turnList?.page != nil }
        turnOrdersOpen = true
    }

    /// The list just after the × of its last order.
    func cancelLastOrder() async {
        await openOrdersGiven()
        await wait { !self.isSettling }
        guard let cancel = snapshot?.turnList?.page?.orders.last?.cancel else { return }
        economyRequest(cancel)
        await wait { self.snapshot?.turnList?.page?.orders.last?.putBack != nil }
    }

    /// The widest figures the bar can hold, at 320 and 375 points, one under the other (the 390 point phone's picture shows
    /// both widths in full).
    func showWidestTopBars() async {
        let gold: [String: Any] = ["unit": "gold", "figure": "8,888", "income": "−1,234", "income_bad": true, "warn": true]
        let race: [String: Any] = ["you": "18", "of": "/20", "rival": ["seal": "faction-mongols", "vp": 17], "card": false]
        func bar(_ race: [String: Any]) -> [String: Any] { ["top": ["treasury": gold, "race": race]] }
        var cases: [Snapshot] = []
        for change: [String: Any] in [
            [:],
            ["hold": ["who": "You win", "when": "in 4 turns"]],
            ["hold": ["who": "wins", "when": "in 4 turns"], "card": true],
        ] {
            if let made = await madeUp("lists-long.current.legatum", bar(race.merging(change) { $1 })) { cases.append(made) }
        }
        let long = ["top": ["next": ["kicker": "Next", "what": "Answer the Ottomans"]]]
        let readyOnline: [String: Any] = [
            "seats": [], "ready": true, "waiting_for": ["Amélie"], "away_names": [], "connection": "open", "host": false,
        ]
        guard cases.count == 3,
              let foot = await madeUp("lists-long.current.legatum", long),
              let readyFoot = await madeUp("lists-long.current.legatum", ["online": readyOnline]) else { return }
        ScreenTourScene.show(WidestTopBars(cases: cases, foot: foot, readyFoot: readyFoot, game: self))
        TopBarCases.made = true
    }

    /// This turn while you are Ready online (outlined Keep planning above filled Back to the map).
    func showReadyTurn() async {
        let online: [String: Any] = [
            "seats": [], "ready": true, "waiting_for": ["Amélie"], "away_names": [], "connection": "open", "host": false,
        ]
        let change: [String: Any] = ["online": online, "turn_list": ["page": ["kicker": "You are Ready"]]]
        guard let ready = await madeUp("lists-long.current.legatum", change, after: ["m": "open_this_turn"]),
              let page = ready.turnList?.page else { return }
        ScreenTourScene.show(TurnListPageView(page: page, snapshot: ready, game: self))
        TopBarCases.made = true
    }

    /// The snapshot of `save` after a request, with `change` laid over it (the session's own keys).
    private func madeUp(_ save: String, _ change: [String: Any], after request: [String: Any] = ["m": "snapshot"]) async -> Snapshot? {
        guard let url = Bundle.main.url(forResource: "saves", withExtension: nil)?.appendingPathComponent(save),
              let data = try? Data(contentsOf: url), let ask = EngineSide.json(request) else { return nil }
        let reply: String? = await withCheckedContinuation { done in
            // The engine's calls all come from its own thread.
            EngineThread.shared.async {
                let client = data.withUnsafeBytes { bytes in
                    legatum_client_open_file(bytes.bindMemory(to: UInt8.self).baseAddress, data.count, nil)
                }
                guard let client else { return done.resume(returning: nil) }
                defer { legatum_client_free(client) }
                guard let answer = ask.withCString({ legatum_client_call(client, $0) }) else { return done.resume(returning: nil) }
                defer { legatum_engine_free(answer) }
                done.resume(returning: String(cString: answer))
            }
        }
        guard let reply, let whole = try? JSONSerialization.jsonObject(with: Data(reply.utf8)) as? [String: Any],
              let text = EngineSide.json(Self.laid(["v": change], over: whole)) else { return nil }
        switch SnapshotDecoder.decode(Snapshot.self, from: text) {
        case .success(let snapshot): return snapshot
        case .failure: return nil
        }
    }

    private static func laid(_ change: [String: Any], over base: [String: Any]) -> [String: Any] {
        base.merging(change) { old, new in
            guard let old = old as? [String: Any], let new = new as? [String: Any] else { return new }
            return laid(new, over: old)
        }
    }
}

private struct WidestTopBars: View {
    let cases: [Snapshot]
    let foot: Snapshot
    let readyFoot: Snapshot
    let game: NativeGame

    var body: some View {
        ScrollView([.horizontal, .vertical]) {
            VStack(alignment: .leading, spacing: 10) {
                ForEach([320, 375], id: \.self) { (width: Int) in
                    Text("\(width) points").font(Atlas.body(12))
                    ForEach(cases.indices, id: \.self) { index in
                        TopBar(snapshot: cases[index], game: game)
                            .padding(.horizontal, 8)
                            .frame(width: CGFloat(width))
                            .border(Atlas.rule)
                    }
                    Foot(snapshot: foot, game: game)
                        .padding(.horizontal, 8)
                        .frame(width: CGFloat(width))
                        .border(Atlas.rule)
                    Foot(snapshot: readyFoot, game: game)
                        .padding(.horizontal, 8)
                        .frame(width: CGFloat(width))
                        .border(Atlas.rule)
                }
            }
        }
        .background(Atlas.paper.ignoresSafeArea())
    }
}
