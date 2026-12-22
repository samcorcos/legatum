import SwiftUI

// Your team and your Age cards (plans/native-client.md, Phase 2b; #2556): a teammate's page with Give Gold, opened from
// the Rivals page's Your team, and an Age card's Pay page, opened from the Age card line under your own row on the
// Rivals page or from a Triumph's score check. The session works everything out (crates/native/src/team.rs); these
// views draw its snapshot and send its requests. Each page's one filled button is bottom right.

// MARK: Snapshot

/// This part of the snapshot (`TeamSnapshot`).
struct TeamSnapshot: Decodable {
    let teammate: TeammatePageInfo?
    let agePay: AgePayInfo?

    var pageOpen: Bool { teammate != nil || agePay != nil }
}

/// A teammate's row on the Rivals page (`TeammateRow`).
struct TeammateRowInfo: Decodable {
    let player: Int
    let name: String
    let faction: String
    let gold: Int
    /// "5 Gold to them at turn end", with its ×.
    let queued: String?
}

/// Your Age card that can be paid now, under your own row (`RaceCard`).
struct RaceAgeCard: Decodable {
    let era: Int
    let line: String
}

/// A teammate's page (`TeammatePage`).
struct TeammatePageInfo: Decodable {
    let player: Int
    let name: String
    let faction: String
    let stats: EmpireStats
    let free: Int
    let theirGold: Int
    let queued: Int
    let queuedLine: String?
    let rule: String
}

/// One line of what leaves your empire (`PayRow`).
struct AgePayLine: Decodable {
    let label: String
    let value: String
    let tone: String?
}

/// A veteran a Triumph may retire (`VeteranRow`).
struct AgePayVeteran: Decodable {
    let unit: Int
    let name: String
    let sub: String
    let picked: Bool
    let canPick: Bool
}

/// An Age card's Pay page (`AgePayPage`).
struct AgePayInfo: Decodable {
    let era: Int
    let kicker: String
    let title: String
    let cost: String
    let rows: [AgePayLine]
    let vp: Int
    let vpLine: String
    let when: String
    let veterans: [AgePayVeteran]
    let pickLine: String?
    let risk: String
    let blocker: String?
    let button: String
    let spoken: String
}

// MARK: Requests

extension NativeGame {
    func openTeammate(_ player: Int) { send(["m": "open_teammate", "player": player]) }
    func giveGoldTo(_ player: Int, amount: Int) { send(["m": "give_gold_to", "to": player, "amount": amount]) }
    func cancelGiftTo(_ player: Int) { send(["m": "cancel_gift_to", "to": player]) }
    func openAgePay(_ era: Int) { send(["m": "open_age_pay", "era": era]) }
    func pickVeteran(_ unit: Int) { send(["m": "pick_veteran", "unit": unit]) }
    func payAgeCard() { send(["m": "pay_age_card"]) }
}

private func grouped(_ n: Int) -> String {
    let f = NumberFormatter()
    f.numberStyle = .decimal
    f.locale = Locale(identifier: "en_US")
    return f.string(from: NSNumber(value: n)) ?? "\(n)"
}

/// A muted line on a team page.
private struct TeamNote: View {
    let text: String
    var colour: Color = Atlas.muted

    var body: some View {
        Text(text)
            .font(Atlas.body(14))
            .foregroundColor(colour)
            .fixedSize(horizontal: false, vertical: true)
    }
}

/// A page's dock: the refusal of the last tap above the buttons, then the filled button bottom right.
private struct TeamDock<Buttons: View>: View {
    let notice: String?
    @ViewBuilder let buttons: () -> Buttons

    var body: some View {
        VStack(alignment: .trailing, spacing: 8) {
            if let notice {
                Text(notice)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            HStack(spacing: 8) { buttons() }
        }
    }
}

// MARK: The Rivals page's parts

/// Your living teammates, each row opening their page (Give Gold); a gift queued to them stays in view with ×.
struct TeamSection: View {
    let rows: [TeammateRowInfo]
    @ObservedObject var game: NativeGame

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Your team")
            VStack(spacing: 0) {
                ForEach(Array(rows.enumerated()), id: \.offset) { index, row in
                    if index > 0 { RowSeparator() }
                    VStack(spacing: 0) {
                        Button { game.openTeammate(row.player) } label: {
                            HStack(alignment: .center, spacing: 10) {
                                PeoplePortrait(faction: row.faction)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(row.name)
                                        .font(Atlas.body(17))
                                        .foregroundColor(Atlas.ink)
                                        .lineLimit(1)
                                        .minimumScaleFactor(0.8)
                                    Text("\(grouped(row.gold)) Gold")
                                        .font(Atlas.number(13))
                                        .foregroundColor(Atlas.muted)
                                }
                                Spacer(minLength: 8)
                                Image(systemName: "chevron.right")
                                    .font(Atlas.body(12))
                                    .foregroundColor(Atlas.muted)
                            }
                            .padding(.horizontal, 12)
                            .padding(.vertical, 10)
                            .frame(maxWidth: .infinity, minHeight: 56, alignment: .leading)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(RowStyle())
                        .accessibilityLabel("\(row.name), your teammate, \(grouped(row.gold)) Gold")
                        .accessibilityHint("Give Gold")
                        if let queued = row.queued {
                            QueuedTrace(text: queued) { game.cancelGiftTo(row.player) }
                                .padding(.leading, 62)
                                .padding(.trailing, 4)
                        }
                    }
                }
            }
            .rowGroup()
        }
    }
}

