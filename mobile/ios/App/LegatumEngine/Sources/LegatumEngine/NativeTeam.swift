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
    /// "Giving 50 Gold", with its ×.
    let queued: String?
    /// The ×'s label: "Cancel: Giving 50 Gold to the Mongols".
    let cancelLabel: String?
}

/// Your Age card that can be paid now, under your own row, or this turn's payment already queued (`RaceCard`).
struct RaceAgeCard: Decodable {
    let era: Int
    /// "Age card: 450 Gold for +1 VP", or "Paying Tribute at turn end".
    let line: String
    /// The line before its VP, "Age card: 450 Gold for".
    let lead: String
    let vp: Int
    /// A queued payment's cost, "−450 Gold".
    let detail: String?
    /// A payment already queued: the row is its trace, with ×.
    let queued: Bool
}

/// A teammate's page (`TeammatePage`).
struct TeammatePageInfo: Decodable {
    let player: Int
    let name: String
    let faction: String
    let stats: EmpireStats
    let free: Int
    let theirGold: Int
    /// Their name to start a sentence: "The Mongols".
    let them: String
    let queued: Int
    let queuedLine: String?
    /// The ×'s label: "Cancel: Giving 4 Gold to Egypt".
    let cancelLabel: String?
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
    /// The Age's painting, a path inside the app's web folder.
    let art: String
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
    /// "Replaces your payment for the Tribute." when another Age's payment is queued.
    let replaces: String?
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
    func cancelAgePayment() { send(["m": "cancel_age_payment"]) }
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

/// A page's dock: the refusal of the last tap above the buttons (else the page's own muted note: what blocks the
/// action, or what it replaces), then the filled button bottom right.
private struct TeamDock<Buttons: View>: View {
    let notice: String?
    var note: String? = nil
    @ViewBuilder let buttons: () -> Buttons

