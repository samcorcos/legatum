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
    TourPage("moment-meeting", open: { await $0.playToPlate("meeting") },
             shown: { $0.snapshot?.moment?.kind == "meeting" }),
    TourPage("moment-unit", save: "p893-zoom-scout-t34.current.legatum", open: { await $0.playToPlate("unit") },
             shown: { $0.snapshot?.moment?.kind == "unit" }),
]

@MainActor
private extension NativeGame {
    /// The plate behind a moment whose film plays first.
    func playToPlate(_ kind: String) async {
        await playTo(kind)
        if let moment = snapshot?.moment {
            ScreenTourScene.show(MomentPlate(moment: moment, waiting: snapshot?.momentsWaiting ?? 0, game: self))
        }
    }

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

/// Plates that no saved game reaches within a few turns, drawn from the words the session would send.
let momentSamplePages: [TourPage] = [
    TourPage("moment-vp", open: { await $0.showSample("""
        {"id": 9001, "kind": "vp", "kicker": "VP scored", "title": "Tribute", "tone": "good",
         "art": "terrain/eras/medieval-1920.jpg",
         "lines": ["Classical Age card. You paid 320 Gold.", "Kept for good. Nobody can take it."],
         "vp": {"have": 3, "target": 10, "fresh": 0, "gained": 1, "who": "You"},
         "next": {"title": "Treatise", "text": "Medieval Age card · Ready to pay", "worth": "1 VP"},
         "standings": [], "facts": [], "unlocks": [], "army": [], "primary": "Continue"}
        """) }, shown: { $0.snapshot != nil }),
    TourPage("moment-natural", open: { await $0.showSample("""
        {"id": 9002, "kind": "natural", "kicker": "Natural wonder discovered", "title": "Mount Fuji", "tone": "good",
         "figure": {"art": "../wonders/mount-fuji-a-512.png", "unit": false}, "at": {"q": 4, "r": 4},
         "lines": ["+50 stored Science", "The city that owns this tile gets +25% Science. It scores no VP."],
         "standings": [], "facts": [], "unlocks": [], "army": [], "primary": "Continue"}
        """) }, shown: { $0.snapshot != nil }),
]

@MainActor
private extension NativeGame {
    func showSample(_ json: String) async {
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        guard let moment = try? decoder.decode(MomentInfo.self, from: Data(json.utf8)) else { return }
        ScreenTourScene.show(MomentPlate(moment: moment, waiting: 0, game: self))
    }
}
