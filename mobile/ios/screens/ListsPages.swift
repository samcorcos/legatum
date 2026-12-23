// The lists of cities and units (NativeLists.swift): with nothing to choose, waiting, and at their longest
// (`army-long` has the aircraft line, `cities-long` a lost wonder).
let listsPages: [TourPage] = [
    TourPage("cities", save: "p892-blue-rects-t117.current.legatum", open: { $0.openCities() }, shown: { $0.snapshot?.citiesPage != nil }),
    TourPage("cities-long", save: "lists-long.current.legatum", open: { $0.openCities() }, shown: { $0.snapshot?.citiesPage != nil }),
    // Back from the last city's page: its row is in view, below the first screen at 320 pt.
    TourPage("cities-back", save: "lists-long.current.legatum", open: { await $0.backToCities() },
             shown: { $0.snapshot?.citiesPage?.at != nil }),
    TourPage("army", save: "p894-rects-t36.current.legatum", open: { $0.openArmy() }, shown: { $0.snapshot?.armyPage != nil }),
    TourPage("army-long", save: "lists-long.current.legatum", open: { $0.openArmy() }, shown: { $0.snapshot?.armyPage != nil }),
]

extension NativeGame {
    /// The list of cities after its last city's page was opened from it and closed.
    @MainActor
    func backToCities() async {
        openCities()
        await wait { self.snapshot?.citiesPage != nil }
        guard let last = snapshot?.citiesPage?.rows.last else { return }
        openCity(last.id)
        await wait { self.snapshot?.cityPage?.fromList == true }
        closePage()
    }
}
