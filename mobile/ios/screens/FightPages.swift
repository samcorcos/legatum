import Combine

// Pages of the screenshot tour (run.sh, Pages.swift) for the turn's fights on the map.
// At one width: they show the map's drawing. The panels round it are on `report`, `moment-city-lost` and `map` at both.
let fightPages: [TourPage] = [
    // Reduce Motion turned on in the middle of the fights: the moment they held shows at once, and only once.
    TourPage("moment-fights-cut", save: "p893-unseen-attacker-2119.current.legatum", once: true, slow: true,
             open: { await FightCut.run(in: $0) },
             shown: { FightCut.passed && $0.snapshot?.moment != nil && !$0.fighting }),
    // The map stopped in the middle of the fights: bolts on their way to a city with the first figure over it, then a
    // clash under a city. The panels are the turn's own; its summary has come and gone by the time of the picture.
    TourPage("fight-shots", save: "p892-sea-rect-t141.current.legatum", once: true, slow: true,
             open: { await FightStop.run(in: $0, left: 1.33) },
             shown: { FightStop.caught && !$0.fighting && $0.snapshot?.moment == nil }),
    TourPage("fight-clash", save: "p894-rects-t36.current.legatum", once: true, slow: true,
             open: { await FightStop.run(in: $0, left: 0.4) },
             shown: { FightStop.caught && !$0.fighting && $0.snapshot?.moment == nil }),
]

/// Ends the turn and stops the map's drawing `left` seconds before the end of its fights, so the picture can be taken at
/// any time after. The figures come from the turn's timeline (crates/client/src/combat_fx): a change to its timings or to
/// the rules may move them, and the pictures show it.
@MainActor
private enum FightStop {
    static var caught = false

    static func run(in game: NativeGame, left: Double) async {
        await Paintings.arrive(atLeast: 15, atMost: 60) // before they are in no fight plays, and the page fails
        guard let turn = game.snapshot?.turn else { return }
        game.endTurn()
        await game.wait { !game.busy && (game.snapshot?.turn ?? 0) > turn }
        let all = await ahead(game.engine, stopAt: left)
        var now = all
        while now > left {
            try? await Task.sleep(nanoseconds: 4_000_000)
            now = await ahead(game.engine, stopAt: left)
        }
        // Later than this it is another moment of the fight.
        caught = all > left && now > left - 0.15
        ScreenTourScene.log(String(format: "fights left: %.2f s at first, stopped at %.2f s (wanted %.2f)", all, now, left))
        await game.wait { !game.fighting }
        // The turn's news waited for the fights and now covers the map: it is put away.
        while let moment = game.snapshot?.moment {
            game.momentEscape(moment)
            guard await game.wait({ game.snapshot?.moment?.id != moment.id }) else { return }
        }
    }

    /// The seconds of fights left, the map stopped if they are down to `stopAt`: read on the thread that draws it.
    static func ahead(_ engine: EngineSide, stopAt: Double) async -> Double {
        await withCheckedContinuation { done in
            EngineThread.shared.async {
                let now = engine.fightsAhead()
                if now <= stopAt { engine.setPaused(true) }
                done.resume(returning: now)
            }
        }
    }
}

@MainActor
private enum FightCut {
    static var passed = false

    static func run(in game: NativeGame) async {
        await Paintings.arrive(atLeast: 15, atMost: 60)
        for _ in 0..<5 where !game.fighting || game.snapshot?.moment == nil {
            // News that came without a fight is put away: no turn ends under it.
            while let moment = game.snapshot?.moment {
                game.momentEscape(moment)
                await game.wait { game.snapshot?.moment?.id != moment.id }
                try? await Task.sleep(nanoseconds: 500_000_000)
                if game.snapshot?.moment?.id == moment.id { break }
            }
            guard let turn = game.snapshot?.turn else { return }
            game.endTurn()
            await game.wait { !game.busy && !game.isSettling && (game.snapshot?.turn ?? 0) > turn }
        }
        guard game.fighting, game.snapshot?.moment != nil else {
            return ScreenTourScene.log("no moment waits for a fight: fighting \(game.fighting)")
        }
        // How long they would still have held it (never negative, so nothing stops the map).
        let left = await FightStop.ahead(game.engine, stopAt: -1)
        guard game.fighting else { return ScreenTourScene.log("the fights were over too soon") }
        // Every time the turn's summary appears, and every time the wait ends, from here on.
        var summaries = 0, ends = 0
        let watch = [
            game.$summary.dropFirst().sink { if !$0.isEmpty { summaries += 1 } },
            game.$fighting.dropFirst().sink { if !$0 { ends += 1 } },
        ]
        game.reduceMotion(true)
        let atOnce = !game.fighting
        // Until the old deadline has passed.
        try? await Task.sleep(nanoseconds: UInt64((left + 4) * 1_000_000_000))
        watch.forEach { $0.cancel() }
        ScreenTourScene.log(String(format: "fights left: %.2f s", left))
        ScreenTourScene.log("ended at once: \(atOnce); summaries \(summaries); ends \(ends)")
        passed = atOnce && summaries == 1 && ends == 1
    }
}
