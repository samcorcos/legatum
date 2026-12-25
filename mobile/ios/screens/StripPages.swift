// The strips over the map, for the screenshot tour (ScreenTour.swift, run.sh). Only the screenshot job compiles this file: it
// is not part of the app.
let stripPages: [TourPage] = [
    TourPage("strip", save: "p893-zoom-scout-t34.current.legatum", map: true, open: { await $0.playToStrip() },
             shown: { $0.strip != nil }),
]

@MainActor
private extension NativeGame {
    /// Play until a city grows into something new, 9 turns at most, then hold the strip: it leaves after a few seconds,
    /// before the tour takes its picture.
    func playToStrip() async {
        for _ in 0..<9 {
            await playTurns(1)
            await wait { !self.fighting }
            if strip != nil { break }
        }
        guard strip != nil, let place = stripsAt else { return }
        Task { @MainActor in
            while !Task.isCancelled {
                if stripsAt != place { stripsAt = place }
                try? await Task.sleep(nanoseconds: 50_000_000)
            }
        }
    }
}
