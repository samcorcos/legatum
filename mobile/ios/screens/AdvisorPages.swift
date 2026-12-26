import SwiftUI

// Advisor ring visibility on the map and UI controls (Issue #2548): shows the gilt map tile ring (with its outer-only
// graduated halo) and verifies that UI rings and the map tile ring hide together under World map, Lens sheet, and tile
// look — and come back cleanly once those overlays close.
let advisorPages: [TourPage] = [
    TourPage("advisor-tile-ring", map: true, once: true,
             open: { _ = await $0.openAdvisedTile() },
             shown: { $0.advice?.step?.target?.hex != nil }),
    TourPage("advisor-ring-restored", map: true, once: true,
             open: { await $0.verifyAdvisorRingRoundTrip() },
             shown: { AdvisorCases.restored && $0.advice?.step?.target?.hex != nil }),
]

@MainActor
private enum AdvisorCases {
    static var restored = false
}

@MainActor
private extension NativeGame {
    /// Advance past one-time lessons to a map-tile advisor step and centre the map on the ringed tile.
    func openAdvisedTile() async -> HexPos? {
        deselect()
        await wait { !self.busy && !self.isSettling && self.snapshot?.selected == nil && self.snapshot?.advisorPending != true }
        if snapshot?.advisor?.id == "report" {
            advisorSeen("report")
            await wait { !self.busy && self.snapshot?.advisor?.id != "report" }
        }
        if snapshot?.advisor?.id == "howToWin" {
            advisorSeen("howToWin")
            await wait { !self.busy && self.snapshot?.advisor?.id != "howToWin" }
        }
        for _ in 0..<12 {
            await wait { !self.busy && !self.isSettling && self.snapshot?.advisorPending != true }
            if snapshot?.selected?.promotion?.open == true {
                deselect()
                await wait { !self.busy && !self.isSettling && self.snapshot?.selected == nil && self.snapshot?.advisorPending != true }
            }
            if let tile = advice?.step?.target?.hex {
                focus(tile)
                return tile
            }
            guard let card = advice else { return nil }
            let prevId = card.id
            let prevStep = card.current
            if snapshot?.productionPage != nil || snapshot?.researchPage != nil {
                closePicker()
                await wait { !self.busy && self.snapshot?.productionPage == nil && self.snapshot?.researchPage == nil }
                advisorSkip(card.id)
            } else if card.acknowledge {
                advisorSeen(card.id)
            } else if card.ringed == "turn" {
                next()
                await wait { !self.busy }
                if snapshot?.productionPage != nil || snapshot?.researchPage != nil {
                    closePicker()
                    await wait { !self.busy && self.snapshot?.productionPage == nil && self.snapshot?.researchPage == nil }
                    advisorSkip(card.id)
                }
            } else {
                advisorSkip(card.id)
            }
            await wait { !self.busy && (self.advice?.id != prevId || self.advice?.current != prevStep) }
        }
        return advice?.step?.target?.hex
    }

    /// Prove that UI `ringed` and the map's advisor ring hide when World map, Lens sheet, or a tile look opens, and
    /// return cleanly when each closes.
    func verifyAdvisorRingRoundTrip() async {
        AdvisorCases.restored = false
        deselect()
        await wait { !self.busy && !self.isSettling && self.snapshot?.selected == nil && self.advice != nil }
        // 1. UI control ring ("thisTurn" on the Turn medallion): World map and Lens sheet hide it, closing restores it.
        guard let initialRinged = ringed else {
            return ScreenTourScene.log("expected initial UI ring before opening map tools")
        }
        for tool: MapTool in [.world, .lens] {
            mapTool = tool
            guard advice == nil, ringed == nil else {
                return ScreenTourScene.log("\(tool) did not hide advice/ringed")
            }
            try? await Task.sleep(nanoseconds: 300_000_000)
            mapTool = nil
            guard advice != nil, ringed == initialRinged else {
                return ScreenTourScene.log("closing \(tool) did not restore ringed=\(initialRinged)")
            }
        }

        // 2. Map tile ring: World map hides it, closing restores it.
        guard let tile = await openAdvisedTile() else {
            return ScreenTourScene.log("no tile-targeted advisor step found")
        }
        mapTool = .world
        guard advice == nil, ringed == nil else {
            return ScreenTourScene.log("World map did not hide map tile advice")
        }
        try? await Task.sleep(nanoseconds: 400_000_000)
        mapTool = nil
        guard advice?.step?.target?.hex == tile else {
            return ScreenTourScene.log("closing World map did not restore tile ring")
        }

        // 3. Tile look: hides both tip and map ring (session + Swift), closing restores both.
        send(["m": "look", "hex": ["q": Int(tile.q), "r": Int(tile.r)]])
        guard await wait({ !self.busy && self.snapshot?.look?.open == true }) else {
            return ScreenTourScene.log("tile look never opened")
        }
        guard advice == nil, ringed == nil, snapshot?.advisor == nil else {
            return ScreenTourScene.log("tile look did not hide advisor")
        }
        try? await Task.sleep(nanoseconds: 400_000_000)
        send(["m": "close_look"])
        guard await wait({ !self.busy && self.snapshot?.look?.open != true && self.advice?.step?.target?.hex == tile }) else {
            return ScreenTourScene.log("closing tile look did not restore tile ring")
        }
        focus(tile)
        AdvisorCases.restored = true
    }
}
