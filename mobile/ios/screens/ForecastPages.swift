// The forecast for the screenshot tour (Pages.swift says what each line holds): a Spartan Hoplite's attack on the
// Spearman beside it, the page "Why?" opens on it, and the Declare War page of an attack on a city at Peace.
let forecastPages: [TourPage] = [
    TourPage("forecast", save: "p894-rects-t36.current.legatum", map: true,
             open: { await $0.tapTarget(16, q: 15, r: 17) }, shown: { $0.snapshot?.preview?.forecast?.them != nil }),
    TourPage("forecast-why", save: "p894-rects-t36.current.legatum",
             open: { await $0.tapTarget(16, q: 15, r: 17); ForecastWhyState.shared.open = $0.snapshot?.preview?.forecast },
             shown: { $0.snapshot?.preview?.forecast != nil && ForecastWhyState.shared.open == $0.snapshot?.preview?.forecast }),
    TourPage("forecast-war-city", open: { await $0.tapTarget(3, q: 29, r: 22) },
             shown: { $0.snapshot?.warPrompt?.forecast?.them != nil }),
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
}
