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
    /// The coalition's call against a runaway leader: a section at the top and the dock's button (NativeDeals.swift).
    let coalition: CoalitionCall?
    /// What your own row opens: "Score ledger".
    let ledger: String?
    /// Your living teammates a gift can reach, and your Age card that can be paid now (NativeTeam.swift).
    let team: [TeammateRowInfo]?
    let ageCard: RaceAgeCard?
}

/// A team's row, or several empires not met yet folded into one (`RivalRow`, tagged by `kind`).
struct RivalRow: Decodable {
    let kind: String
    let team: Int?
    let name: String?
    /// Whose painting the row shows (none for an empire not met yet).
    let faction: String?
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
    let faction: String?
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
    /// Said once under the offers' heading ("No live price in online games.").
    let offersNote: String?
    let gift: GiftState?
    let endings: [EndingRow]
    let war: WarRow?
    /// An agreement can be drafted on the deal table now: the dock's Make a deal.
    let canDeal: Bool?
    /// A deal queued to them that the offer rows don't show: "Offering Trade" over its terms.
    let dealQueued: QueuedDeal?

    /// The first offer or call still to answer: the page's foot answers it.
    var waiting: AnswerCard? { answers.first { $0.answered == nil } }
}

/// A queued deal's trace (`QueuedDeal`): short, with the whole sentence spoken.
struct QueuedDeal: Decodable {
    let text: String
    let detail: String?
    let spoken: String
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
    /// An Alliance's upkeep beside a Gold price, said in the cost colour.
    let upkeep: String?
    let replaces: String?
    /// Their price from your side: the deal table opens at it.
    let gold: Int?

    var canOffer: Bool { state == "willing" || state == "ask" }
}

struct GiftState: Decodable {
    let free: Int
    let queued: Int
    /// "Giving 80 Gold to the Mongols." (`team::gift_line`).
    let line: String?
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
                    .font(Atlas.body(12))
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

// MARK: Page parts (the frame, headings and row groups are the shared kit, NativeKit.swift)

/// A race page's dock: the notice (why the last tap did nothing) above the buttons, so it is always in view; the
/// filled button bottom right.
private struct RivalsDock<Buttons: View>: View {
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
            HStack(spacing: 8) {
                buttons()
            }
        }
    }
}

/// A filled dock button: the same minimum width on every page.
private struct DockLabel: View {
    let text: String

