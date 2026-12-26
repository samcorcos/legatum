import SwiftUI

// End-of-turn summary with falling cities (own and teammate's) and a rival's victory hold, for the screenshot tour
// (ScreenTour.swift, run.sh). Only the screenshot job compiles this file: it is not part of the app.
let summaryPages: [TourPage] = [
    TourPage("turn-summary-hold", save: "p893-unseen-attacker-2119.current.legatum", map: true,
             open: { await $0.showSummaryHold() }, shown: { _ in SummaryCases.shown }),
]

@MainActor
private enum SummaryCases {
    static var shown = false
}

@MainActor
private extension NativeGame {
    /// Show the end-of-turn summary plaque over the live map with your falling city, a teammate's falling city, and a
    /// rival's victory hold simultaneously — the lines `crates/native/src/report.rs` always keeps in the summary (#2533).
    func showSummaryHold() async {
        deselect()
        await wait { self.snapshot != nil && self.snapshot?.selected == nil }
        guard let snapshot else { return }
        let lines = [
            SummaryLine(text: "Basel was attacked: 200 → 0 health by 2 Spearmen from Sparta, and it is at 0 health", tone: "bad"),
            SummaryLine(text: "Rome's city Antium was attacked: 200 → 0 health by 2 Spearmen from Sparta, and it is at 0 health", tone: "bad"),
            SummaryLine(text: "The Aztecs reached 10 VP and must hold it for 10 turns to win", tone: "bad"),
        ]
        ScreenTourScene.show(SummaryHoldPreview(snapshot: snapshot, lines: lines, game: self))
        SummaryCases.shown = true
    }
}

private struct SummaryHoldPreview: View {
    let snapshot: Snapshot
    let lines: [SummaryLine]
    @ObservedObject var game: NativeGame

    var body: some View {
        ZStack {
            MapView(game: game)
                .ignoresSafeArea()
            VStack(spacing: 8) {
                TopBar(snapshot: snapshot, game: game)
                TurnSummary(lines: lines, open: {})
                Spacer(minLength: 0)
                MapToolsFoot(snapshot: snapshot, game: game, tool: .constant(nil)) {
                    Foot(snapshot: snapshot, game: game)
                }
            }
            .padding(.horizontal, 8)
            .padding(.bottom, 4)
        }
    }
}
