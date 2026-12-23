// The forecast for the screenshot tour (Pages.swift says what each line holds): the strip over the map, the page "Why?"
// opens on it, and the Declare War page. `siege-constantinople` is a walled city with four of your units round it.
private let siege = "siege-constantinople.current.legatum"

let forecastPages: [TourPage] = [
    TourPage("forecast", save: "p894-rects-t36.current.legatum", map: true,
             open: { await $0.tapTarget(16, q: 15, r: 17) }, shown: { $0.snapshot?.preview?.forecast?.them != nil }),
    TourPage("forecast-spearmen", save: siege, map: true,
             open: { await $0.tapTarget(16, q: 15, r: 17) }, shown: { $0.snapshot?.preview?.forecast?.them?.name == "Spearman" }),
    TourPage("forecast-ranged", save: "p892-blue-rects-t117.current.legatum", map: true,
             open: { await $0.tapTarget(82, q: 2, r: 28) }, shown: { $0.snapshot?.preview?.ranged == true }),
    // A Crossbowman at Constantinople: the Walls take the whole shot, so the city's health stays as it was.
    TourPage("forecast-walls", save: siege, map: true,
             open: { await $0.tapTarget(32, q: 17, r: 16) }, shown: { $0.snapshot?.preview?.forecast?.them?.walls != nil }),
    TourPage("forecast-later", save: "p894-rects-t36.current.legatum", map: true,
             open: { await $0.tapTarget(25, q: 17, r: 16) }, shown: { $0.snapshot?.preview?.forecast?.mark == .later }),
    // Three attacks on one city, which falls: the strip with its warning, then every number behind it.
    TourPage("forecast-capture", save: siege, map: true, open: { await $0.threeAttacks() },
             shown: { $0.snapshot?.preview?.forecast?.warn != nil }),
    TourPage("forecast-why", save: siege,
             open: { game in
                 await game.threeAttacks()
                 // The page itself: a full-screen cover would take the whole Simulator, not the smaller phone's frame.
                 guard let forecast = game.snapshot?.preview?.forecast else { return }
                 ScreenTourScene.show(ForecastWhyPage(forecast: forecast) {})
             },
             shown: { $0.snapshot?.preview?.forecast?.why.block != nil }),
    TourPage("forecast-war-city", open: { await $0.tapTarget(3, q: 29, r: 22) },
             shown: { $0.snapshot?.warPrompt?.forecast?.them != nil }),
    TourPage("forecast-war-later", save: "lists-long.current.legatum", open: { await $0.tapTarget(116, q: 23, r: 3) },
             shown: { $0.snapshot?.warPrompt?.confirm == "Declare War and move" }),
]

@MainActor
private extension NativeGame {
    /// Selects one of your units and taps the tile, as a finger on the map would.
    func tapTarget(_ unit: UInt32, q: Int, r: Int) async {
        selectUnit(unit)
        await wait { self.snapshot?.selected?.id == unit }
        send(["m": "tap", "hex": ["q": q, "r": r]])
        await wait { self.snapshot?.preview != nil || self.snapshot?.warPrompt != nil }
    }

    /// A shot and a charge ordered on Constantinople, and a second charge aimed at it.
    func threeAttacks() async {
        for unit: UInt32 in [32, 37] {
            await tapTarget(unit, q: 17, r: 16)
            // The foot has just changed: the tap guard ignores orders for a moment.
            await wait { !self.isSettling }
            guard let preview = snapshot?.preview else { return }
            let orders = snapshot?.orders.count ?? 0
            confirm(preview)
            await wait { (self.snapshot?.orders.count ?? 0) > orders }
        }
        await tapTarget(25, q: 17, r: 16)
    }
}
