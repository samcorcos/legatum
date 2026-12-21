import SwiftUI

// The victory race and diplomacy (plans/native-client.md, Phase 2b): the race strip always on the top bar, the
// Rivals page it opens (living teams ranked, Peace or War in words, empires not met yet "Unknown"), and a met rival's
// page (where you stand, offers to answer, what it would agree to now with its price, Give Gold, a treaty's ending,
// and Declare War last, armed by a first tap). The session works everything out (crates/native/src/rivals.rs); these
// views draw its snapshot and send its requests. The page's one filled button is bottom right.

// MARK: Snapshot

/// The race in one line (`RaceStrip`).
struct RaceStrip: Decodable {
    let scoreGame: Bool
    let you: RaceFigure
    let rival: RaceFigure?
    let leading: Bool
}

struct RaceFigure: Decodable {
    let name: String
    let vp: Int
    let target: Int
    let score: Int?
}

/// The Rivals page (`RivalsPage`).
struct RivalsPage: Decodable {
    let scoreGame: Bool
    let rows: [RivalRow]
}

/// A team's row, or several empires not met yet folded into one (`RivalRow`, tagged by `kind`).
struct RivalRow: Decodable {
    let kind: String
    let team: Int?
    let name: String?
    let you: Bool?
    let unmet: Bool?
    let vp: Int?
    let target: Int
    let rank: String?
    let score: Int?
    let relation: String?
    let hold: String?
    let waiting: Bool?
    let queued: String?
    let opens: Bool?
    /// A fold: how many empires.
    let count: Int?

    var isFold: Bool { kind == "fold" }
}

/// One met rival's page (`EmpirePage`).
struct EmpirePage: Decodable {
    let team: Int
    let name: String
    let vp: Int
    let target: Int
    let rank: String?
    let score: Int?
    let relation: String
    let openBorders: Bool
    let relationLines: [String]
    let stats: EmpireStats
    let answers: [AnswerCard]
    let sent: [String]
    let offers: [OfferRow]
    let gift: GiftState?
    let endings: [EndingRow]
    let war: WarRow?

    /// The first offer or call still to answer: the page's foot answers it.
    var waiting: AnswerCard? { answers.first { $0.answered == nil } }
}

struct EmpireStats: Decodable {
    let gold: Int?
    let army: Int
    let strong: Bool
    let cities: Int
    let science: Int
}

struct AnswerCard: Decodable {
    let id: Int
    let call: Bool
    let title: String
    let lines: [String]
    let accept: String
    let answered: Bool?
}

struct OfferRow: Decodable {
    /// The treaty, sent back as it came ("Peace", "Alliance", "OpenBorders").
    let kind: String
    let name: String
    /// "willing", "ask", "refused", "blocked" or "queued".
    let state: String
    let price: String?
    let tone: String?
    let note: String?

    var canOffer: Bool { state == "willing" || state == "ask" }
}

struct GiftState: Decodable {
    let free: Int
    let queued: Int
}

struct EndingRow: Decodable {
    /// "Security" (an Alliance) or "OpenBorders", sent back as it came.
    let agreement: String
    let label: String
    let lines: [String]
    let blocked: String?
    let queued: Bool
}

struct WarRow: Decodable {
    let label: String
    let lines: [String]
    let blocked: String?
    let queued: Bool
    let starts: String
}

// MARK: Requests

extension NativeGame {
    func openRivals() { send(["m": "open_rivals"]) }
    func openEmpire(_ team: Int) { send(["m": "open_empire", "team": team]) }
    func closeRivals() { send(["m": "close_rivals"]) }
    func offer(team: Int, kind: String) { send(["m": "offer", "team": team, "kind": kind]) }
    func answer(_ id: Int, accept: Bool) { send(["m": "answer", "proposal": id, "accept": accept]) }
    func declareWar(_ team: Int) { send(["m": "declare_war", "team": team]) }
    func endTreaty(team: Int, agreement: String) { send(["m": "end_treaty", "team": team, "agreement": agreement]) }
    func giveGold(team: Int, amount: Int) { send(["m": "give_gold", "team": team, "amount": amount]) }
    func cancelDiplomacy(team: Int) { send(["m": "cancel_diplomacy", "team": team]) }
    func cancelAnswer(_ id: Int) { send(["m": "cancel_answer", "proposal": id]) }
    func cancelGift(team: Int) { send(["m": "cancel_gift", "team": team]) }
}

