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
    /// The queued answer in words ("Peace accepted when you end the turn").
    let answeredLine: String?
    /// Accepting replaces the order queued toward them ("Replaces your declaration of War.").
    let replaces: String?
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
    let replaces: String?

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
    let replaces: String?
}

struct WarRow: Decodable {
    let label: String
    let lines: [String]
    let blocked: String?
    let queued: Bool
    let starts: String
    /// "War on Sparta when you end the turn."
    let queuedLine: String
    let replaces: String?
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


/// "12/40 VP", or the score in a score game: one format everywhere.
private func standing(vp: Int, target: Int, score: Int?, scoreGame: Bool) -> String {
    scoreGame ? "Score \(thousands(score ?? 0))" : "\(vp)/\(target) VP"
}

// MARK: Race strip

/// The race on the top bar's research line, one short line: your VP of your target and the leader's ("12/40 VP ·
/// Byzantium 14", or "You lead"). The spoken label carries the full words.
/// A tap opens the Rivals page.
struct RaceChip: View {
    let race: RaceStrip
    @ObservedObject var game: NativeGame

    private func figure(_ f: RaceFigure) -> String {
        race.scoreGame ? thousands(f.score ?? 0) : "\(f.vp)"
    }

    /// Your own figure: never shortened, so the race stays visible however long the technology name beside it.
    private var you: String {
        standing(vp: race.you.vp, target: race.you.target, score: race.you.score, scoreGame: race.scoreGame)
    }

    /// The leader's part, the only part that may truncate.
    private var lead: String? {
        guard let rival = race.rival else { return nil }
        return race.leading ? "· You lead" : "· \(rival.name) \(figure(rival))"
    }

    /// What VoiceOver reads: the numbers, not just the chip's name.
    private var spoken: String {
        let unit = race.scoreGame ? "" : " of \(race.you.target) VP"
        let you = "Victory race: you \(race.scoreGame ? thousands(race.you.score ?? 0) : "\(race.you.vp)")\(unit)"
        guard let rival = race.rival else { return you }
        if race.leading { return "\(you); you lead" }
        return "\(you); \(rival.name) leads with \(race.scoreGame ? thousands(rival.score ?? 0) : "\(rival.vp)")"
    }

    var body: some View {
        Button { game.openRivals() } label: {
            HStack(spacing: 4) {
                Text(you)
                    .lineLimit(1)
                    .fixedSize()
                if let lead {
                    Text(lead)
                        .lineLimit(1)
                        .truncationMode(.tail)
                }
                Image(systemName: "chevron.right")
                    .font(Atlas.body(10))
            }
            .font(Atlas.body(12))
            .foregroundColor(Atlas.ink)
            .frame(minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .accessibilityLabel(spoken)
        .accessibilityHint("Open the race and diplomacy")
    }
}

/// Puts the race chip at the right of the line it modifies (the top bar's research line), so the turn, Gold and
/// Science line above keeps its width.
struct RaceBeside: ViewModifier {
    let race: RaceStrip?
    @ObservedObject var game: NativeGame

    func body(content: Content) -> some View {
        HStack(spacing: 8) {
            content
                .layoutPriority(1)
            Spacer(minLength: 4)
            if let race {
                RaceChip(race: race, game: game)
            }
        }
    }
}

// MARK: Page frame

/// How a race page is left (the kit's `PageDismiss`, until the shared kit lands): back to the race, or closed to
/// the map.
private enum RivalsDismiss {
    case back
    case close
}

/// A race page: one leave control top left and the title, a scrolling body, and a dock that is always there, its
/// filled button bottom right. Modal for VoiceOver. The same shape as the shared kit's `PageFrame`.
private struct RivalsFrame<Content: View, Dock: View>: View {
    let title: String
    let dismiss: RivalsDismiss
    let onBack: () -> Void
    @ViewBuilder let content: () -> Content
    @ViewBuilder let dock: () -> Dock

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 4) {
                Button {
                    Feel.select()
                    onBack()
                } label: {
                    Image(systemName: dismiss == .back ? "chevron.left" : "xmark")
                        .font(Atlas.title(18))
                        .foregroundColor(Atlas.ink)
                        .frame(width: 44, height: 44)
                        .contentShape(Rectangle())
                }
                .buttonStyle(RowStyle())
                .accessibilityLabel(dismiss == .back ? "Back" : "Close")
                Text(title)
                    .font(Atlas.title(22))
                    .foregroundColor(Atlas.ink)
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 8)
            Rectangle().fill(Atlas.rule).frame(height: 1)
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    content()
                }
                .padding(16)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            HStack(spacing: 8) {
                Spacer(minLength: 0)
                dock()
            }
            .padding(16)
            .background(Atlas.paper)
            .overlay(Rectangle().fill(Atlas.rule).frame(height: 1), alignment: .top)
        }
        .background(Atlas.paper.ignoresSafeArea())
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isModal)
    }
}