/// The Age card you can pay now, under your own row: its price and VP, and Pay, which opens its Pay page.
struct RaceAgeCardLine: View {
    let card: RaceAgeCard
    @ObservedObject var game: NativeGame

    var body: some View {
        Button { game.openAgePay(card.era) } label: {
            HStack(spacing: 8) {
                Text(card.line)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 8)
                Text("Pay")
                    .font(Atlas.title(14))
                    .foregroundColor(Atlas.accent)
                Image(systemName: "chevron.right")
                    .font(Atlas.body(12))
                    .foregroundColor(Atlas.muted)
            }
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .accessibilityLabel(card.line)
        .accessibilityHint("Weigh it and pay")
    }
}

// MARK: Pages

/// A team page over the map: a teammate's, or an Age card's Pay page.
struct TeamLayer: View {
    let snapshot: Snapshot
    let team: TeamSnapshot
    @ObservedObject var game: NativeGame

    var body: some View {
        if let pay = team.agePay {
            AgePayPageView(page: pay, snapshot: snapshot, game: game)
        } else if let mate = team.teammate {
            TeammatePageView(page: mate, snapshot: snapshot, game: game)
        }
    }
}

/// A teammate's page: their painting and numbers, then Give Gold with a stepper. The dock's filled button gives the
/// amount chosen; once given (or with no Gold to give) it is Back to the map.
struct TeammatePageView: View {
    let page: TeammatePageInfo
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    /// Gold to give, before it is queued.
    @State private var amount = 50

    private var n: Int { min(max(1, amount), max(1, page.free)) }
    private var canGive: Bool { page.queued == 0 && page.free >= 1 }

    var body: some View {
        PageFrame(title: page.name, kicker: "Your teammate", dismiss: .back, onBack: { game.openRivals() }) {
            PeopleBanner(faction: page.faction, fades: true)
                .padding([.horizontal, .top], -16)
                .padding(.bottom, -24)
            figures
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Give Gold")
                if let line = page.queuedLine {
                    QueuedTrace(text: line) { game.cancelGiftTo(page.player) }
                } else if page.free < 1 {
                    TeamNote(text: "You have no Gold to give.")
                } else {
                    stepper
                    TeamNote(text: "You keep \(grouped(page.free - n)) Gold. \(page.name) will have \(grouped(page.theirGold + n)) Gold.")
                }
                TeamNote(text: page.rule)
            }
        } dock: {
            TeamDock(notice: snapshot.notice ?? game.problem) {
                if canGive {
                    Button { game.giveGoldTo(page.player, amount: n) } label: {
                        Text("Give \(grouped(n)) Gold").frame(minWidth: 132)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                    .accessibilityLabel("Give \(grouped(n)) Gold to \(page.name)")
                } else {
                    Button { game.closeRivals() } label: { Text("Back to the map").frame(minWidth: 132) }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                }
            }
        }
        .onAppear { amount = min(50, max(1, page.free)) }
    }

    private var stepper: some View {
        let step = page.free >= 200 ? 50 : 10
        return HStack(spacing: 10) {
            Button { amount = max(1, n - step) } label: { Text("−").frame(width: 20) }
                .buttonStyle(AtlasButtonStyle())
                .disabled(n <= 1)
                .accessibilityLabel("\(step) less")
            Text("\(grouped(n)) Gold")
                .font(Atlas.number(17))
                .foregroundColor(Atlas.gold)
                .frame(minWidth: 96)
                .accessibilityLabel("\(grouped(n)) Gold to give")
            Button { amount = min(page.free, n + step) } label: { Text("+").frame(width: 20) }
                .buttonStyle(AtlasButtonStyle())
                .disabled(n >= page.free)
                .accessibilityLabel("\(step) more")
            Spacer(minLength: 0)
        }
    }