private func thousands(_ n: Int) -> String {
    let f = NumberFormatter()
    f.numberStyle = .decimal
    f.locale = Locale(identifier: "en_US")
    return f.string(from: NSNumber(value: n)) ?? "\(n)"
}

private func relationColour(_ relation: String) -> Color {
    switch relation {
    case "War": return Atlas.bad
    case "Alliance": return Atlas.good
    default: return Atlas.muted
    }
}

// MARK: Race strip

/// The race on the top bar: your VP of your target and the best rival's (or the scores in a score game). A tap
/// opens the Rivals page.
struct RaceChip: View {
    let race: RaceStrip
    @ObservedObject var game: NativeGame

    private func figure(_ f: RaceFigure) -> String {
        if race.scoreGame { return thousands(f.score ?? 0) }
        return "\(f.vp)/\(f.target)"
    }

    var body: some View {
        Button { game.openRivals() } label: {
            VStack(alignment: .trailing, spacing: 1) {
                Text(race.scoreGame ? "Score \(figure(race.you))" : "VP \(figure(race.you))")
                    .font(Atlas.number(14))
                    .foregroundColor(Atlas.ink)
                if let rival = race.rival {
                    Text(race.leading ? "Next: \(rival.name) \(figure(rival))" : "Lead: \(rival.name) \(figure(rival))")
                        .font(Atlas.body(11))
                        .foregroundColor(Atlas.muted)
                }
            }
            .lineLimit(1)
            .minimumScaleFactor(0.7)
            .frame(minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .accessibilityLabel("Victory race")
        .accessibilityHint("Open the race and diplomacy")
    }
}

// MARK: Pages

/// The race or a rival's page, over the map.
struct RivalsLayer: View {
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    var body: some View {
        Group {
            if let empire = snapshot.empire {
                EmpirePageView(page: empire, snapshot: snapshot, game: game)
            } else if let rivals = snapshot.rivals {
                RivalsPageView(page: rivals, snapshot: snapshot, game: game)
            }
        }
        .background(Atlas.paper.ignoresSafeArea())
    }
}

/// A page's head: back (or close) on the left, the title.
private struct PageHead: View {
    let title: String
    let back: (label: String, action: () -> Void)?
    let close: () -> Void

    var body: some View {
        HStack(spacing: 4) {
            if let back {
                Button(action: back.action) {
                    Image(systemName: "chevron.left")
                        .font(.system(size: 17, weight: .semibold))
                        .foregroundColor(Atlas.ink)
                        .frame(width: 44, height: 44)
                        .contentShape(Rectangle())
                }
                .buttonStyle(RowStyle())
                .accessibilityLabel(back.label)
            }
            Text(title)
                .font(Atlas.title(24))
                .foregroundColor(Atlas.ink)
                .lineLimit(1)
                .minimumScaleFactor(0.7)
                .padding(.leading, back == nil ? 16 : 0)
            Spacer(minLength: 0)
            CloseButton(action: close)
        }
        .padding(.trailing, 4)
        .overlay(Rectangle().fill(Atlas.rule).frame(height: 1), alignment: .bottom)
    }
}

/// A page's foot: the notice, then its buttons with the filled one bottom right.
private struct PageFoot<Buttons: View>: View {
    let notice: String?
    @ViewBuilder let buttons: () -> Buttons

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let notice {
                Text(notice)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
            }
            HStack(spacing: 8) {
                Spacer(minLength: 0)
                buttons()
            }
        }
        .padding(.horizontal, 16)
        .padding(.top, 10)
        .padding(.bottom, 8)
        .background(Atlas.paper)
        .overlay(Rectangle().fill(Atlas.rule).frame(height: 1), alignment: .top)
    }
}

/// Living teams ranked best first. A met rival's row opens its page; an unknown empire shows only its VP.
struct RivalsPageView: View {
    let page: RivalsPage
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    /// The first rival with an offer or call to answer: the foot's filled button goes to it.
    private var waiting: RivalRow? { page.rows.first { $0.waiting == true && $0.opens == true } }

