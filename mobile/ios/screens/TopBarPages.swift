// The top bar and the turn button (TopBar.swift, TurnFoot.swift) for the screenshot tour (Pages.swift says what each line
// holds): a city under attack late in a game, and where the Gold comes from.
let topBarPages: [TourPage] = [
    TourPage("top-bar-alarm", save: "p893-unseen-attacker-2119.current.legatum", map: true, open: { $0.deselect() },
             shown: { $0.snapshot?.world?.alarms.isEmpty == false && $0.snapshot?.selected == nil }),
    TourPage("gold", save: "p892-blue-rects-t117.current.legatum", open: { $0.openGold() },
             shown: { $0.snapshot?.top?.goldPage != nil }),
]