    var body: some View {
        VStack(alignment: .trailing, spacing: 8) {
            if let line = notice ?? note {
                Text(line)
                    .font(Atlas.body(14))
                    .foregroundColor(notice != nil ? Atlas.bad : Atlas.muted)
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
                            QueuedTrace(text: queued, cancelSpoken: row.cancelLabel) { game.cancelGiftTo(row.player) }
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

/// The Age card you can pay now, under your own row: its price and VP, opening its Pay page; or, once one is paid
/// this turn, that payment's trace with its × (one payment a turn: the race never offers a second).
struct RaceAgeCardLine: View {
    let card: RaceAgeCard
    @ObservedObject var game: NativeGame

    var body: some View {
        if card.queued {
            QueuedTrace(text: card.line, detail: card.detail, cancelSpoken: "Cancel the payment") {
                game.cancelAgePayment()
            }
                .padding(.trailing, 4)
        } else {
            offer
        }
    }

    private var offer: some View {
        Button { game.openAgePay(card.era) } label: {
            HStack(spacing: 8) {
                (Text(card.lead).foregroundColor(Atlas.ink) + Text(" +\(card.vp) VP").foregroundColor(Atlas.vp))
                    .font(Atlas.body(14))
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 8)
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
        .accessibilityHint("See what it costs and pay")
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
            // A new teammate's page starts afresh (its amount is the page's own state).
            TeammatePageView(page: mate, snapshot: snapshot, game: game)
                .id(mate.player)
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
        PageFrame(title: page.name, kicker: "Your teammate", dismiss: .back, answers: canGive ? "give" : "back",
                  onBack: { game.openRivals() }) {
            PeopleBanner(faction: page.faction, fades: true)
                .padding([.horizontal, .top], -16)
                .padding(.bottom, -6)
            figures
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Give Gold")
                if let line = page.queuedLine {
                    QueuedTrace(text: line, cancelSpoken: page.cancelLabel) { game.cancelGiftTo(page.player) }
                } else if page.free < 1 {
                    TeamNote(text: "You have no Gold to give.")
                } else {
                    stepper
                    TeamNote(text: "You keep \(grouped(page.free - n)) Gold. \(page.them) will have \(grouped(page.theirGold + n)) Gold.")
                }
                if page.queued == 0 { TeamNote(text: page.rule) }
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
                .accessibilityLabel("Gold to give")
                .accessibilityValue("\(grouped(n)) Gold")
                .accessibilityAdjustableAction { direction in
                    switch direction {
                    case .increment: amount = min(page.free, n + step)
                    case .decrement: amount = max(1, n - step)
                    @unknown default: break
                    }
                }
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
/// Paid when the turn ends: its row in This turn has the ×.
struct AgePayPageView: View {
    let page: AgePayInfo
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    /// The Age's painting, decoded once (never in `body`).
    @State private var painting: UIImage?

    var body: some View {
        GeometryReader { screen in
            let short = screen.size.height < 600
            PageFrame(title: page.title, kicker: page.kicker, dismiss: .back, onBack: { game.closePage() }) {
                art(short: short)
                VStack(alignment: .leading, spacing: short ? 10 : 18) {
                    side(head: "You pay", value: page.cost, valueColour: Atlas.bad,
                         rows: page.rows.map { ($0.label, $0.value, $0.tone) }, short: short)
                    side(head: "You get", value: "+\(page.vp) VP", valueColour: Atlas.vp,
                         rows: [("Your VP", page.vpLine, "vp"), ("When", page.when, nil)], short: short)
                    if !page.veterans.isEmpty { veterans }
                    TeamNote(text: page.risk)
                }
            } dock: {
                // The blocker leads: a choice still to make is the dock's line, above a quiet Pay that says it again.
                TeamDock(notice: snapshot.notice ?? game.problem, note: page.blocker ?? page.replaces) {
                    if page.blocker != nil {
                        Button { game.payAgeCard() } label: { Text(page.button).frame(minWidth: 132) }
                            .buttonStyle(AtlasButtonStyle())
                            .accessibilityLabel(page.spoken)
                            .accessibilityHint(page.blocker ?? "")
                    } else {
                        Button { game.payAgeCard() } label: { Text(page.button).frame(minWidth: 132) }
                            .buttonStyle(AtlasButtonStyle(filled: true))
                            .accessibilityLabel(page.spoken)
                    }
                }
            }
        }
        .onAppear { painting = MomentPaintingCache.image(page.art) }
        .onChange(of: page.art) { painting = MomentPaintingCache.image($0) }
    }

    /// The Age's painting at the top, faded into the page, as the teammate's page shows its people.
    /// Shorter on a 320×568 phone so the risk warning stays cleanly above the dock.
    @ViewBuilder private func art(short: Bool) -> some View {
        if let painting {
            Color.clear
                .aspectRatio(short ? 2.8 : 2, contentMode: .fit)
                .overlay(Image(uiImage: painting).resizable().scaledToFill(), alignment: .center)
                .clipped()
                .mask(LinearGradient(stops: [.init(color: .black, location: 0.7), .init(color: .clear, location: 1)],
                                     startPoint: .top, endPoint: .bottom))
                .frame(maxWidth: 430)
                .frame(maxWidth: .infinity)
                .padding([.horizontal, .top], -16)
                .padding(.bottom, short ? -18 : -24)
                .accessibilityHidden(true)
        }
    }

    private func toneColour(_ tone: String?) -> Color {
        switch tone {
        case "neg": return Atlas.bad
        case "pos": return Atlas.good
        case "vp": return Atlas.vp
        default: return Atlas.ink
        }
    }

    private func side(head: String, value: String, valueColour: Color, rows: [(String, String, String?)], short: Bool) -> some View {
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
        .padding(short ? 10 : 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(RoundedRectangle(cornerRadius: 12).stroke(Atlas.ink, lineWidth: 1))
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
                    .accessibilityValue(v.canPick ? "" : "Tap a chosen veteran first to remove it")
                }
            }
            .rowGroup()
        }
    }
}