    private var figures: some View {
        HStack(spacing: 0) {
            if let gold = page.stats.gold { figure(grouped(gold), "Gold", colour: Atlas.gold) }
            figure(grouped(page.stats.army), "Army points", colour: Atlas.ink)
            figure("\(page.stats.cities)", page.stats.cities == 1 ? "City" : "Cities", colour: Atlas.ink)
            figure("+\(grouped(page.stats.science))", "Science", colour: Atlas.science)
        }
        .padding(.vertical, 6)
        .overlay(Rectangle().fill(Atlas.rule.opacity(0.6)).frame(height: 1), alignment: .top)
        .overlay(Rectangle().fill(Atlas.rule.opacity(0.6)).frame(height: 1), alignment: .bottom)
    }

    private func figure(_ value: String, _ label: String, colour: Color) -> some View {
        VStack(spacing: 2) {
            Text(value).font(Atlas.number(16)).foregroundColor(colour)
            Text(label).font(Atlas.body(12)).foregroundColor(Atlas.muted).lineLimit(2).multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity)
    }
}

/// An Age card's Pay page (the web phone's Pay plate): what you pay with your own numbers, what you get, a Triumph's
/// veterans to choose (a checkmark on each one chosen), the exposure in one line, and Pay with the price on it.
/// Paid when the turn ends: its row in the queued strip has the ×.
struct AgePayPageView: View {
    let page: AgePayInfo
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    var body: some View {
        PageFrame(title: page.title, kicker: page.kicker, dismiss: .back, onBack: { game.closePage() }) {
            side(head: "You pay", value: page.cost, valueColour: Atlas.bad, rows: page.rows.map { ($0.label, $0.value, $0.tone) })
            side(head: "You get", value: "+\(page.vp) VP", valueColour: Atlas.good,
                 rows: [("Your VP", page.vpLine, "pos"), ("When", page.when, nil)])
            if !page.veterans.isEmpty { veterans }
            TeamNote(text: page.risk)
        } dock: {
            TeamDock(notice: snapshot.notice ?? game.problem) {
                Button { game.payAgeCard() } label: { Text(page.button).frame(minWidth: 132) }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                    .disabled(page.blocker != nil)
                    .accessibilityLabel(page.spoken)
                    .accessibilityValue(page.blocker ?? "")
            }
        }
    }

    private func toneColour(_ tone: String?) -> Color {
        switch tone {
        case "neg": return Atlas.bad
        case "pos": return Atlas.good
        default: return Atlas.ink
        }
    }

    private func side(head: String, value: String, valueColour: Color, rows: [(String, String, String?)]) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text(head).font(Atlas.title(17)).foregroundColor(Atlas.ink)
                Spacer(minLength: 8)
                Text(value).font(Atlas.number(17)).foregroundColor(valueColour)
                    .multilineTextAlignment(.trailing)
            }
            ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                HStack(alignment: .firstTextBaseline) {
                    Text(row.0).font(Atlas.body(14)).foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 8)
                    Text(row.1).font(Atlas.number(14)).foregroundColor(toneColour(row.2))
                        .multilineTextAlignment(.trailing)
                }
                .accessibilityElement(children: .combine)
            }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(RoundedRectangle(cornerRadius: 12).stroke(Atlas.rule, lineWidth: 1))
    }

    /// A Triumph's veterans, most promoted first: a tap chooses or puts one back; the count is the heading's line.
    private var veterans: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Veterans to retire")
            if let line = page.pickLine { TeamNote(text: line) }
            VStack(spacing: 0) {
                ForEach(Array(page.veterans.enumerated()), id: \.offset) { index, v in
                    if index > 0 { RowSeparator() }
                    Button { game.pickVeteran(v.unit) } label: {
                        HStack(spacing: 10) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(v.name)
                                    .font(Atlas.body(16))
                                    .foregroundColor(v.canPick ? Atlas.ink : Atlas.muted)
                                    .fixedSize(horizontal: false, vertical: true)
                                Text(v.sub)
                                    .font(Atlas.body(13))
                                    .foregroundColor(Atlas.muted)
                                    .fixedSize(horizontal: false, vertical: true)
                            }
                            Spacer(minLength: 8)
                            if v.picked {
                                Image(systemName: "checkmark")
                                    .font(.system(size: 16, weight: .semibold))
                                    .foregroundColor(Atlas.accent)
                            }
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 8)
                        .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(RowStyle())
                    .disabled(!v.canPick)
                    .accessibilityAddTraits(v.picked ? .isSelected : [])
                    .accessibilityValue(v.canPick ? "" : "Put back another veteran first")
                }
            }
            .rowGroup()
        }
    }
}
