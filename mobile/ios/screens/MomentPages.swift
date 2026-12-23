import SwiftUI

// The game's full-screen moments, for the screenshot tour (ScreenTour.swift, run.sh). Each is found by playing a saved
// game on until its kind comes up. Only the screenshot job compiles this file: it is not part of the app.
let momentPages: [TourPage] = [
    TourPage("moment-age", save: "p892-sea-rect-t141.current.legatum", open: { await $0.playTo("age") },
             shown: { $0.snapshot?.moment?.kind == "age" }),
    TourPage("moment-city-lost", save: "p893-unseen-attacker-2119.current.legatum", open: { await $0.playTo("city_lost") },
             shown: { $0.snapshot?.moment?.kind == "city_lost" }),
    TourPage("moment-war", save: "p893-unseen-attacker-2119.current.legatum", open: { await $0.playTo("war") },
             shown: { $0.snapshot?.moment?.kind == "war" }),
    TourPage("moment-tech", open: { await $0.playTo("tech") }, shown: { $0.snapshot?.moment?.kind == "tech" }),
    TourPage("moment-meeting", open: { game in
        await game.playTo("meeting")
        // Its film plays first: this is the plate behind it.
        if let moment = game.snapshot?.moment {
            ScreenTourScene.show(MomentPlate(moment: moment, waiting: game.snapshot?.momentsWaiting ?? 0, game: game))
        }
    }, shown: { $0.snapshot?.moment?.kind == "meeting" }),
]

@MainActor
private extension NativeGame {
    /// Play until a moment of this kind is on screen, 8 turns at most, putting away the others.
    func playTo(_ kind: String) async {
        for _ in 0..<8 {
            await playTurn()
            while let moment = snapshot?.moment {
                if moment.kind == kind { return }
                send(["m": "dismiss_moment"])
                guard await wait({ self.snapshot?.moment?.id != moment.id }) else { return }
            }
        }
    }
}
