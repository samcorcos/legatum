// The unit page for the screenshot tour (Pages.swift says what each line holds): a Hoplite with a promotion waiting, and
// a ranged unit, which has all five figures.
let unitPages: [TourPage] = [
    TourPage("unit-page", open: { $0.unitOrder("page") }, shown: { $0.snapshot?.unitPage != nil }),
    TourPage("unit-page-ranged", save: "p892-blue-rects-t117.current.legatum",
             open: { $0.selectUnit(82); $0.unitOrder("page") }, shown: { $0.snapshot?.unitPage?.tiles.count == 5 }),
]
