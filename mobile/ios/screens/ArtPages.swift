import SwiftUI
import UIKit

// The paintings on the city page and the pickers, for the screenshot tour (Pages.swift says what each line holds): Egypt,
// whose builds cost Food, a city down to its buildings, and the list of free technologies.
let artPages: [TourPage] = [
    TourPage("city-egypt", save: nil, open: { await $0.playAsEgypt() },
             shown: { $0.snapshot?.cityPage?.making?.unit == "food" }),
    TourPage("production-egypt", save: nil, open: { game in
        await game.playAsEgypt()
        game.openProduction(game.firstCity)
    }, shown: { $0.snapshot?.productionPage?.cards.contains { $0.price?.unit == "food" } == true }),
    TourPage("city-buildings", save: "p892-sea-rect-t141.current.legatum", open: { game in
        game.openCity(game.firstCity)
        await game.wait { game.snapshot?.cityPage != nil }
        await scrollPageToEnd()
    }, shown: { $0.snapshot?.cityPage?.buildings.isEmpty == false }),
    TourPage("free-techs", open: { await $0.showFreeTechs() }, shown: { $0.snapshot?.economy?.goalTechs != nil }),
]

@MainActor
private extension NativeGame {
    /// No save here has an Egyptian player: start a game as Egypt, which has its capital from the first turn, and build in it for a turn.
    func playAsEgypt() async {
        setup.reset(faction: "Egypt")
        newGame()
        await wait { self.screen == .game && !self.busy }
        await wait { self.snapshot?.cities.isEmpty == false }
        openProduction(firstCity)
        await wait { self.snapshot?.productionPage != nil && !self.isSettling }
        guard let page = snapshot?.productionPage,
              let at = page.cards.firstIndex(where: { $0.state == .ready && $0.price != nil }) else { return }
        build(page.rows[at].item, in: page.city)
        await wait { self.snapshot?.productionPage == nil }
        await playTurn()
        openCity(firstCity)
        await wait { self.snapshot?.cityPage != nil }
    }

    /// No save here has free technologies to choose: the page itself, listing technologies of the research goal's list.
    func showFreeTechs() async {
        openResearchGoal()
        await wait { self.snapshot?.economy?.goalTechs != nil }
        guard let snapshot, let techs = snapshot.economy?.goalTechs else { return }
        let rows = techs.prefix(8).enumerated().map { index, tech in
            GoalFreeTechRow(tech: tech.tech, name: tech.name, era: tech.era, eraName: tech.eraName,
                            state: index == 1 ? "chosen" : "open")
        }
        let free = GoalFreeTechs(from: "From Athens", target: 1, chosen: rows.filter { $0.state == "chosen" }.map(\.tech),
                                 rows: rows, later: 12)
        ScreenTourScene.show(GoalFreeTechPage(free: free, snapshot: snapshot, game: self))
    }
}

/// Down to the end of the page, once it has slid in.
@MainActor func scrollPageToEnd() async { await scrollPage(toEnd: true) }

/// To the end of the page or back to its top, once it has slid in.
@MainActor func scrollPage(toEnd: Bool) async {
    try? await Task.sleep(nanoseconds: 1_000_000_000)
    let windows = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap(\.windows)
    guard let page = windows.compactMap({ longest(in: $0) }).first else { return }
    page.setContentOffset(CGPoint(x: 0, y: toEnd ? max(0, page.contentSize.height - page.bounds.height) : 0), animated: false)
}

/// The scrolling view with the most below its fold.
@MainActor private func longest(in view: UIView) -> UIScrollView? {
    let below = { (scroll: UIScrollView) in scroll.contentSize.height - scroll.bounds.height }
    let found = ([view as? UIScrollView] + view.subviews.map { longest(in: $0) }).compactMap { $0 }
    return found.filter { below($0) > 0 }.max { below($0) < below($1) }
}
