// The Settle lens's one-line key on every foot surface that leaves the Settle washes on screen (NativeMapTools.swift
// `SettleTrayKey`, Issue #2489): campaign member card, campaign offer, promotion chooser, forecast strip and look card.
let settleKeyPages: [TourPage] = [
    TourPage("settle-campaign-card", save: "siege-constantinople.current.legatum", map: true,
             open: { await $0.showSettleCampaignCard() },
             shown: {
                 $0.snapshot?.lens?.settle == true
                     && $0.snapshot?.campaign?.member == true
                     && $0.snapshot?.selected?.promotion?.open != true
             }),
    TourPage("settle-campaign-offer", save: "lists-long.current.legatum", map: true,
             open: { await $0.showSettleCampaignOffer() },
             shown: { $0.snapshot?.lens?.settle == true && $0.snapshot?.campaignOffer != nil }),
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
    func showSettleCampaignCard() async {
        // Select unit 32 (Marksman, 0 XP) rather than unit 25 (Soldier with a pending promotion), so TurnFoot renders
        // CampaignCardView instead of UnitOrderPromotionTray.
        setLens("settle")
        selectUnit(32)
        await wait { self.snapshot?.lens?.settle == true && self.snapshot?.selected?.id == 32 }
        setCampaign([25, 32], city: 5)
        await wait { self.snapshot?.campaign?.member == true && self.snapshot?.selected?.promotion?.open != true }
    }

    func showSettleCampaignOffer() async {
        setLens("settle")
        await wait { self.snapshot?.lens?.settle == true }
        for unit: UInt32 in [153, 155, 157] {
            selectUnit(unit)
            await wait { self.snapshot?.selected?.id == unit }
            send(["m": "tap", "hex": ["q": 13, "r": 16]])
            await wait { self.snapshot?.preview != nil }
            guard let preview = snapshot?.preview else { return }
            let before = snapshot?.orders.count ?? 0
            confirm(preview)
            await wait { (self.snapshot?.orders.count ?? 0) > before }
        }
    }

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
