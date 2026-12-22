import UIKit

// A city's choices that take a tile, for the screenshot tour (Pages.swift says what each line holds): the end of an idle
// city's list, with four wonders and two improvements that can each stand on several tiles, then the city page and the
// list once a wonder is being built on a tile the list did not suggest.
private let wonders = "p892-sea-rect-t141-air.current.legatum"
private let idleCity: UInt32 = 14

/// Down to the end of the list, once it has slid in.
@MainActor private func scrollToEnd() async {
    try? await Task.sleep(nanoseconds: 1_000_000_000)
    let windows = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap(\.windows)
    guard let list = windows.compactMap({ longest(in: $0) }).first else { return }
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
    await game.wait { game.snapshot?.picker != nil }
    guard let picker = game.snapshot?.picker, let row = picker.rows.last(where: { $0.sites.count > 1 }),
          let site = row.sites.last else { return }
    game.choose(site.item, in: picker)
    await game.wait { game.snapshot?.cityPage?.making?.place == site.place }
}

let buildPages: [TourPage] = [
    TourPage("production-tiles", save: wonders, open: { game in
        game.openCity(idleCity)
        game.openProduction(idleCity)
        await game.wait { game.snapshot?.picker != nil }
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
]
