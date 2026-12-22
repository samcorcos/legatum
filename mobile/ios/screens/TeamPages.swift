// Your team and Age cards paid later (NativeTeam.swift) for the screenshot tour (Pages.swift says what each line holds).
// The race with an Age card that can be paid under your own row, and that card's Pay page. No fixture save has a
// living teammate mid-game yet, so the teammate's page is not toured.
let teamPages: [TourPage] = [
    TourPage("race-age-card", save: "p892-blue-rects-t117.current.legatum", open: { $0.openRivals() },
             shown: { $0.snapshot?.rivals?.ageCard != nil }),
    TourPage("age-pay", save: "p892-blue-rects-t117.current.legatum", open: { $0.openRivals(); $0.openAgePay(4) },
             shown: { $0.snapshot?.team?.agePay != nil }),
]
