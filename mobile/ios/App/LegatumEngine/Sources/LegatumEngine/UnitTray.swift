import SwiftUI

struct UnitTray: View {
    let unit: Selected
    @ObservedObject var game: NativeGame
    /// A unit sent at an enemy city can start (or join) a campaign against it (NativeCampaign.swift).
    var campaign: CampaignCard? = nil

    private var stats: String {
        let hp = unit.hp ?? 0
        let moves = unit.movesLeft ?? 0
        let max = unit.maxMoves ?? 0
        return "Health \(hp) · \(moves) of \(max) \(max == 1 ? "move" : "moves")"
    }

    private func orderLine(_ order: OrderTag) -> String {
        switch order.type {
        case "MoveUnit", "MoveUnitPath": return "Ordered to move: its route is on the map"
        case "FoundCity": return "Founds a city when you end the turn"
        case "SkipUnit": return "Skips this turn"
        case "SleepUnit": return "Sleeping until you wake it"
        default: return "Has an order this turn"
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .center, spacing: 10) {
                UnitTrayPicture(art: unit.art)
                VStack(alignment: .leading, spacing: 2) {
                    Text(unit.name)
                        .font(Atlas.title(22))
                        .foregroundColor(Atlas.ink)
                        .fixedSize(horizontal: false, vertical: true)
                    Text(campaign.map { "Headed for \($0.cityName)" } ?? unit.status ?? unit.order.map(orderLine) ?? stats)
                        .font(Atlas.body(14))
                        .foregroundColor(campaign == nil && unit.status == nil && unit.order == nil ? Atlas.ink : Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
                Spacer(minLength: 0)
                CloseButton { game.deselect() }
            }
            if let campaign, !campaign.member, unit.order != nil {
                Button(campaign.joining ? "Join campaign" : "Start campaign") {
                    game.setCampaign([unit.id], city: campaign.city)
                }
                .buttonStyle(AtlasButtonStyle())
                .accessibilityHint("Joins the campaign against \(campaign.cityName)")
            }
            // A founder in hand brings the Settle lens: its key (NativeMapTools.swift).
            if let lens = game.snapshot?.lens, lens.settle {
                SettleTrayKey(lens: lens)
                    .padding(.trailing, 10)
            }
            if unit.addingStops == true {
                Text("Tap where the route goes next. Tap its end to finish.")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
            // One row of orbs; Found city is the first of them for a founder.
            UnitOrderButtons(unit: unit, game: game)
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque()
    }
}