    var body: some View {
        VStack(spacing: 0) {
            PageHead(title: "Victory race", back: nil) { game.closeRivals() }
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    Text(page.scoreGame
                         ? "The highest score when the game ends wins."
                         : "Each empire races to its own VP target. Reach it and hold it to win.")
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(.horizontal, 16)
                        .padding(.vertical, 10)
                    ForEach(Array(page.rows.enumerated()), id: \.offset) { _, row in
                        rowView(row)
                        Rectangle().fill(Atlas.rule.opacity(0.6)).frame(height: 1).padding(.leading, 16)
                    }
                }
            }
            PageFoot(notice: snapshot.notice ?? game.problem) {
                if let row = waiting, let team = row.team {
                    Button("Back to the map") { game.closeRivals() }
                        .buttonStyle(AtlasButtonStyle())
                    Button("Answer \(row.name ?? "the offer")") { game.openEmpire(team) }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                } else {
                    Button("Back to the map") { game.closeRivals() }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                }
            }
        }
    }

    private func figure(_ row: RivalRow) -> String {
        if page.scoreGame { return thousands(row.score ?? 0) }
        return "\(row.vp ?? 0) of \(row.target) VP"
    }

    @ViewBuilder
    private func rowView(_ row: RivalRow) -> some View {
        if row.isFold {
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                Text("?")
                    .font(Atlas.title(17))
                    .foregroundColor(Atlas.muted)
                    .frame(width: 34, alignment: .leading)
                VStack(alignment: .leading, spacing: 2) {
                    Text("\(row.count ?? 0) empires")
                        .font(Atlas.body(17))
                        .foregroundColor(Atlas.ink)
                    Text("Not met yet")
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                }
                Spacer(minLength: 8)
                Text("0 of \(row.target) VP")
                    .font(Atlas.number(15))
                    .foregroundColor(Atlas.muted)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 10)
            .frame(minHeight: 56)
        } else if row.opens == true, let team = row.team {
            Button { game.openEmpire(team) } label: { teamLine(row, chevron: true) }
                .buttonStyle(RowStyle())
        } else {
            teamLine(row, chevron: false)
        }
    }

    private func teamLine(_ row: RivalRow, chevron: Bool) -> some View {
        HStack(alignment: .center, spacing: 10) {
            Text(row.rank ?? "")
                .font(Atlas.number(14))
                .foregroundColor(Atlas.muted)
                .frame(width: 34, alignment: .leading)
            VStack(alignment: .leading, spacing: 2) {
                Text(row.name ?? "Unknown")
                    .font(row.you == true ? Atlas.title(17) : Atlas.body(17))
                    .foregroundColor(Atlas.ink)
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
                if row.unmet == true {
                    Text("Not met yet")
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                } else if let relation = row.relation {
                    Text(relation)
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundColor(relationColour(relation))
                }
                ForEach([row.hold, row.queued].compactMap { $0 }, id: \.self) { line in
                    Text(line)
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                }
                if row.waiting == true {
                    Text("Waiting for your answer")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundColor(Atlas.accent)
                }
            }
            Spacer(minLength: 8)
            Text(figure(row))
                .font(Atlas.number(15))
                .foregroundColor(row.unmet == true ? Atlas.muted : Atlas.ink)
            if chevron {
                Image(systemName: "chevron.right")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundColor(Atlas.muted)
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
        .frame(minHeight: 56)
        .contentShape(Rectangle())
    }
}

/// A met rival's page: where you stand, offers to answer, what you can offer, Give Gold, endings, and Declare War
/// last. The foot answers a waiting offer (Accept filled) or goes back to the map.
struct EmpirePageView: View {
    let page: EmpirePage
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    /// Gold to give, before it is queued.
    @State private var amount = 50

    var body: some View {
        VStack(spacing: 0) {
            PageHead(title: page.name, back: (label: "Back to the race", action: { game.openRivals() })) { game.closeRivals() }
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    standing
                    figures
                    if !page.answers.isEmpty { answers }
                    ForEach(page.sent, id: \.self) { line in
                        Text(line).font(Atlas.body(14)).foregroundColor(Atlas.muted)
                    }
                    if !page.offers.isEmpty { offers }
                    if let gift = page.gift { giveGold(gift) }
                    ForEach(Array(page.endings.enumerated()), id: \.offset) { _, ending in
                        endingView(ending)
                    }
                    if let war = page.war {
                        Rectangle().fill(Atlas.rule).frame(height: 1)
                        WarControl(war: war, team: page.team, name: page.name, game: game)
                    }
                }
                .padding(16)
            }
            PageFoot(notice: snapshot.notice ?? game.problem) {
                if let card = page.waiting {
                    Button("Decline") { game.answer(card.id, accept: false) }
                        .buttonStyle(AtlasButtonStyle())
                    Button(card.accept) { game.answer(card.id, accept: true) }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                } else {
                    Button("Back to the map") { game.closeRivals() }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                }
            }
        }
        .onAppear { amount = min(50, max(1, page.gift?.free ?? 1)) }
    }

    private var standing: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                if let rank = page.rank {
                    Text(rank).font(Atlas.number(15)).foregroundColor(Atlas.muted)
                }
                Text(page.score.map { "Score \(thousands($0))" } ?? "\(page.vp) of \(page.target) VP")
                    .font(Atlas.number(17))
                    .foregroundColor(Atlas.ink)
                Spacer(minLength: 8)
                Text(page.relation)
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundColor(relationColour(page.relation))
                if page.openBorders && page.relation != "Alliance" {
                    Text("· Open Borders")
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.muted)
                }
            }
            ForEach(page.relationLines, id: \.self) { line in
                Text(line)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    private var figures: some View {
        HStack(spacing: 0) {
            if let gold = page.stats.gold {
                figure(thousands(gold), "Gold", colour: Atlas.gold)
            }
            figure(thousands(page.stats.army), page.stats.strong ? "1.5× your army" : "Army points",
                   colour: page.stats.strong ? Atlas.bad : Atlas.ink)
            figure("\(page.stats.cities)", page.stats.cities == 1 ? "City" : "Cities", colour: Atlas.ink)
            figure("+\(thousands(page.stats.science))", "Science", colour: Atlas.science)
        }
        .padding(.vertical, 8)
        .overlay(Rectangle().fill(Atlas.rule.opacity(0.6)).frame(height: 1), alignment: .top)
        .overlay(Rectangle().fill(Atlas.rule.opacity(0.6)).frame(height: 1), alignment: .bottom)
    }

    private func figure(_ value: String, _ label: String, colour: Color) -> some View {
        VStack(spacing: 2) {
            Text(value).font(Atlas.number(16)).foregroundColor(colour)
            Text(label).font(Atlas.body(11)).foregroundColor(Atlas.muted).lineLimit(1).minimumScaleFactor(0.8)
        }
        .frame(maxWidth: .infinity)
    }

    private func section(_ title: String) -> some View {
        Text(title)
            .font(Atlas.title(17))
            .foregroundColor(Atlas.ink)
    }

    private var answers: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(page.answers, id: \.id) { card in
                VStack(alignment: .leading, spacing: 4) {
                    Text(card.title)
                        .font(.system(size: 17, weight: .semibold))
                        .foregroundColor(Atlas.ink)
                    ForEach(card.lines, id: \.self) { line in
                        Text(line).font(Atlas.body(14)).foregroundColor(Atlas.muted)
                    }
                    if let accepted = card.answered {
                        QueuedLine(text: accepted ? "\(card.accept) when you end the turn" : "Declined when you end the turn") {
                            if card.call { game.cancelAnswer(card.id) } else { game.cancelDiplomacy(team: page.team) }
                        }
                    }
                }
                .padding(12)
                .frame(maxWidth: .infinity, alignment: .leading)
                .overlay(RoundedRectangle(cornerRadius: 12).stroke(card.answered == nil ? Atlas.accent : Atlas.rule, lineWidth: 1))
            }
        }
    }

    private var offers: some View {
        VStack(alignment: .leading, spacing: 6) {
            section("Offer \(page.name)")
            ForEach(page.offers, id: \.kind) { row in
                HStack(alignment: .center, spacing: 10) {
                    VStack(alignment: .leading, spacing: 2) {
                        HStack(alignment: .firstTextBaseline, spacing: 8) {
                            Text(row.name).font(Atlas.body(17)).foregroundColor(row.canOffer || row.state == "queued" ? Atlas.ink : Atlas.muted)
                            if let price = row.price {
                                Text(price)
                                    .font(Atlas.number(14))
                                    .foregroundColor(row.tone == "gain" ? Atlas.good : row.tone == "cost" ? Atlas.bad : Atlas.muted)
                            }
                        }
                        if let note = row.note {
                            Text(note)
                                .font(Atlas.body(13))
                                .foregroundColor(Atlas.muted)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                    }
                    Spacer(minLength: 8)
                    if row.state == "queued" {
                        Button("Cancel") { game.cancelDiplomacy(team: page.team) }
                            .buttonStyle(AtlasButtonStyle())
                    } else if row.canOffer {
                        Button("Offer") { game.offer(team: page.team, kind: row.kind) }
                            .buttonStyle(AtlasButtonStyle())
                    }
                }
                .frame(minHeight: 48)
            }
        }
    }

    private func giveGold(_ gift: GiftState) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            section("Give Gold")
            if gift.queued > 0 {
                QueuedLine(text: "\(thousands(gift.queued)) Gold to \(page.name) when you end the turn") {
                    game.cancelGift(team: page.team)
                }
            } else if gift.free < 1 {
                Text("You have no Gold to give.").font(Atlas.body(14)).foregroundColor(Atlas.muted)
            } else {
                let n = min(max(1, amount), gift.free)
                let step = gift.free >= 200 ? 50 : 10
                HStack(spacing: 10) {
                    Button { amount = max(1, n - step) } label: { Text("−").frame(width: 20) }
                        .buttonStyle(AtlasButtonStyle())
                        .disabled(n <= 1)
                        .accessibilityLabel("\(step) less")
                    Text("\(thousands(n)) Gold")
                        .font(Atlas.number(16))
                        .foregroundColor(Atlas.gold)
                        .frame(minWidth: 80)
                    Button { amount = min(gift.free, n + step) } label: { Text("+").frame(width: 20) }
                        .buttonStyle(AtlasButtonStyle())
                        .disabled(n >= gift.free)
                        .accessibilityLabel("\(step) more")
                    Spacer(minLength: 0)
                    Button("Give") { game.giveGold(team: page.team, amount: n) }
                        .buttonStyle(AtlasButtonStyle())
                }
                Text("You keep \(thousands(gift.free - n)) Gold. It arrives next turn.")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
            }
        }
    }

    private func endingView(_ ending: EndingRow) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            if ending.queued {
                QueuedLine(text: "\(ending.label) when you end the turn") { game.cancelDiplomacy(team: page.team) }
            } else {
                Button(ending.label) { game.endTreaty(team: page.team, agreement: ending.agreement) }
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundColor(Atlas.bad)
                    .frame(minHeight: 44)
                    .disabled(ending.blocked != nil)
                ForEach([ending.blocked].compactMap { $0 } + (ending.blocked == nil ? ending.lines : []), id: \.self) { line in
                    Text(line).font(Atlas.body(13)).foregroundColor(Atlas.muted).fixedSize(horizontal: false, vertical: true)
                }
            }
        }
    }
}

