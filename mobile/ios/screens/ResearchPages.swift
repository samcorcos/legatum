// The Research page for the screenshot tour (Pages.swift says what each line holds): a new game with nothing chosen, a
// queue in the middle of a game, and a technology that needs others first.
private let midGame = "p894-rects-t36.current.legatum"

/// The first technology of `state` on the open page.
@MainActor private func first(_ state: TechState, _ game: NativeGame) -> String? {
    game.snapshot?.researchPage?.eras.flatMap(\.techs).first { $0.state == state }?.tech
}

/// Queue two technologies that can be researched, then a locked one with all it needs.
@MainActor private func queueSome(_ game: NativeGame) async {
    game.openResearch()
    await game.wait { game.snapshot?.researchPage != nil }
    for state in [TechState.open, .open, .locked] {
        let before = game.snapshot?.researchPage?.queue.count ?? 0
        guard let tech = first(state, game) else { return }
        game.queueTech(tech)
        await game.wait { (game.snapshot?.researchPage?.queue.count ?? 0) > before }
    }
}

let researchPages: [TourPage] = [
    TourPage("research", open: { $0.openResearch() }, shown: { $0.snapshot?.researchPage != nil }),
    TourPage("research-queue", save: midGame, open: { await queueSome($0) },
             shown: { ($0.snapshot?.researchPage?.queue.count ?? 0) > 2 }),
    TourPage("research-technology", save: midGame, open: { game in
        await queueSome(game)
        if let tech = first(.locked, game) { game.openTech(tech) }
    }, shown: { $0.snapshot?.researchPage?.open?.needs.isEmpty == false }),
]
