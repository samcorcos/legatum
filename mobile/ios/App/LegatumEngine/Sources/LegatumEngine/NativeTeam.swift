import SwiftUI

// Your team (plans/native-client.md, Phase 2b; #2556): a teammate's page with Give Gold, opened from the Rivals page's
// Your team. The session works everything out (crates/native/src/team.rs); these views draw its snapshot and send its
// requests. The page's one filled button is bottom right.

// MARK: Snapshot

/// This part of the snapshot (`TeamSnapshot`).
struct TeamSnapshot: Decodable {
    let teammate: TeammatePageInfo?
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

// MARK: Requests

extension NativeGame {
    func openTeammate(_ player: Int) { send(["m": "open_teammate", "player": player]) }
    func giveGoldTo(_ player: Int, amount: Int) { send(["m": "give_gold_to", "to": player, "amount": amount]) }
    func cancelGiftTo(_ player: Int) { send(["m": "cancel_gift_to", "to": player]) }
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

// MARK: Pages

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