/// A queued order's line: a check, what happens, and Cancel.
private struct QueuedLine: View {
    let text: String
    let cancel: () -> Void

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: "checkmark")
                .font(.system(size: 13, weight: .bold))
                .foregroundColor(Atlas.good)
            Text(text)
                .font(.system(size: 14, weight: .semibold))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 8)
            Button("Cancel", action: cancel)
                .buttonStyle(AtlasButtonStyle())
        }
    }
}

/// Declare War, last and quiet red: the first tap arms it and says what it costs, a second tap within 4 s declares
/// (a tap within 0.35 s of arming is ignored, so a double tap never declares). Queued, it is a line with Cancel.
private struct WarControl: View {
    let war: WarRow
    let team: Int
    let name: String
    @ObservedObject var game: NativeGame

    @State private var armedAt: Date? = nil
    @State private var arming = 0

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            if war.queued {
                QueuedLine(text: "War on \(name). \(war.starts)") { game.cancelDiplomacy(team: team) }
            } else if let why = war.blocked {
                Text(war.label)
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundColor(Atlas.muted)
                Text(why).font(Atlas.body(13)).foregroundColor(Atlas.muted).fixedSize(horizontal: false, vertical: true)
            } else {
                Button(action: tap) {
                    Text(armedAt == nil ? war.label : "Tap again to declare War on \(name)")
                        .font(.system(size: 16, weight: .semibold))
                        .foregroundColor(Atlas.bad)
                        .frame(minHeight: 44, alignment: .leading)
                        .contentShape(Rectangle())
                }
                .buttonStyle(RowStyle())
                if armedAt != nil {
                    ForEach([war.starts] + war.lines, id: \.self) { line in
                        Text(line).font(Atlas.body(13)).foregroundColor(Atlas.bad).fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
        }
        .onChange(of: war.queued) { _ in armedAt = nil }
    }

    private func tap() {
        if let at = armedAt {
            guard Date().timeIntervalSince(at) > 0.35 else { return }
            armedAt = nil
            game.declareWar(team)
            return
        }
        Feel.select()
        armedAt = Date()
        arming += 1
        let mine = arming
        DispatchQueue.main.asyncAfter(deadline: .now() + 4) {
            if arming == mine { armedAt = nil }
        }
    }
}
