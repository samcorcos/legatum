import SwiftUI

// Campaigns on the native screens (plans/native-client.md, Phase 2b): hand land units to the AI to take one enemy
// city; it plans their orders each turn. A member's card takes the unit tray's place (its track, army, the city's
// health, Leave and Call off); a unit sent at an enemy city gets "Campaign on X" above its tray; units sent at one
// city are offered a campaign. The session sends `campaign`, `campaign_offer` and `campaigns`
// (crates/native/src/air.rs); the rules are crates/client/src/campaigns.rs.

struct CampaignCard: Decodable {
    let city: UInt32
    let cityName: String
    let member: Bool
    let joining: Bool
    /// "March", "Gather" or "Assault" for a member.
    let phase: String?
    let label: String
    let stage: String
    let army: String
    let members: [UInt32]
    let cityHp: Int
    let cityMaxHp: Int
    let needsMelee: Bool
}

struct CampaignOffer: Decodable {
    let city: UInt32
    let cityName: String
    let units: [UInt32]
    let joining: Bool
    let title: String
    let army: String
    let defence: String
}

struct CampaignRow: Decodable {
    let city: UInt32
    let cityName: String
    let label: String
    let units: Int
    let first: UInt32
    let needsMelee: Bool
}

extension NativeGame {
    /// Join units to the campaign against `city`, or take them out (nil).
    func setCampaign(_ units: [UInt32], city: UInt32?) {
        Feel.select()
        send(["m": "set_campaign", "units": units.map { Int($0) }, "city": city.map { Int($0) as Any } ?? NSNull()])
    }
    func launchCampaign() {
        Feel.commit()
        send(["m": "launch_campaign"])
    }
    func declineCampaign() { send(["m": "decline_campaign"]) }
}

/// March, Gather, Assault, Taken: the campaign's place as a row of steps.
private struct CampaignTrack: View {
    let phase: String

    private let steps = ["March", "Gather", "Assault", "Taken"]

    var body: some View {
        let now = steps.firstIndex(of: phase) ?? 0
        HStack(spacing: 4) {
            ForEach(Array(steps.enumerated()), id: \.offset) { index, step in
                Text(step)
                    .font(.system(size: 12, weight: index == now ? .semibold : .regular))
                    .foregroundColor(index <= now ? Atlas.ink : Atlas.muted)
                    .padding(.vertical, 4)
                    .frame(maxWidth: .infinity)
                    .background(
                        Capsule().fill(index == now ? Atlas.vellum : Color.clear)
                    )
                    .overlay(Capsule().stroke(index <= now ? Atlas.ink : Atlas.rule, lineWidth: index == now ? 1.5 : 1))
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Campaign stage: \(phase)")
    }
}

/// A member's card, in the unit tray's place: the campaign gives its orders.
struct CampaignCardView: View {
    let card: CampaignCard
    let unit: Selected
    let game: NativeGame
    /// Call off is armed by a first tap and disarmed after 4 s.
    @State private var armed = false

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text("Campaign against \(card.cityName)")
                    .font(Atlas.title(20))
                    .foregroundColor(Atlas.ink)
                    .lineLimit(2)
                    .minimumScaleFactor(0.85)
                Spacer()
                CloseButton { game.deselect() }
            }
            if let phase = card.phase {
                CampaignTrack(phase: phase)
                    .padding(.trailing, 10)
            }
            Text(card.stage)
                .font(Atlas.body(14))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
            Text("\(unit.name) is with \(card.army). The army gives its orders.")
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
            HStack(spacing: 8) {
                Text("\(card.cityName): \(card.cityHp) of \(card.cityMaxHp)")
                    .font(Atlas.number(13))
                    .foregroundColor(Atlas.muted)
                Meter(value: card.cityHp, max: card.cityMaxHp, colour: Atlas.stone)
            }
            .padding(.trailing, 10)
            if card.needsMelee {
                Text("This army can't take \(card.cityName). Send a melee or mounted unit to enter it.")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
            }
            HStack(spacing: 8) {
                Button("Leave campaign") { game.setCampaign([unit.id], city: nil) }
                    .buttonStyle(AtlasButtonStyle())
                Button(armed ? "Tap again to call off" : "Call off") {
                    if armed {
                        armed = false
                        game.setCampaign(card.members, city: nil)
                    } else {
                        armed = true
                        Feel.select()
                        DispatchQueue.main.asyncAfter(deadline: .now() + 4) { armed = false }
                    }
                }
                .buttonStyle(AtlasButtonStyle())
            }
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque()
    }
}

/// Above the unit tray of a unit sent at an enemy city: hand it to a campaign against that city.
struct CampaignChoiceRow: View {
    let card: CampaignCard
    let unit: Selected
    let game: NativeGame

    var body: some View {
        HStack(spacing: 8) {
            VStack(alignment: .leading, spacing: 2) {
                Text(card.joining ? "A campaign is taking \(card.cityName)" : "Let the army take \(card.cityName)")
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.ink)
                Text(card.stage)
                    .font(Atlas.body(12))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 4)
            Button(card.label) { game.setCampaign([unit.id], city: card.city) }
                .buttonStyle(AtlasButtonStyle())
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .plaque(corner: 14)
    }
}

/// Units sent at one enemy city: start (or join) a campaign? Launch is the call to action.
struct CampaignOfferPlate: View {
    let offer: CampaignOffer
    let game: NativeGame

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(offer.title)
                .font(Atlas.title(20))
                .foregroundColor(Atlas.ink)
            Text("\(offer.army) \(offer.units.count == 1 ? "is" : "are") headed there. The army plans its own orders each turn until the city falls.")
                .font(Atlas.body(14))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
            Text("\(offer.cityName): \(offer.defence). Gathered first, they attack at +25% for 2 turns.")
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
            HStack(spacing: 8) {
                Spacer(minLength: 0)
                Button("Not now") { game.declineCampaign() }
                    .buttonStyle(AtlasButtonStyle())
                Button(offer.joining ? "Add them" : "Launch campaign") { game.launchCampaign() }
                    .buttonStyle(AtlasButtonStyle(filled: true))
            }
            .padding(.trailing, 10)
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .padding(.vertical, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque()
    }
}
