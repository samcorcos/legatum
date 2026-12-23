import UIKit

// The Production page for the screenshot tour (Pages.swift says what each line holds): a city with a queue, a unit's
// details over it, a wonder that can stand on several tiles, the city page once that wonder is being built on a tile the
// list did not suggest, and a long list opened on the row the advisor names.
private let midGame = "p894-rects-t36.current.legatum"
private let wonders = "p892-sea-rect-t141-air.current.legatum"
private let idleCity: UInt32 = 14
private let longList = "lists-long.current.legatum"
private let advisedCity: UInt32 = 5

@MainActor private func openProduction(_ city: UInt32, _ game: NativeGame) async {
    game.openProduction(city)
    await game.wait { game.snapshot?.productionPage?.city == city }
}

/// Three builds behind the one in hand, a unit twice among them.
@MainActor private func queueSome(_ game: NativeGame) async {
    let city = game.firstCity
    await openProduction(city, game)
    guard let page = game.snapshot?.productionPage else { return }
    let ready = page.rows.indices.filter { page.cards[$0].state == .ready && page.cards[$0].price != nil }.map { page.rows[$0].item }
    guard let first = ready.first, let last = ready.last else { return }
    if page.now == nil {
        game.build(first, in: city)
        await game.wait { game.snapshot?.productionPage == nil }
        await openProduction(city, game)
    }
    for item in [first, last, first] {
        let before = game.snapshot?.productionPage?.queue.count ?? 0
        game.queueBuild(item)
        await game.wait { (game.snapshot?.productionPage?.queue.count ?? 0) > before }
    }
}

/// The details of the last wonder that can stand on several tiles.
@MainActor private func openWonder(_ game: NativeGame) async {
    game.openCity(idleCity)
    await openProduction(idleCity, game)
    guard let row = game.snapshot?.productionPage?.rows.last(where: { $0.sites.count > 1 }) else { return }
    game.openBuild(row.item)
    await game.wait { game.snapshot?.productionPage?.open != nil }
}

/// What the open page's build can stand on.
@MainActor private func openSites(_ game: NativeGame) -> [BuildSite] {
    guard let page = game.snapshot?.productionPage, let open = page.open else { return [] }
    return page.rows[open.row].sites
}

let buildPages: [TourPage] = [
    TourPage("production-queue", save: midGame, open: { await queueSome($0) },
             shown: { ($0.snapshot?.productionPage?.queue.count ?? 0) > 1 }),
    TourPage("production-unit", save: midGame, open: { game in
        await queueSome(game)
        if let unit = game.snapshot?.productionPage?.groups.first(where: { $0.title == "Units" })?.rows.first,
           let item = game.snapshot?.productionPage?.rows[unit].item { game.openBuild(item) }
    }, shown: { $0.snapshot?.productionPage?.open != nil }),
    TourPage("production-tiles", save: wonders, open: { await openWonder($0) }, shown: { openSites($0).count > 1 }),
    TourPage("city-building-wonder", save: wonders, open: { game in
        await openWonder(game)
        guard let site = openSites(game).last else { return }
        game.build(site.item, in: idleCity)
        await game.wait { game.snapshot?.cityPage?.making?.place == site.place }
    }, shown: { $0.snapshot?.productionPage == nil && $0.snapshot?.cityPage?.making?.place != nil }),
    TourPage("production-advised", save: longList, open: { game in
        // A game opens with its first waiting unit selected, and the advisor would talk about that unit instead.
        game.deselect()
        await openProduction(advisedCity, game)
        await game.wait { game.advisedRow != nil }
    }, shown: { $0.snapshot?.productionPage != nil && $0.advisedRow != nil }),
]
