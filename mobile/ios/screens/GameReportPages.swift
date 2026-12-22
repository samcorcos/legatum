import UIKit

// The end of a game and its report for the screenshot tour (Pages.swift says what each line holds).
/// Two teams of two; yours held 20 of 20 VP.
private let teamGame = "postgame-team-win-t302.current.legatum"
private let finishedGame = "postgame-swiss-win-t203.current.legatum"

/// `picked`: the empire whose line is picked out, by its pattern's number. `scrolled`: down to the page's end.
@MainActor private func openGameReport(_ game: NativeGame, on part: GameReportPart, picked: Int? = nil,
                                       scrolled: Bool = false) async {
    GameReportPart.opening = part
    GameReportPart.picked = picked
    if let end = game.snapshot?.moment { game.momentPrimary(end) }
    guard scrolled else { return }
    await game.wait { game.snapshot?.gameReport != nil }
    try? await Task.sleep(nanoseconds: 1_000_000_000) // the page slides in
    let windows = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap(\.windows)
    guard let page = windows.compactMap({ tallest(in: $0) }).first else { return }
    // Until the end stops moving (20 times at most): the rows it comes to are laid out, and measured, only then.
    var end: CGFloat = -1
    for _ in 0..<20 {
        let next = page.contentSize.height - page.bounds.height
        if abs(next - end) < 1, abs(page.contentOffset.y - end) < 1 { break }
        end = next
        page.setContentOffset(CGPoint(x: 0, y: end), animated: false)
        try? await Task.sleep(nanoseconds: 500_000_000)
    }
}

/// The scrolling view with the most below its fold.
@MainActor private func tallest(in view: UIView) -> UIScrollView? {
    let below = { (scroll: UIScrollView) in scroll.contentSize.height - scroll.bounds.height }
    let found = ([view as? UIScrollView] + view.subviews.map { tallest(in: $0) }).compactMap { $0 }
    return found.filter { below($0) > 0 }.max { below($0) < below($1) }
}

let gameReportPages: [TourPage] = [
    // Shown again, so the plate comes without its film.
    TourPage("game-end", save: finishedGame, open: { game in
        if let end = game.snapshot?.moment { game.momentLater(end) }
        game.momentShowEnd()
    }, shown: { $0.snapshot?.moment?.replay == true }),
    TourPage("game-report", save: finishedGame, open: { await openGameReport($0, on: .summary) },
             shown: { $0.snapshot?.gameReport != nil && $0.snapshot?.moment == nil }),
    TourPage("game-report-time", save: finishedGame, open: { await openGameReport($0, on: .time) },
             shown: { $0.snapshot?.gameReport != nil && $0.snapshot?.moment == nil }),
    TourPage("game-report-battles", save: finishedGame, open: { await openGameReport($0, on: .battles) },
             shown: { $0.snapshot?.gameReport != nil && $0.snapshot?.moment == nil }),
    TourPage("game-report-end", save: finishedGame, open: { await openGameReport($0, on: .summary, scrolled: true) },
             shown: { $0.snapshot?.gameReport != nil && $0.snapshot?.moment == nil }),
    TourPage("game-report-picked", save: finishedGame, open: { await openGameReport($0, on: .time, picked: 2) },
             shown: { $0.snapshot?.gameReport != nil && $0.snapshot?.moment == nil }),
    TourPage("game-report-battles-end", save: finishedGame, open: { await openGameReport($0, on: .battles, scrolled: true) },
             shown: { $0.snapshot?.gameReport != nil && $0.snapshot?.moment == nil }),
    TourPage("game-report-team", save: teamGame, open: { await openGameReport($0, on: .summary) },
             shown: { $0.snapshot?.gameReport != nil && $0.snapshot?.moment == nil }),
    TourPage("game-report-team-time", save: teamGame, open: { await openGameReport($0, on: .time) },
             shown: { $0.snapshot?.gameReport != nil && $0.snapshot?.moment == nil }),
]
