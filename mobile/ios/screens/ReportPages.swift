import SwiftUI
import UIKit

// The turn report and the end-of-turn lines, for the screenshot tour (ScreenTour.swift, run.sh). Only the screenshot job
// compiles this file: it is not part of the app.
let reportPages: [TourPage] = [
    TourPage("report-sections", save: "p892-sea-rect-t141.current.legatum", open: { await $0.playTurns(1); $0.openReport() }, shown: { $0.snapshot?.report != nil }),
    TourPage("report-war", save: "p893-unseen-attacker-2119.current.legatum", open: { await $0.playTurns(2); $0.openReport() }, shown: { $0.snapshot?.report != nil }),
    TourPage("report-war-end", save: "p893-unseen-attacker-2119.current.legatum", open: { await $0.playTurns(2); $0.openReport(); await $0.scrollToEnd() }, shown: { $0.snapshot?.report != nil }),
    TourPage("report-city-lost", save: "p893-unseen-attacker-2119.current.legatum", open: { await $0.playTurns(3); $0.openReport() }, shown: { $0.snapshot?.report != nil }),
    TourPage("report-world", save: "p894-rects-t36.current.legatum", open: { await $0.playTurns(1); $0.openReport(); await $0.scrollToEnd() }, shown: { $0.snapshot?.report != nil }),
    TourPage("report-row-open", save: "p892-blue-rects-t117.current.legatum", open: { await $0.playTurns(1); $0.openReport(); await $0.showOpenRow() }, shown: { _ in openRow }),
    TourPage("turn-summary", save: "p893-unseen-attacker-2119.current.legatum", open: { await $0.holdSummary() }, shown: { _ in heldSummary }),
    TourPage("turn-summary-long", save: "p892-blue-rects-t117.current.legatum", open: { await $0.holdSummary() }, shown: { _ in heldSummary }),
    // The widest unit tray, four orders and More, on the map: it must fit a 320 pt screen.
    TourPage("unit-five-orders", save: "p893-unseen-attacker-2119.current.legatum", map: true, open: { await $0.playTurns(2) },
             shown: { $0.snapshot?.selected?.actions?.count == 4 && $0.snapshot?.selected?.more?.isEmpty == false }),
]

@MainActor private var heldSummary = false
@MainActor private var openRow = false

@MainActor
private extension NativeGame {
    /// End turns, putting away the game moments, which cover every page.
    func playTurns(_ count: Int) async {
        for _ in 0..<count {
            await playTurn()
            while let moment = snapshot?.moment {
                send(["m": "dismiss_moment"])
                guard await wait({ self.snapshot?.moment?.id != moment.id }) else { return }
            }
        }
    }

    /// End a turn and keep the screen as it looks while the summary is up: it leaves after 4 seconds, before the tour
    /// takes its picture. The map's paintings get their time first.
    func holdSummary() async {
        try? await Task.sleep(nanoseconds: 15_000_000_000)
        await playTurns(1)
        try? await Task.sleep(nanoseconds: 500_000_000)
        guard !summary.isEmpty, let window = tourWindow, let still = window.snapshotView(afterScreenUpdates: false) else { return }
        window.addSubview(still)
        heldSummary = true
    }

    /// The report with its first long row open, which only a tap does.
    func showOpenRow() async {
        await wait { self.snapshot?.report != nil }
        guard let snapshot, let report = snapshot.report else { return }
        for (part, section) in report.sections.enumerated() {
            guard let row = section.rows.firstIndex(where: { $0.more != nil }) else { continue }
            ScreenTourScene.show(ReportPage(report: report, snapshot: snapshot, game: self, opened: ["\(part).\(row)"]))
            openRow = true
            return
        }
    }

    func scrollToEnd() async {
        await wait { self.snapshot?.report != nil }
        try? await Task.sleep(nanoseconds: 1_000_000_000)
        guard let window = tourWindow, let list = scrollView(in: window) else { return }
        let end = list.contentSize.height + list.adjustedContentInset.bottom - list.bounds.height
        list.setContentOffset(CGPoint(x: 0, y: max(end, -list.adjustedContentInset.top)), animated: false)
    }

    var tourWindow: UIWindow? {
        UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.windows.first }.first
    }

    func scrollView(in view: UIView) -> UIScrollView? {
        view as? UIScrollView ?? view.subviews.lazy.compactMap { self.scrollView(in: $0) }.first
    }
}
