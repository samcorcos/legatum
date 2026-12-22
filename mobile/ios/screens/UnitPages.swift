// The unit page for the screenshot tour (Pages.swift says what each line holds).
let unitPages: [TourPage] = [
    TourPage("unit-page", open: { $0.unitOrder("page") }, shown: { $0.snapshot?.unitPage != nil }),
]
