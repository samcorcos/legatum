// The Settle lens's one-line key on every foot surface that leaves the Settle washes on screen (NativeMapTools.swift
// `SettleTrayKey`, Issue #2489): promotion chooser, forecast strip and look card.
let settleKeyPages: [TourPage] = [
    TourPage("settle-promotion", save: "p892-alliance-loop-t20.current.legatum", map: true,
             open: { await $0.showSettlePromotion() },
             shown: { $0.snapshot?.lens?.settle == true && $0.snapshot?.selected?.promotion?.open == true }),
    TourPage("settle-forecast", save: "siege-constantinople.current.legatum", map: true,
             open: { await $0.showSettleForecast() },
             shown: { $0.snapshot?.lens?.settle == true && $0.snapshot?.preview?.forecast?.them != nil }),
    TourPage("settle-look", save: "look-cards.current.legatum", map: true,
             open: { await $0.showSettleLook() },
             shown: { $0.snapshot?.lens?.settle == true && $0.snapshot?.look?.tile != nil }),
]

@MainActor
private extension NativeGame {
    func showSettlePromotion() async {
        setLens("settle")
        await wait { self.snapshot?.lens?.settle == true }
        guard let id = snapshot?.decisions.first(where: { $0.kind == "promotion" })?.id else { return }
        selectUnit(id)
        await wait { self.snapshot?.selected?.id == id && self.snapshot?.selected?.promotion?.open == true }
    }

    func showSettleForecast() async {
        setLens("settle")
        selectUnit(16)
        await wait { self.snapshot?.lens?.settle == true && self.snapshot?.selected?.id == 16 }
        send(["m": "tap", "hex": ["q": 15, "r": 17]])
        await wait { self.snapshot?.preview?.forecast?.them != nil }
    }

    func showSettleLook() async {
        setLens("settle")
        deselect()
        await wait { self.snapshot?.lens?.settle == true && self.snapshot?.selected == nil }
        send(["m": "look", "hex": ["q": 5, "r": 5]])
        await wait { self.snapshot?.look?.tile != nil }
    }
}
