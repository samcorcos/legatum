// Supply (NativeSupply.swift) for the screenshot tour (Pages.swift says what each line holds): a supply you lack,
// and one at work with builds in progress holding some.
let supplyPages: [TourPage] = [
    TourPage("supply-missing", save: "p892-blue-rects-t117.current.legatum", open: { $0.openSupply("Iron") },
             shown: { $0.snapshot?.supply?.page != nil }),
    TourPage("supply", save: "p893-unseen-attacker-2119.current.legatum", open: { $0.openSupply("Iron") },
             shown: { $0.snapshot?.supply?.page != nil }),
]