/// A section's heading (the kit's `SectionHeading`).
private struct RivalsHeading: View {
    let title: String

    var body: some View {
        Text(title)
            .font(Atlas.title(19))
            .foregroundColor(Atlas.ink)
            .accessibilityAddTraits(.isHeader)
    }
}

/// The separator between rows of an outlined group (the kit's `RowSeparator`).
private struct RivalsSeparator: View {
    var body: some View {
        Rectangle().fill(Atlas.rule.opacity(0.6)).frame(height: 1)
    }
}

private extension View {
    /// Tappable rows sit in one rounded group on vellum, outlined in 1 pt `Atlas.rule` (the kit's `rowGroup()`).
    func rivalsRowGroup() -> some View {
        self
            .background(RoundedRectangle(cornerRadius: 14).fill(Atlas.vellum))
            .clipShape(RoundedRectangle(cornerRadius: 14))
            .overlay(RoundedRectangle(cornerRadius: 14).stroke(Atlas.rule, lineWidth: 1))
    }
}

/// A notice (why the last tap did nothing), at the top of a page's body.
private struct RivalsNotice: View {
    let text: String?

    var body: some View {
        if let text {
            Text(text)
                .font(Atlas.body(14))
                .foregroundColor(Atlas.bad)
                .fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// A muted note under an action ("Replaces your Peace offer.", what it costs).
private struct RivalsNote: View {
    let text: String
    var colour: Color = Atlas.muted

    var body: some View {
        Text(text)
            .font(Atlas.body(13))
            .foregroundColor(colour)
            .fixedSize(horizontal: false, vertical: true)
    }
}

// MARK: Pages

/// The race or a rival's page, over the map.
struct RivalsLayer: View {
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    var body: some View {
        if let empire = snapshot.empire {
            EmpirePageView(page: empire, snapshot: snapshot, game: game)
        } else if let rivals = snapshot.rivals {
            RivalsPageView(page: rivals, snapshot: snapshot, game: game)
        }
    }
}

/// Living teams ranked best first. A met rival's row opens its page; an empire not met yet shows only its VP.
struct RivalsPageView: View {
    let page: RivalsPage
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    /// The first rival with an offer or call to answer: the dock's one button goes to it.
    private var waiting: RivalRow? { page.rows.first { $0.waiting == true && $0.opens == true } }

    var body: some View {
        RivalsFrame(title: "Victory race", dismiss: .close, onBack: { game.closeRivals() }) {
            RivalsNotice(text: snapshot.notice ?? game.problem)
            VStack(spacing: 0) {
                ForEach(Array(page.rows.enumerated()), id: \.offset) { index, row in
                    if index > 0 { RivalsSeparator() }
                    rowView(row)
                }
            }
            .rivalsRowGroup()
        } dock: {
            if let row = waiting, let team = row.team {
                Button("Answer \(row.name ?? "the offer")") { game.openEmpire(team) }
                    .buttonStyle(AtlasButtonStyle(filled: true))
            } else {
                Button("Back to the map") { game.closeRivals() }
                    .buttonStyle(AtlasButtonStyle(filled: true))
            }
        }
    }

    private func figure(_ row: RivalRow) -> String {
        standing(vp: row.vp ?? 0, target: row.target, score: row.score, scoreGame: page.scoreGame)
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
                Text(standing(vp: 0, target: row.target, score: nil, scoreGame: false))
                    .font(Atlas.number(15))
                    .foregroundColor(Atlas.muted)
            }
            .padding(.horizontal, 12)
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
                // A single empire not met yet is named only "Not met yet", with no second line.
                Text(row.unmet == true ? "Not met yet" : (row.name ?? "Not met yet"))
                    .font(row.you == true ? Atlas.title(17) : Atlas.body(17))
                    .foregroundColor(row.unmet == true ? Atlas.muted : Atlas.ink)
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
                if row.unmet != true, let relation = row.relation {
                    Text(relation)
                        .font(Atlas.title(13))
                        .foregroundColor(relationColour(relation))
                }
                ForEach([row.hold, row.queued].compactMap { $0 }, id: \.self) { line in
                    Text(line)
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                }
                if row.waiting == true {
                    Text("Waiting for your answer")
                        .font(Atlas.title(13))
                        .foregroundColor(Atlas.accent)
                }
            }
            Spacer(minLength: 8)
            Text(figure(row))
                .font(Atlas.number(15))
                .foregroundColor(row.unmet == true ? Atlas.muted : Atlas.ink)
            if chevron {
                Image(systemName: "chevron.right")
                    .font(Atlas.body(12))
                    .foregroundColor(Atlas.muted)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .frame(maxWidth: .infinity, minHeight: 56, alignment: .leading)
        .contentShape(Rectangle())
    }
}

/// A met rival's page: where you stand, offers to answer, what you can offer, Give Gold, endings, and Declare War
/// last. Its one leave control goes back to the race; the dock appears only when an offer waits (Accept filled).
struct EmpirePageView: View {
    let page: EmpirePage
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    /// Gold to give, before it is queued.
    @State private var amount = 50

    var body: some View {
        RivalsFrame(title: page.name, dismiss: .back, onBack: { game.openRivals() }) {
            RivalsNotice(text: snapshot.notice ?? game.problem)
            standingView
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
        } dock: {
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
        .onAppear { amount = min(50, max(1, page.gift?.free ?? 1)) }
    }

    private var standingView: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                if let rank = page.rank {
                    Text(rank).font(Atlas.number(15)).foregroundColor(Atlas.muted)
                }
                Text(standing(vp: page.vp, target: page.target, score: page.score, scoreGame: page.score != nil))
                    .font(Atlas.number(17))
                    .foregroundColor(Atlas.ink)
                Spacer(minLength: 8)
                Text(page.openBorders && page.relation != "Alliance" ? "\(page.relation) · Open Borders" : page.relation)
                    .font(Atlas.title(15))
                    .foregroundColor(relationColour(page.relation))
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
            figure(thousands(page.stats.army), page.stats.strong ? "1.5× yours" : "Army points",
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

    private var answers: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(page.answers, id: \.id) { card in
                VStack(alignment: .leading, spacing: 4) {
                    Text(card.title)
                        .font(Atlas.title(17))
                        .foregroundColor(Atlas.ink)
                    ForEach(card.lines, id: \.self) { line in
                        Text(line).font(Atlas.body(14)).foregroundColor(Atlas.muted)
                    }
                    if let line = card.answeredLine {
                        QueuedLine(text: line) {
                            if card.call { game.cancelAnswer(card.id) } else { game.cancelDiplomacy(team: page.team) }
                        }
                    } else if let replaces = card.replaces {
                        RivalsNote(text: replaces)
                    }
                }
                .padding(12)
                .frame(maxWidth: .infinity, alignment: .leading)
                .overlay(RoundedRectangle(cornerRadius: 12).stroke(card.answered == nil ? Atlas.accent : Atlas.rule, lineWidth: 1))
            }
        }
    }

    private var offers: some View {
        VStack(alignment: .leading, spacing: 8) {
            RivalsHeading(title: "Offer \(page.name)")
            VStack(spacing: 0) {
                ForEach(Array(page.offers.enumerated()), id: \.offset) { index, row in
                    if index > 0 { RivalsSeparator() }
                    offerRow(row)
                }
            }
            .rivalsRowGroup()
        }
    }

    private func offerRow(_ row: OfferRow) -> some View {
        HStack(alignment: .center, spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Text(row.name)
                        .font(Atlas.body(17))
                        .foregroundColor(row.canOffer || row.state == "queued" ? Atlas.ink : Atlas.muted)
                    if let price = row.price {
                        Text(price)
                            .font(Atlas.number(14))
                            .foregroundColor(row.tone == "gain" ? Atlas.good : row.tone == "cost" ? Atlas.bad : Atlas.muted)
                    }
                }
                ForEach([row.note, row.replaces].compactMap { $0 }, id: \.self) { line in
                    RivalsNote(text: line)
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
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .frame(maxWidth: .infinity, minHeight: 56, alignment: .leading)
    }

    private func giveGold(_ gift: GiftState) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            RivalsHeading(title: "Give Gold")
            if gift.queued > 0 {
                QueuedLine(text: "\(thousands(gift.queued)) Gold to \(page.name) when you end the turn") {
                    game.cancelGift(team: page.team)
                }
            } else if gift.free < 1 {
                RivalsNote(text: "You have no Gold to give.")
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
                RivalsNote(text: "\(page.name) gets it when you end the turn. You keep \(thousands(gift.free - n)) Gold.")
            }
        }
    }

    private func endingView(_ ending: EndingRow) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            if ending.queued {
                QueuedLine(text: "\(ending.label) when you end the turn") { game.cancelDiplomacy(team: page.team) }
            } else {
                Button { game.endTreaty(team: page.team, agreement: ending.agreement) } label: {
                    Text(ending.label)
                        .font(Atlas.title(16))
                        .foregroundColor(ending.blocked == nil ? Atlas.bad : Atlas.muted)
                        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                        .contentShape(Rectangle())
                }
                .buttonStyle(RowStyle())
                .disabled(ending.blocked != nil)
                if let why = ending.blocked {
                    RivalsNote(text: why)
                } else {
                    ForEach(ending.lines + [ending.replaces].compactMap { $0 }, id: \.self) { line in
                        RivalsNote(text: line)
                    }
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
                .font(Atlas.title(13))
                .foregroundColor(Atlas.good)
            Text(text)
                .font(Atlas.title(14))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 8)
            Button("Cancel", action: cancel)
                .buttonStyle(AtlasButtonStyle())
        }
    }
}

/// Declare War, last and red: what it brings is said in muted lines before the tap; the first tap arms it (the lines
/// turn red), a second tap within 4 s declares (a tap within 0.35 s of arming is ignored, so a double tap never
/// declares). Queued, it is a line with Cancel.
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
                QueuedLine(text: war.queuedLine) { game.cancelDiplomacy(team: team) }
            } else if let why = war.blocked {
                Text(war.label)
                    .font(Atlas.title(16))
                    .foregroundColor(Atlas.muted)
                RivalsNote(text: why)
            } else {
                Button(action: tap) {
                    Text(armedAt == nil ? war.label : "Tap again to declare War on \(name)")
                        .font(Atlas.title(16))
                        .foregroundColor(Atlas.bad)
                        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                        .contentShape(Rectangle())
                }
                .buttonStyle(RowStyle())
                ForEach([war.starts] + war.lines + [war.replaces].compactMap { $0 }, id: \.self) { line in
                    RivalsNote(text: line, colour: armedAt == nil ? Atlas.muted : Atlas.bad)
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
