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

/// Plates that no saved game reaches within a few turns, drawn from the words the session would send
/// (`crates/native/src/moments/plate_tests.rs` holds the coalition, the technologies and Switzerland to them).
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
         "title": "The coalition declares War on you: Rome, Mongols, Switzerland and Byzantium",
         "people": "Rome", "at": {"q": 4, "r": 4}, "lines": [], "standings": [], "unlocks": [],
         "facts": [{"icon": "ui-alert", "tone": "bad", "text": "War is in effect now."},
                   {"icon": "unit-spearman", "tone": "bad", "text": "5 Pikemen, 1 Scout · Nearest: Pikeman, 3 tiles NE of Bern"}],
         "army": [{"name": "You", "points": 1240, "mine": true}, {"name": "Rome", "points": 980, "mine": false},
                  {"name": "Mongols", "points": 1420, "mine": false},
                  {"name": "Switzerland", "points": 1115, "mine": false},
                  {"name": "Byzantium", "points": 860, "mine": false}],
         "primary": "Show on map", "action": "show", "later": "Diplomacy", "later_action": "diplomacy"}
        """) }, shown: { $0.snapshot != nil }),
    // First contact with the people whose words run longest.
    TourPage("moment-meeting-switzerland", open: { await $0.showSample("""
        {"id": 9006, "kind": "meeting", "kicker": "First contact · at Peace", "title": "Switzerland",
         "tone": "neutral", "art": "terrain/eras/ancient-1920.jpg", "people": "Switzerland",
         "at": {"q": 4, "r": 4}, "standings": [], "unlocks": [], "army": [],
         "lines": ["The Confederates greet you. Come as a guest and the passes are open. Come as an army and they are not."],
         "facts": [{"icon": "yield-gold", "tone": "good", "label": "Strength",
                    "text": "Each city earns +1 Gold for every 2 population. Every 100 Gold in their treasury earns +1 Gold a turn in interest."},
                   {"icon": "unit-spearman", "tone": "bad", "label": "Weakness",
                    "text": "Military unit upkeep is triple: 3 Gold a turn instead of 1."},
                   {"icon": "mark-move", "tone": "neutral", "text": "Their city Bern lies 6 tiles north-east of Memphis."}],
         "primary": "Continue", "action": "show"}
        """) }, shown: { $0.snapshot != nil }),
    TourPage("moment-technologies", open: { await $0.showSample("""
        {"id": 9007, "kind": "tech", "kicker": "", "title": "4 technologies", "tone": "good",
         "art": "terrain/eras/ancient-1920.jpg", "figure": {"art": "unlocks/building-maribdam-256.png", "unit": false},
         "standings": [], "facts": [], "army": [],
         "unlocks": [
             {"name": "Masonry", "text": "Unlocks Marib Dam · 1 more",
              "picture": {"art": "unlocks/building-maribdam-128.png", "icon": "building-maribdam"}},
             {"name": "Sailing", "text": "Units can embark onto Coast",
              "picture": {"art": "unlocks/effect-sailing-128.png", "icon": "effect-insight"}},
             {"name": "Currency", "text": "Unlocks Market",
              "picture": {"art": "unlocks/building-market-128.png", "icon": "building-market"}}],
         "lines": ["No research is set.", "1 more technology in the turn report."],
         "primary": "Choose research", "action": "research", "later": "Later"}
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
