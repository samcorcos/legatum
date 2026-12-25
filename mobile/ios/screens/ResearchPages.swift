// The Research page for the screenshot tour (Pages.swift says what each line holds): a new game with nothing chosen, a
// queue in the middle of a game, a technology that needs others first, and a research goal with a long name, over a
// queue and with none; Remove beside Research first; then late games: nothing queued with whole eras known, long names
// and three-digit turns, a date after the last turn, research paused by a Treatise, and the technology the advisor rings.
private let midGame = "p894-rects-t36.current.legatum"
private let lateGame = "lists-long.current.legatum"
private let treatise = "p892-blue-rects-t117.current.legatum"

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

@MainActor private func openPage(_ game: NativeGame) async {
    game.openResearch()
    await game.wait { game.snapshot?.researchPage != nil }
}

/// Queue `tech` and all it needs, behind what is queued.
@MainActor private func queue(_ tech: String, _ game: NativeGame) async {
    await openPage(game)
    game.queueTech(tech)
    await game.wait { game.snapshot?.researchPage?.queue.contains { $0.tech == tech } == true }
}

/// Take everything out of the queue, the last first.
@MainActor private func emptyQueue(_ game: NativeGame) async {
    await openPage(game)
    while let last = game.snapshot?.researchPage?.queue.last?.tech {
        let before = game.snapshot?.researchPage?.queue.count ?? 0
        game.removeTech(last)
        await game.wait { (game.snapshot?.researchPage?.queue.count ?? 0) < before }
        guard (game.snapshot?.researchPage?.queue.count ?? 0) < before else { return }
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
    // The goal's row is the last of the page.
    TourPage("research-goal-set", save: midGame, open: { game in
        game.openResearch()
        await game.wait { game.snapshot?.researchPage != nil }
        game.openResearchGoal()
        await game.wait { game.snapshot?.economy?.goalTechs != nil }
        // Choosing puts the list away.
        game.researchGoal("MilitaryEngineering")
        await game.wait { game.snapshot?.economy?.researchGoal != nil }
        await scrollPageToEnd()
    }, shown: { $0.snapshot?.researchPage != nil && $0.snapshot?.economy?.researchGoal != nil }),
    TourPage("research-heading", save: midGame, open: { game in
        game.deselect()
        await emptyQueue(game)
        game.openResearchGoal()
        await game.wait { game.snapshot?.economy?.goalTechs != nil }
        game.researchGoal("MilitaryEngineering")
        // The goal fills the queue, so the advisor names no other technology.
        await game.wait { game.snapshot?.researchPage?.headingFor != nil && game.ringed == nil }
        // The list had gone to the advisor's pick before the goal was set: back to the top, where the goal's card is.
        await scrollPage(toEnd: false)
    }, shown: { $0.snapshot?.researchPage?.headingFor != nil && $0.snapshot?.advisor == nil }),
    TourPage("research-late", save: lateGame, open: { await emptyQueue($0) },
             shown: { $0.snapshot?.researchPage?.queue.isEmpty == true }),
    TourPage("research-late-queue", save: lateGame, open: { await queue("Industrialization", $0) },
             shown: { $0.snapshot?.researchPage?.queue.contains { $0.tech == "Industrialization" } == true }),
    // One that needs nothing first, behind the save's queue: Research first is offered only where it can go first.
    TourPage("research-queued-technology", save: midGame, open: { game in
        await openPage(game)
        guard let tech = first(.open, game) else { return }
        await queue(tech, game)
        game.openTech(tech)
    }, shown: { $0.snapshot?.researchPage?.open?.canGoFirst == true }),
    TourPage("research-after-the-end", save: treatise, open: { game in
        await openPage(game)
        game.openTech("RecursiveAi")
    }, shown: { $0.snapshot?.researchPage?.open != nil }),
    TourPage("research-paused", save: treatise, open: { game in
        // This Age's card asks for Science.
        game.openAgePay(3)
        await game.wait { game.snapshot?.team?.agePay != nil }
        game.payAgeCard()
        await game.wait { game.snapshot?.team?.agePay == nil }
        await openPage(game)
    }, shown: { $0.snapshot?.researchPage?.paused == true }),
    TourPage("research-advised", save: midGame, open: { game in
        // A game opens with its first waiting unit selected, and the advisor would talk about that unit instead.
        game.deselect()
        await emptyQueue(game)
        await game.wait { game.ringed == "tech" }
    }, shown: { $0.snapshot?.researchPage?.advised != nil && $0.ringed == "tech" }),
]