    var body: some View {
        Text(text).frame(minWidth: 132)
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
        if let deal = snapshot.deal {
            DealPageView(page: deal, snapshot: snapshot, game: game)
        } else if let ledger = snapshot.ledger {
            LedgerPageView(ledger: ledger, game: game)
        } else if let empire = snapshot.empire {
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

    /// The first rival with an offer or call to answer: the dock's filled button goes to it (else back to the map).
    private var waiting: RivalRow? { page.rows.first { $0.waiting == true && $0.opens == true } }

    /// Declare War from the coalition's call is armed by a first tap.
    @State private var declareArmedAt: Date? = nil

    var body: some View {
        PageFrame(title: "Victory race", dismiss: .close, onBack: { game.closeRivals() }) {
            if let call = page.coalition {
                CoalitionSection(call: call, armed: declareArmedAt != nil && waiting == nil, game: game)
            }
            VStack(spacing: 0) {
                ForEach(Array(page.rows.enumerated()), id: \.offset) { index, row in
                    if index > 0 { RowSeparator() }
                    rowView(row)
                    // Your Age card that can be paid now, under your own row (NativeTeam.swift).
                    if row.you == true, let card = page.ageCard {
                        RaceAgeCardLine(card: card, game: game)
                            .padding(.leading, 50)
                    }
                }
            }
            .rowGroup()
            if let team = page.team, !team.isEmpty {
                TeamSection(rows: team, game: game)
            }
        } dock: {
            VStack(alignment: .trailing, spacing: 8) {
                // Armed, Declare War says when the War starts, in red, above the button.
                if declareArmedAt != nil, waiting == nil, let armed = page.coalition?.armed {
                    DealNote(text: armed, colour: Atlas.bad)
                }
                RivalsDock(notice: snapshot.notice ?? game.problem) {
                    rivalsButton
                }
            }
        }
        .onChange(of: page.coalition?.kind) { _ in declareArmedAt = nil }
    }

    /// The dock's one filled button: an offer to answer first, then the coalition's move, else back to the map.
    @ViewBuilder
    private var rivalsButton: some View {
        if let row = waiting, let team = row.team {
            Button { game.openEmpire(team) } label: { DockLabel(text: "Answer \(row.name ?? "the offer")") }
                .buttonStyle(AtlasButtonStyle(filled: true))
                .accessibilityLabel("Answer \(row.name ?? "the offer")")
        } else if let call = page.coalition, call.kind == "pledge" {
            Button { game.pledgeCoalition() } label: { DockLabel(text: call.label ?? "Join the coalition") }
                .buttonStyle(AtlasButtonStyle(filled: true))
                .accessibilityLabel(call.spoken ?? call.label ?? "Join the coalition")
        } else if let call = page.coalition, call.kind == "declare" {
            CoalitionDeclareButton(call: call, game: game, armedAt: $declareArmedAt)
        } else {
            Button { game.closeRivals() } label: { DockLabel(text: "Back to the map") }
                .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }

    private func figure(_ row: RivalRow) -> String {
        standing(vp: row.vp ?? 0, target: row.target, score: row.score, scoreGame: page.scoreGame)
    }

    @ViewBuilder
    private func rowView(_ row: RivalRow) -> some View {
        if row.isFold {
            HStack(alignment: .center, spacing: 10) {
                PeoplePortrait(faction: nil)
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
        } else if row.you == true, page.ledger != nil {
            // Your own row opens the Score ledger: every way each empire scores.
            Button { game.openLedger() } label: { teamLine(row, chevron: true) }
                .buttonStyle(RowStyle())
                .accessibilityHint("Open the \(page.ledger ?? "Score ledger")")
        } else if row.opens == true, let team = row.team {
            VStack(spacing: 0) {
                Button { game.openEmpire(team) } label: { teamLine(row, chevron: true) }
                    .buttonStyle(RowStyle())
                // What you queued toward them stays in view with × after their page closes.
                if let queued = row.queued {
                    QueuedTrace(text: queued) { game.cancelDiplomacy(team: team) }
                        // Under the name, past the portrait.
                        .padding(.leading, 62)
                        .padding(.trailing, 4)
                }
            }
        } else {
            teamLine(row, chevron: false)
        }
    }

    /// Under the name: the place in the race and where you stand ("2nd · War"), whichever there are.
    @ViewBuilder
    private func standingLine(_ row: RivalRow) -> some View {
        let rank = Text(row.rank ?? "").font(Atlas.number(13)).foregroundColor(Atlas.muted)
        if let relation = row.relation {
            let word = Text(relation).font(Atlas.title(13)).foregroundColor(relationColour(relation))
            row.rank == nil ? word : rank + Text(" · ").font(Atlas.body(13)).foregroundColor(Atlas.muted) + word
        } else if row.rank != nil {
            rank
        }
    }

    private func teamLine(_ row: RivalRow, chevron: Bool) -> some View {
        HStack(alignment: .center, spacing: 10) {
            PeoplePortrait(faction: row.faction)
            VStack(alignment: .leading, spacing: 2) {
                Text(row.unmet == true ? "Not met yet" : (row.name ?? "Not met yet"))
                    .font(row.you == true ? Atlas.title(17) : Atlas.body(17))
                    .foregroundColor(row.unmet == true ? Atlas.muted : Atlas.ink)
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
                standingLine(row)
                ForEach([row.hold, row.opens == true ? nil : row.queued].compactMap { $0 }, id: \.self) { line in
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

/// A met rival's page: offers to answer, where you stand, what you can offer, Give Gold, endings, and Declare War
/// last. Its one leave control goes back to the race; the dock holds Decline and a filled Accept when an offer
/// waits, else a filled "Back to the map".
struct EmpirePageView: View {
    let page: EmpirePage
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    /// Gold to give, before it is queued.
    @State private var amount = 50

    var body: some View {
        PageFrame(title: page.name, kicker: kicker, dismiss: .back, onBack: { game.openRivals() }) {
            PeopleBanner(faction: page.faction, fades: true)
                .padding([.horizontal, .top], -16)
                // With nothing to answer, the next line sits in the painting's fade, so that the first screen at
                // 320 pt ends inside a card.
                .padding(.bottom, page.answers.isEmpty ? -24 : -10)
            if !page.answers.isEmpty { answers }
            standingView
            figures
            ForEach(page.sent, id: \.self) { line in
                Text(line).font(Atlas.body(14)).foregroundColor(Atlas.muted)
            }
            if let deal = page.dealQueued {
                QueuedTrace(text: deal.text, detail: deal.detail, spoken: deal.spoken) { game.cancelDiplomacy(team: page.team) }
            }
            if !page.offers.isEmpty { offers }
            if let gift = page.gift { giveGold(gift) }
            if !page.endings.isEmpty || page.war != nil { endingsAndWar }
        } dock: {
            RivalsDock(notice: snapshot.notice ?? game.problem) {
                if let card = page.waiting {
                    Button("Decline") { game.answer(card.id, accept: false) }
                        .buttonStyle(AtlasButtonStyle())
                    Button { game.answer(card.id, accept: true) } label: { DockLabel(text: card.accept) }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                } else if page.canDeal == true {
                    Button { game.openDeal(page.team) } label: { DockLabel(text: "Make a deal") }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                        .accessibilityLabel("Make a deal with \(page.name)")
                } else {
                    Button { game.closeRivals() } label: { DockLabel(text: "Back to the map") }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                }
            }
        }
        .onAppear { amount = min(50, max(1, page.gift?.free ?? 1)) }
    }

    /// Under the title: their place in the race and where you stand ("2nd · Peace · Open Borders").
    private var kicker: String {
        let relation = page.openBorders && page.relation != "Alliance" ? "\(page.relation) · Open Borders" : page.relation
        return ([page.rank].compactMap { $0 } + [relation]).joined(separator: " · ")
    }

    private var standingView: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(standing(vp: page.vp, target: page.target, score: page.score, scoreGame: page.score != nil))
                .font(Atlas.number(17))
                .foregroundColor(Atlas.ink)
            if page.score == nil {
                // How close they are to winning; the number is the line above.
                Meter(value: page.vp, max: page.target, colour: Atlas.ink)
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
                .overlay(RoundedRectangle(cornerRadius: 12).stroke(card.id == page.waiting?.id ? Atlas.accent : Atlas.rule, lineWidth: 1))
            }
        }
    }

    private var offers: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Offer \(page.name)")
            if let note = page.offersNote { RivalsNote(text: note) }
            VStack(spacing: 0) {
                ForEach(Array(page.offers.enumerated()), id: \.offset) { index, row in
                    if index > 0 { RowSeparator() }
                    offerRow(row)
                }
            }
            .rowGroup()
        }
    }

    private func offerRow(_ row: OfferRow) -> some View {
        HStack(alignment: .center, spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text(row.name)
                    .font(Atlas.body(17))
                    .foregroundColor(row.canOffer || row.state == "queued" ? Atlas.ink : Atlas.muted)
                // On its own line: beside the name, "You pay 3 Gold a turn" wraps at 320 pt.
                if let price = row.price {
                    Text(price)
                        .font(Atlas.number(14))
                        .foregroundColor(row.state == "refused" ? Atlas.muted : row.tone == "gain" ? Atlas.good : row.tone == "cost" ? Atlas.bad : Atlas.muted)
                }
                if let note = row.note { RivalsNote(text: note) }
                if let upkeep = row.upkeep { RivalsNote(text: upkeep, colour: Atlas.bad) }
                if let replaces = row.replaces { RivalsNote(text: replaces) }
            }
            Spacer(minLength: 8)
            if row.state == "queued" {
                Button { game.cancelDiplomacy(team: page.team) } label: {
                    Image(systemName: "xmark")
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundColor(Atlas.ink)
                        .frame(width: 44, height: 44)
                        .contentShape(Rectangle())
                }
                .accessibilityLabel("Cancel: offering \(row.name)")
            } else if row.canOffer {
                // One path: the row's Offer opens the deal table on that agreement at their price.
                Button("Offer") { game.openDeal(page.team, kind: row.kind, gold: row.gold ?? 0) }
                    .buttonStyle(AtlasButtonStyle())
                    .accessibilityLabel("Offer \(row.name)")
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .frame(maxWidth: .infinity, minHeight: 56, alignment: .leading)
    }

    private func giveGold(_ gift: GiftState) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Give Gold")
            if gift.queued > 0 {
                QueuedLine(text: gift.line ?? "Giving \(thousands(gift.queued)) Gold") {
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

    /// Leaving the Alliance, closing borders and Declare War, in one outlined group, War last.
    private var endingsAndWar: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(page.endings.enumerated()), id: \.offset) { index, ending in
                if index > 0 { RowSeparator() }
                endingView(ending)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 6)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            if let war = page.war {
                if !page.endings.isEmpty { RowSeparator() }
                WarControl(war: war, team: page.team, name: page.name, game: game)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 6)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .rowGroup()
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

/// A queued order's line: a check, what happens, and × to cancel it (`QueuedTrace`, NativeDeals.swift).
private struct QueuedLine: View {
    let text: String
    let cancel: () -> Void

    var body: some View {
        QueuedTrace(text: text, cancel: cancel)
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
