import SwiftUI
import UIKit

// Campaigns on the native screens (plans/native-client.md, Phase 2b): hand land units to the AI to take one enemy
// city; it plans their orders each turn. A member's card takes the unit tray's place (its track, army, the city's
// health, Call off and Leave campaign); a unit sent at an enemy city gets a Start campaign (or Join) button in its
// tray; units sent at one city are offered a campaign, as the one bottom surface. The session sends `campaign`,
// `campaign_offer` and `campaigns` (crates/native/src/air.rs); the rules are crates/client/src/campaigns.rs.

struct CampaignCard: Decodable {
    let city: UInt32
    let cityName: String
    let member: Bool
    let joining: Bool
    /// "March", "Gather" or "Assault" for a member.
    let phase: String?
    let label: String
    /// The stage in a sentence; empty while it marches (the track says it).
    let stage: String
    let army: String
    /// "Army: 3 Riflemen, 1 Cannon. The army moves this unit each turn."
    let armyLine: String
    let members: [UInt32]
    let cityHp: Int
    let cityMaxHp: Int
    /// Its Walls stand: a stone meter, else the health colour.
    let walls: Bool
    /// "Surat: 280 of 300, health and Walls".
    let defence: String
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
    let gather: String
    let needsMelee: Bool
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
    /// Join units to the campaign against `city`, or take them out (nil). Feel.after gives the haptic.
    func setCampaign(_ units: [UInt32], city: UInt32?) {
        send(["m": "set_campaign", "units": units.map { Int($0) }, "city": city.map { Int($0) as Any } ?? NSNull()])
    }
    func launchCampaign() { send(["m": "launch_campaign"]) }
    func declineCampaign() { send(["m": "decline_campaign"]) }
}

/// March, Gather, Assault, Taken: four words on one hairline, an ink dot under the step it is at.
private struct CampaignTrack: View {
    let phase: String

    private let steps = ["March", "Gather", "Assault", "Taken"]

    var body: some View {
        let now = steps.firstIndex(of: phase) ?? 0
        HStack(spacing: 0) {
            ForEach(Array(steps.enumerated()), id: \.offset) { index, step in
                VStack(spacing: 3) {
                    Text(step)
                        .font(index == now ? Atlas.strong(12) : Atlas.body(12))
                        .foregroundColor(index <= now ? Atlas.ink : Atlas.muted)
                    Circle()
                        .fill(index == now ? Atlas.ink : Color.clear)
                        .frame(width: 6, height: 6)
                }
                .frame(maxWidth: .infinity)
            }
        }
        .background(alignment: .bottom) {
            Rectangle().fill(Atlas.rule).frame(height: 1).offset(y: -2.5)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Campaign stage: \(phase)")
    }
}

/// A member's card, in the unit tray's place: the campaign gives its orders.
struct CampaignCardView: View {
    let card: CampaignCard
    let unit: Selected
    @ObservedObject var game: NativeGame
    /// Call off is armed by a first tap ("Tap again") and disarmed after 4 s.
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
            if !card.stage.isEmpty {
                Text(card.stage)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Text(card.armyLine)
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
                .lineLimit(2)
            HStack(spacing: 8) {
                // The words keep their room on a 320 pt phone; the meter is a fixed width beside them.
                Text(card.defence)
                    .font(Atlas.number(13))
                    .foregroundColor(Atlas.muted)
                    .lineLimit(2)
                    .layoutPriority(1)
                Meter(value: card.cityHp, max: card.cityMaxHp,
                      colour: card.walls ? Atlas.stone
                          : Atlas.health(Double(card.cityHp) / Double(Swift.max(card.cityMaxHp, 1))))
                    .frame(width: 56)
            }
            .padding(.trailing, 10)
            if card.needsMelee {
                Text("This army can't take \(card.cityName). Send a melee or mounted unit to enter it.")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
            }
            // The card takes the unit tray's place, so it carries the Settle lens's key as the tray does.
            if let lens = game.snapshot?.lens, lens.settle {
                SettleTrayKey(lens: lens)
                    .padding(.trailing, 10)
            }
            HStack(spacing: 8) {
                Button {
                    if armed {
                        armed = false
                        game.setCampaign(card.members, city: nil)
                    } else {
                        armed = true
                        Feel.select()
                        UIAccessibility.post(notification: .announcement,
                                             argument: "Tap again to call off the campaign")
                        DispatchQueue.main.asyncAfter(deadline: .now() + 4) { armed = false }
                    }
                } label: {
                    // Sized to the longer of its two labels, so arming it never moves the row on a 320 pt screen.
                    ZStack {
                        Text("Call off").hidden()
                        Text("Tap again").hidden()
                        Text(armed ? "Tap again" : "Call off")
                            .foregroundColor(armed ? Atlas.accent : Atlas.ink)
                    }
                    .lineLimit(1)
                }
                .buttonStyle(AtlasButtonStyle())
                Spacer(minLength: 0)
                Button("Leave campaign") { game.setCampaign([unit.id], city: nil) }
                    .buttonStyle(AtlasButtonStyle())
            }
            .padding(.trailing, 10)
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque()
        // The question is about this unit's campaign this turn: an online turn can end under it.
        .onChange(of: unit.id) { _ in armed = false }
        .onChange(of: game.snapshot?.turn) { _ in armed = false }
    }
}

/// Units sent at one enemy city: start (or join) a campaign against it? The one bottom surface while it is up; its ×
/// is Not now.
struct CampaignOfferPlate: View {
    let offer: CampaignOffer
    @ObservedObject var game: NativeGame

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text(offer.title)
                    .font(Atlas.title(20))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer()
                CloseButton { game.declineCampaign() }
                    .accessibilityLabel("Not now")
            }
            Text("\(offer.army) \(offer.units.count == 1 ? "is" : "are") headed there.")
                .font(Atlas.body(14))
                .foregroundColor(Atlas.ink)
                .lineLimit(2)
            Text(offer.defence)
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
                .lineLimit(2)
            Text(offer.gather)
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
                .lineLimit(2)
            if offer.needsMelee {
                Text("This army can't take \(offer.cityName). Send a melee or mounted unit to enter it.")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
            }
            // The offer hides the map tools and their key, so it carries the Settle lens's line while Settle is on.
            if let lens = game.snapshot?.lens, lens.settle {
                SettleTrayKey(lens: lens)
                    .padding(.trailing, 10)
            }
            HStack(spacing: 8) {
                Spacer(minLength: 0)
                Button {
                    game.launchCampaign()
                } label: {
                    Text(offer.joining ? "Join campaign" : "Start campaign")
                        .lineLimit(2)
                        .multilineTextAlignment(.center)
                        .frame(minWidth: 132)
                }
                .buttonStyle(AtlasButtonStyle(filled: true))
            }
            .padding(.trailing, 10)
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque()
        .onAppear { Feel.sheet() }
        .onChange(of: "\(offer.city):\(offer.title)") { _ in Feel.sheet() }
    }
}
