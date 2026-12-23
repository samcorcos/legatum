import UIKit

// A city's choices that take a tile, for the screenshot tour (Pages.swift says what each line holds): the end of an idle
// city's list, with four wonders and two improvements that can each stand on several tiles, then the city page and the
// list once a wonder is being built on a tile the list did not suggest. Last, a list whose advised row is far down.
private let wonders = "p892-sea-rect-t141-air.current.legatum"
private let idleCity: UInt32 = 14
private let longList = "lists-long.current.legatum"
private let advisedCity: UInt32 = 5

/// The list on the screen.
@MainActor private func openList() -> UIScrollView? {
    let windows = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap(\.windows)
    return windows.compactMap { longest(in: $0) }.first
}

/// Down to the end of the list, once it has slid in.
@MainActor private func scrollToEnd() async {
    try? await Task.sleep(nanoseconds: 1_000_000_000)
    guard let list = openList() else { return }
    for _ in 0..<6 {
        list.setContentOffset(CGPoint(x: 0, y: list.contentSize.height - list.bounds.height), animated: false)
        try? await Task.sleep(nanoseconds: 500_000_000) // rows are laid out, and measured, as they come into view
    }
}

/// The scrolling view with the most below its fold.
@MainActor private func longest(in view: UIView) -> UIScrollView? {
    let below = { (scroll: UIScrollView) in scroll.contentSize.height - scroll.bounds.height }
    let found = ([view as? UIScrollView] + view.subviews.map { longest(in: $0) }).compactMap { $0 }
    return found.filter { below($0) > 0 }.max { below($0) < below($1) }
}

/// Build the last wonder on the last tile it lists.
@MainActor private func buildWonderElsewhere(_ game: NativeGame) async {
    game.openCity(idleCity)
    game.openProduction(idleCity)
    await game.wait { game.snapshot?.picker != nil && !game.isSettling }
    guard let picker = game.snapshot?.picker, let row = picker.rows.last(where: { $0.sites.count > 1 }),
          let site = row.sites.last else { return }
    game.choose(site.item, in: picker)
    await game.wait { game.snapshot?.cityPage?.making?.place == site.place }
}

/// Open the list of the city the advisor has a build for, and let the advised row come into view by itself.
@MainActor private func openAdvised(_ game: NativeGame) async {
    game.openProduction(advisedCity)
    await game.wait { game.snapshot?.picker != nil && game.advisedRow != nil }
}

/// The advised row is far down, and nothing but the advice moved the list to it.
@MainActor private func cameToAdvised(_ game: NativeGame) -> Bool {
    (game.advisedRow ?? 0) > 5 && (openList()?.contentOffset.y ?? 0) > 0
}

let buildPages: [TourPage] = [
    TourPage("production-tiles", save: wonders, open: { game in
        game.openCity(idleCity)
        game.openProduction(idleCity)
        // The advisor's row comes into view when its advice arrives: before the scroll, not after it.
        await game.wait { game.snapshot?.picker != nil && game.advisedRow != nil }
        await scrollToEnd()
    }, shown: { $0.snapshot?.picker?.rows.contains { $0.sites.count > 1 } == true }),
    TourPage("city-building-wonder", save: wonders, open: { await buildWonderElsewhere($0) },
             shown: { $0.snapshot?.picker == nil && $0.snapshot?.cityPage?.making?.place != nil }),
    TourPage("production-tile-chosen", save: wonders, open: { game in
        await buildWonderElsewhere(game)
        game.openProduction(idleCity)
        await game.wait { game.snapshot?.picker != nil }
        await scrollToEnd()
    }, shown: { $0.snapshot?.picker?.current != nil }),
    // The list opens on the advised row, the eighth: below the fold over the map, then as the city's page, where a tall
    // phone may show it without scrolling.
    TourPage("production-advised-sheet", save: longList, open: { game in
        // A game opens with its first waiting unit selected, and the advisor would talk about that unit instead.
        game.deselect()
        await openAdvised(game)
    }, shown: { cameToAdvised($0) }),
    TourPage("production-advised-page", save: longList, open: { game in
        game.openCity(advisedCity)
        await openAdvised(game)
    }, shown: { cameToAdvised($0) && $0.snapshot?.cityPage != nil }),
]
