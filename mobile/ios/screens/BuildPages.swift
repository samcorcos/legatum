import UIKit

// The Production page for the screenshot tour (Pages.swift says what each line holds): a city with a queue, a unit's
// details over it, a wonder that can stand on several tiles, the city page once that wonder is being built on a tile the
// list did not suggest, a long list opened on the row the advisor names and that build's details, a first build that
// waits, an upgrade with what it needs first (idle and busy), a refused move, and a queue of six behind the build in hand.
private let midGame = "p894-rects-t36.current.legatum"
private let wonders = "p892-sea-rect-t141-air.current.legatum"
private let idleCity: UInt32 = 14
private let longList = "lists-long.current.legatum"
private let advisedCity: UInt32 = 5
/// Edo's Bank waits for Niter.
private let waitingCity: UInt32 = 17
/// Bern, where a Forge needs a Workshop first.
private let upgradeCity: UInt32 = 28

@MainActor private func openProduction(_ city: UInt32, _ game: NativeGame) async {
    game.openProduction(city)
    await game.wait { game.snapshot?.productionPage?.city == city && !game.isSettling }
}

/// The details of a build in the open list.
@MainActor private func openBuild(_ item: JSONValue, _ game: NativeGame) async {
    game.openBuild(item)
    await game.wait { game.snapshot?.productionPage?.open != nil && !game.isSettling }
}

/// The details of the first row that fits.
@MainActor private func openRow(_ city: UInt32, _ game: NativeGame, where fits: (PickerRow, BuildCardInfo) -> Bool) async {
    await openProduction(city, game)
    guard let page = game.snapshot?.productionPage,
          let at = page.rows.indices.first(where: { fits(page.rows[$0], page.cards[$0]) }) else { return }
    await openBuild(page.rows[at].item, game)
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
        await openBuild(item, game)
        game.queueBuild(item)
        await game.wait { (game.snapshot?.productionPage?.queue.count ?? 0) > before }
    }
}

/// The details of the last wonder that can stand on several tiles.
@MainActor private func openWonder(_ game: NativeGame) async {
    game.openCity(idleCity)
    await game.wait { game.snapshot?.cityPage != nil && !game.isSettling }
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
    TourPage("production-tiles-third", save: wonders, open: { game in
        await openWonder(game)
        let sites = openSites(game)
        guard sites.count > 2 else { return }
        game.openBuild(sites[2].item)
        await game.wait { game.snapshot?.productionPage?.open?.site == 2 }
    }, shown: { $0.snapshot?.productionPage?.open?.site == 2 }),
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
    TourPage("production-advised-build", save: longList, open: { game in
        game.deselect()
        await openProduction(advisedCity, game)
        await game.wait { game.advisedRow != nil }
        guard let at = game.advisedRow, let page = game.snapshot?.productionPage else { return }
        await openBuild(page.rows[at].item, game)
        await game.wait { game.ringed == "startBuild" }
    }, shown: { $0.snapshot?.productionPage?.open != nil && $0.ringed == "startBuild" }),
    // No save has a first build that waits for Iron: this one waits for Niter.
    TourPage("production-waiting", save: longList, open: { await openProduction(waitingCity, $0) },
             shown: { $0.snapshot?.productionPage?.now?.head == "Waiting" }),
    TourPage("production-waiting-build", save: longList, open: { game in
        await openRow(waitingCity, game) { $1.state == .ready && $1.price != nil }
    }, shown: { $0.snapshot?.productionPage?.open?.build == "Build" }),
    TourPage("production-upgrade-idle", save: midGame, open: { game in
        await openRow(game.firstCity, game) { row, _ in row.name.hasPrefix("Upgrade") }
    }, shown: { $0.snapshot?.productionPage?.open?.queue?.hasPrefix("+ Queue after") == true }),
    TourPage("production-upgrade-busy", save: wonders, open: { game in
        await openRow(upgradeCity, game) { row, _ in row.name == "Forge" }
    }, shown: { $0.snapshot?.productionPage?.open?.queue?.hasPrefix("+ Queue after") == true }),
    TourPage("production-refusal", save: wonders, open: { game in
        await openRow(upgradeCity, game) { row, _ in row.name == "Forge" }
        guard let forge = game.snapshot?.productionPage?.open else { return }
        game.queueBuild(forge.item)
        await game.wait { game.snapshot?.productionPage?.queue.last?.name == "Forge" }
        guard let last = game.snapshot?.productionPage?.queue.last else { return }
        game.raiseBuild(last.index, last.item)
        await game.wait { game.snapshot?.notice != nil }
    }, shown: { $0.snapshot?.productionPage != nil && $0.snapshot?.notice != nil }),
    TourPage("production-six-queued", open: { await openProduction($0.firstCity, $0) },
             shown: { ($0.snapshot?.productionPage?.queue.count ?? 0) >= 5 }),
]
