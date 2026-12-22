import Combine

// Pages of the screenshot tour (run.sh, Pages.swift) for the turn's fights on the map.
let fightPages: [TourPage] = [
    // Reduce Motion turned on in the middle of the fights: the moment they held shows at once, and only once.
    TourPage("moment-fights-cut", save: "p893-unseen-attacker-2119.current.legatum", open: { await FightCut.run(in: $0) },
             shown: { FightCut.passed && $0.snapshot?.moment != nil && !$0.fighting }),
]

@MainActor
private enum FightCut {
    static var passed = false

    static func run(in game: NativeGame) async {
        for _ in 0..<5 where game.snapshot?.moment == nil {
            guard let turn = game.snapshot?.turn else { return }
            game.endTurn()
            await game.wait { !game.busy && (game.snapshot?.turn ?? 0) > turn }
        }
        guard game.fighting, game.snapshot?.moment != nil else {
            return ScreenTourScene.log("no moment waits for a fight: fighting \(game.fighting)")
        }
        // Every time the turn's summary appears, and every time the wait ends, from here on.
        var summaries = 0, ends = 0
        let watch = [
            game.$summary.dropFirst().sink { if !$0.isEmpty { summaries += 1 } },
            game.$fighting.dropFirst().sink { if !$0 { ends += 1 } },
        ]
        game.reduceMotion(true)
        let atOnce = !game.fighting
        // Longer than any turn's fights: the old deadline has passed.
        try? await Task.sleep(nanoseconds: 20_000_000_000)
        watch.forEach { $0.cancel() }
        ScreenTourScene.log("ended at once: \(atOnce); summaries \(summaries); ends \(ends)")
        passed = atOnce && summaries == 1 && ends == 1
    }
}
