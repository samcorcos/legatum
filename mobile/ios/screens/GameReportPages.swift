// The end of a game and its report for the screenshot tour (Pages.swift says what each line holds).
private let finishedGame = "postgame-swiss-win-t203.current.legatum"

@MainActor private func openGameReport(_ game: NativeGame, on part: GameReportPart) {
    GameReportPart.opening = part
    if let end = game.snapshot?.moment { game.momentPrimary(end) }
}

let gameReportPages: [TourPage] = [
    // Shown again, so the plate comes without its film.
    TourPage("game-end", save: finishedGame, open: { game in
        if let end = game.snapshot?.moment { game.momentLater(end) }
        game.momentShowEnd()
    }, shown: { $0.snapshot?.moment?.replay == true }),
    TourPage("game-report", save: finishedGame, open: { openGameReport($0, on: .summary) },
             shown: { $0.snapshot?.gameReport != nil && $0.snapshot?.moment == nil }),
    TourPage("game-report-time", save: finishedGame, open: { openGameReport($0, on: .time) },
             shown: { $0.snapshot?.gameReport != nil && $0.snapshot?.moment == nil }),
    TourPage("game-report-battles", save: finishedGame, open: { openGameReport($0, on: .battles) },
             shown: { $0.snapshot?.gameReport != nil && $0.snapshot?.moment == nil }),
]
