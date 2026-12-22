// The lists of cities and units (NativeLists.swift): with nothing to choose, waiting, and at their longest
// (`army-long` has the aircraft line, `cities-long` a lost wonder).
let listsPages: [TourPage] = [
    TourPage("cities", save: "p892-blue-rects-t117.current.legatum", open: { $0.openCities() }, shown: { $0.snapshot?.citiesPage != nil }),
    TourPage("cities-long", save: "lists-long.current.legatum", open: { $0.openCities() }, shown: { $0.snapshot?.citiesPage != nil }),
    TourPage("army", save: "p894-rects-t36.current.legatum", open: { $0.openArmy() }, shown: { $0.snapshot?.armyPage != nil }),
    TourPage("army-long", save: "lists-long.current.legatum", open: { $0.openArmy() }, shown: { $0.snapshot?.armyPage != nil }),
]
