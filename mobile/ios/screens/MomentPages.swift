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

/// Plates that no saved game reaches within a few turns, drawn from the words the session would send.
let momentSamplePages: [TourPage] = [
    // A war with a technology waiting behind it: the filled button reads Continue and counts it, and × closes all.
    TourPage("moment-war-waiting", open: { await $0.showSample("""
        {"id": 9003, "kind": "war", "kicker": "Declaration of war", "title": "Rome declares war on you", "tone": "bad",
         "people": "Rome", "at": {"q": 4, "r": 4}, "lines": [], "standings": [], "unlocks": [],
         "facts": [{"icon": "ui-alert", "tone": "bad", "text": "War is in effect now."},
                   {"icon": "unit-spearman", "tone": "bad", "text": "5 Pikemen, 1 Scout · Nearest: Pikeman, 3 tiles NE of Bern"}],
         "army": [{"name": "You", "points": 1240, "mine": true}, {"name": "Rome", "points": 980, "mine": false}],
         "primary": "Continue", "action": "show"}
        """, waiting: 1) }, shown: { $0.snapshot != nil }),
    // Four empires on one plate, the longest a war gets.
    TourPage("moment-coalition", open: { await $0.showSample("""
        {"id": 9004, "kind": "war", "kicker": "Declaration of war", "tone": "bad",
         "title": "The coalition declares War on you: Rome, the Mongols, Switzerland and Byzantium",
         "people": "Rome", "at": {"q": 4, "r": 4}, "lines": [], "standings": [], "unlocks": [],
         "facts": [{"icon": "ui-alert", "tone": "bad", "text": "War is in effect now."},
                   {"icon": "unit-spearman", "tone": "bad", "text": "5 Pikemen, 1 Scout · Nearest: Pikeman, 3 tiles NE of Bern"}],
         "army": [{"name": "You", "points": 1240, "mine": true}, {"name": "Rome", "points": 980, "mine": false},
                  {"name": "Mongols", "points": 1420, "mine": false},
                  {"name": "Switzerland", "points": 1115, "mine": false},
                  {"name": "Byzantium", "points": 860, "mine": false}],
         "primary": "Show on map", "action": "show", "later": "Diplomacy", "later_action": "diplomacy"}
        """) }, shown: { $0.snapshot != nil }),
    TourPage("moment-alliance-ended", open: { await $0.showSample("""
        {"id": 9005, "kind": "alliance_ended", "kicker": "Alliance ended", "title": "Alliance ended with Rome",
         "tone": "neutral", "people": "Rome", "lines": [], "standings": [], "unlocks": [], "army": [],
         "facts": [{"icon": "fortify", "tone": "neutral",
                    "text": "Both teams return to Peace from turn 48, unless a separate War began."},
                   {"icon": "fortify", "tone": "neutral",
                    "text": "Shared sight and border passage stop unless a separate treaty grants them."}],
         "primary": "Continue", "later": "Diplomacy", "later_action": "diplomacy"}
        """) }, shown: { $0.snapshot != nil }),
]

@MainActor
private extension NativeGame {
    func showSample(_ json: String, waiting: Int = 0) async {
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        guard let moment = try? decoder.decode(MomentInfo.self, from: Data(json.utf8)) else { return }
        ScreenTourScene.show(MomentPlate(moment: moment, waiting: waiting, game: self))
    }
}
