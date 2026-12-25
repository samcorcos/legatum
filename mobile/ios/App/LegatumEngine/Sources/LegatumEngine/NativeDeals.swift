import SwiftUI

// The deal table, the coalition's call and the Score ledger (plans/native-client.md): the session works everything
// out (crates/native/src/deal.rs, crates/client/src/{deals,coalition,ledger}.rs); these views draw its snapshot and
// send its requests. Each page's one filled button is bottom right, and nothing sits below it.

// MARK: Snapshot

/// The deal table (`DealPage`): the agreement chips, the two sides of terms, the rule, and the dock's answer.
struct DealPage: Decodable {
    let team: Int
    /// "the Mongols".
    let name: String
    /// "Deal with the Mongols".
    let title: String
    let kinds: [DealKindChip]
    /// Why the greyed agreements can't be offered, once per reason.
    let why: [String]
    /// Gold, Gold a turn and resources can be traded in this game.
    let deals: Bool
    let youGive: DealSide?
    let theyGive: DealSide?
    let explain: [String]
    let replaces: String?
    /// Why the agreement can't be offered at all.
    let blocked: String?
    /// The terms that can't be sent so (the dock, at most two).
    let errors: [String]
    let verdict: DealVerdict?
    /// They want more: What would it take? is the filled button, Offer deal quiet beside it.
    let ask: Bool
    /// They would accept less than you offer (or pay you): a quiet Use their price beside Offer deal.
    let usePrice: Bool
    let offerEnabled: Bool
    let offerFilled: Bool
    /// Why Offer deal is quiet or greyed.
    let offerWhy: String?
    /// "If accepted, can start on turn 34."
    let when: String?
    let whenFull: String?
}

struct DealKindChip: Decodable {
    /// Sent back as it came ("OpenBorders").
    let kind: String
    let name: String
    let on: Bool
    let enabled: Bool
    let why: String?
}

struct DealSide: Decodable {
    let title: String
    let factions: [String]
    let terms: [DealTerm]
    let note: String?
    let add: [DealAddChip]
}

struct DealTerm: Decodable {
    /// "gold", "gpt" or the resource ("Iron"), sent back as it came.
    let key: String
    let unit: String
    let value: Int
    let max: Int
    let step: Int
    /// What it means, said under it ("You pay 40 Gold when they accept.").
    let forecast: DealForecast?
}

struct DealAddChip: Decodable {
    let key: String
    let label: String
    let start: Int
}

struct DealForecast: Decodable {
    /// "cost" or "gain".
    let tone: String
    let text: String
}

struct DealVerdict: Decodable {
    /// "muted", "yes" or "no".
    let tone: String
    let strong: String?
    let text: String
}

/// The coalition's call against the race's runaway (`CoalitionDock`): a "Coalition" section at the top of the Rivals
/// page, and the dock's button.
struct CoalitionCall: Decodable {
    let team: Int
    /// "2 VP from a Swiss win".
    let headline: String
    /// The whole sentence, spoken: "The Swiss are 2 VP from winning."
    let line: String
    let pact: String?
    /// "queued", "pledge", "declare" or "blocked".
    let kind: String
    let label: String?
    let spoken: String?
    /// What the move brings, said before the tap.
    let rule: [String]
    /// The dock's red line while Declare War is armed.
    let armed: String?
    let why: String?
    /// The queued pledge only: a queued War or Alliance keeps its trace on the empire's row.
    let queued: [CoalitionPart]
}

/// A queued part of the coalition move, in the present tense, with what cancels it.
struct CoalitionPart: Decodable {
    let name: String
    let when: String
    /// "war", "alliance" or "pledge", sent back as it came.
    let cancel: String
    let team: Int
}

/// The Score ledger (`Ledger`): yours first, then the race; empires not met are left out and counted.
struct ScoreLedger: Decodable {
    /// "Score ledger", or "VP ledger" in a score game.
    let title: String
    let pages: [LedgerPage]
    let unmet: Int
}

struct LedgerPage: Decodable {
    let player: Int
    let name: String
    let faction: String
    let you: Bool
    let vp: Int
    let target: Int
    let hold: String?
    let gold: Int?
    let lines: [LedgerLine]
}

struct LedgerLine: Decodable {
    let kind: String
    let label: String
    let value: String
    let vp: Int
    let progress: LedgerProgress?
}

struct LedgerProgress: Decodable {
    let value: Int
    let target: Int
    let label: String
}

// MARK: Requests

extension NativeGame {
    /// The deal table with `team`, on `kind` at `gold` (from a row's Offer), else on the first agreement it can offer.
    func openDeal(_ team: Int, kind: String? = nil, gold: Int = 0) {
        var request: [String: Any] = ["m": "open_deal", "team": team, "gold": gold]
        if let kind { request["kind"] = kind }
        send(request)
    }
    func dealKind(_ kind: String) { send(["m": "deal_kind", "kind": kind]) }
    /// Sets a term from its side; 0 takes it off the table.
    func dealTerm(key: String, mine: Bool, amount: Int) { send(["m": "deal_term", "key": key, "mine": mine, "amount": amount]) }
    func dealTakeIt() { send(["m": "deal_take_it"]) }
    func offerDeal() { send(["m": "offer_deal"]) }
    func closeDeal() { send(["m": "close_deal"]) }
    func openLedger() { send(["m": "open_ledger"]) }
    func pledgeCoalition() { send(["m": "pledge_coalition"]) }
    func joinCoalition() { send(["m": "join_coalition"]) }
    func cancelCoalition(part: String, team: Int) { send(["m": "cancel_coalition", "part": part, "team": team]) }
}

private func toneColour(_ tone: String) -> Color {
    switch tone {
    case "gain", "yes": return Atlas.good
    case "cost", "no": return Atlas.bad
    default: return Atlas.muted
    }
}

// MARK: Shared parts

/// A queued order's trace: a check (an alert mark when it `lapses`), what is happening in the present tense (short),
/// its terms under it, and × to cancel it, labelled. `spoken` is the whole sentence for VoiceOver when the line is
/// shortened.
struct QueuedTrace: View {
    let text: String
    var detail: String? = nil
    var spoken: String? = nil
    /// The ×'s VoiceOver label when "Cancel: " and the text would not name what it cancels.
    var cancelSpoken: String? = nil
    /// The order will do nothing: an alert mark instead of the check.
    var lapses = false
    let cancel: () -> Void

    var body: some View {
        HStack(alignment: .center, spacing: 8) {
            HStack(alignment: .center, spacing: 8) {
                if lapses {
                    GameIcon(name: "ui-alert", size: 16)
                        .accessibilityHidden(true)
                } else {
                    Image(systemName: "checkmark")
                        .font(Atlas.title(13))
                        .foregroundColor(Atlas.good)
                        .accessibilityHidden(true)
                }
                VStack(alignment: .leading, spacing: 2) {
                    Text(text)
                        .font(Atlas.title(14))
                        .foregroundColor(Atlas.ink)
                        .fixedSize(horizontal: false, vertical: true)
                    if let detail {
                        Text(detail)
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.muted)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(spoken ?? ([text] + [detail].compactMap { $0 }).joined(separator: ", "))
            Spacer(minLength: 8)
            Button(action: cancel) {
                Image(systemName: "xmark")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundColor(Atlas.ink)
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel(cancelSpoken ?? "Cancel: \(text)")
        }
    }
}

/// A muted line on a deal or race page.
struct DealNote: View {
    let text: String
    var colour: Color = Atlas.muted

    var body: some View {
        Text(text)
            .font(Atlas.body(13))
            .foregroundColor(colour)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// A filled dock button's label: the same minimum width on every page where it stands alone.
private struct DealDockLabel: View {
    let text: String

    var body: some View {
        Text(text).frame(minWidth: 132)
    }
}

// MARK: Deal table

/// The deal table: pick the agreement, put Gold, Gold a turn and strategic resources on either side (each with what
/// it means under it), and see their answer before you offer. The dock holds their answer and any term that can't
/// go, then the buttons: Offer deal filled, or What would it take? filled with a quiet Offer deal when they want more.
/// A quiet Use their price sits beside the filled Offer deal when they would take less than you offer, or pay you.
struct DealPageView: View {
    let page: DealPage
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame
    /// When What would it take? or Use their price was tapped: Offer deal lands under that finger, so it ignores taps
    /// for 0.4 s.
    @State private var takenAt = Date.distantPast
    /// The tapped button goes away, so VoiceOver moves to Offer deal.
    @AccessibilityFocusState private var offerFocused: Bool

    var body: some View {
        PageFrame(title: page.title, dismiss: .back, onBack: { game.closeDeal() }) {
            kinds
            if let blocked = page.blocked { DealNote(text: blocked) }
            if page.deals {
                if let side = page.youGive { sideView(side, mine: true) }
                if let side = page.theyGive { sideView(side, mine: false) }
            } else {
                DealNote(text: "Gold trades are off in this game.")
            }
            if !page.explain.isEmpty || page.replaces != nil {
                VStack(alignment: .leading, spacing: 4) {
                    ForEach(page.explain, id: \.self) { line in
                        Text(line)
                            .font(Atlas.body(14))
                            .foregroundColor(Atlas.ink)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    if let replaces = page.replaces { DealNote(text: replaces) }
                }
            }
        } dock: {
            dock
        }
    }

    /// The agreements as radio chips: the chosen one vellum with a 2 pt ink stroke and an accent check, the rest a
    /// hairline; a greyed one gives its reason to VoiceOver.
    private var kinds: some View {
        VStack(alignment: .leading, spacing: 8) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(page.kinds, id: \.kind) { chip in
                        Button { game.dealKind(chip.kind) } label: {
                            HStack(spacing: 6) {
                                if chip.on {
                                    Image(systemName: "checkmark")
                                        .font(.system(size: 13, weight: .bold))
                                        .foregroundColor(Atlas.accent)
                                        .accessibilityHidden(true)
                                }
                                Text(chip.name)
                                    .font(Atlas.title(14))
                                    .foregroundColor(chip.enabled ? Atlas.ink : Atlas.muted)
                            }
                            .padding(.horizontal, 14)
                            .frame(minHeight: 44)
                            .background(Capsule().fill(Atlas.vellum))
                            .overlay(Capsule().stroke(chip.on ? Atlas.ink : Atlas.rule, lineWidth: chip.on ? 2 : 1))
                            .contentShape(Capsule())
                        }
                        .buttonStyle(.plain)
                        .disabled(!chip.enabled)
                        .accessibilityAddTraits(chip.on ? .isSelected : [])
                        .accessibilityValue(chip.why ?? "")
                    }
                }
                .padding(1)
            }
            ForEach(page.why, id: \.self) { DealNote(text: $0) }
        }
    }

    private func sideView(_ side: DealSide, mine: Bool) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                // By place: two empires of a team can be the same people.
                ForEach(Array(side.factions.enumerated()), id: \.offset) { PeoplePortrait(faction: $0.element, size: 28) }
                SectionHeading(title: side.title)
            }
            VStack(spacing: 0) {
                if side.terms.isEmpty {
                    Text("Nothing yet.")
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.muted)
                        .padding(.horizontal, 12)
                        .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
                }
                ForEach(Array(side.terms.enumerated()), id: \.offset) { index, term in
                    if index > 0 { RowSeparator() }
                    termRow(term, side: side.title, mine: mine)
                }
            }
            .rowGroup()
            if let note = side.note { DealNote(text: note) }
            if !side.add.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        ForEach(side.add, id: \.key) { chip in
                            Button { game.dealTerm(key: chip.key, mine: mine, amount: chip.start) } label: {
                                Text(chip.label)
                                    .font(Atlas.body(14))
                                    .foregroundColor(Atlas.ink)
                                    .padding(.horizontal, 12)
                                    .frame(minHeight: 44)
                                    .background(Capsule().fill(Atlas.vellum))
                                    .overlay(Capsule().stroke(Atlas.rule, lineWidth: 1))
                                    .contentShape(Capsule())
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel("\(side.title): add \(chip.label.replacingOccurrences(of: "+ ", with: ""))")
                        }
                    }
                    .padding(1)
                }
            }
        }
    }

    /// One term: what it is, − amount +, × to take it off the table, and what it means under it.
    private func termRow(_ term: DealTerm, side: String, mine: Bool) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: 6) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("\(term.value)")
                        .font(Atlas.number(17))
                        .foregroundColor(Atlas.ink)
                    Text(term.unit)
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .accessibilityElement(children: .combine)
                Spacer(minLength: 4)
                stepButton("minus", label: "\(term.step) less", disabled: term.value <= 1,
                           why: "\(term.value) is the least") {
                    game.dealTerm(key: term.key, mine: mine, amount: Swift.max(1, term.value - term.step))
                }
                stepButton("plus", label: "\(term.step) more", disabled: term.value >= term.max,
                           why: "\(term.max) is the most") {
                    game.dealTerm(key: term.key, mine: mine, amount: Swift.min(term.max, term.value + term.step))
                }
                stepButton("xmark", label: "Remove \(side): \(term.unit)", disabled: false, why: nil) {
                    game.dealTerm(key: term.key, mine: mine, amount: 0)
                }
            }
            if let f = term.forecast {
                Text(f.text)
                    .font(Atlas.body(13))
                    .foregroundColor(toneColour(f.tone))
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.bottom, 6)
            }
        }
        .padding(.leading, 12)
        .padding(.trailing, 4)
        .padding(.vertical, 4)
        .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
    }

    private func stepButton(_ glyph: String, label: String, disabled: Bool, why: String?,
                            action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: glyph)
                .font(.system(size: 15, weight: .semibold))
                .foregroundColor(disabled ? Atlas.muted : Atlas.ink)
                .frame(width: 44, height: 44)
                .contentShape(Rectangle())
        }
        .disabled(disabled)
        .accessibilityLabel(label)
        .accessibilityValue(disabled ? (why ?? "") : "")
    }

    /// Their answer (one strong line and the price), any term that can't go, when it starts, then the buttons: the
    /// filled one bottom right, nothing below it.
    private var dock: some View {
        VStack(alignment: .trailing, spacing: 8) {
            if let notice = snapshot.notice ?? game.problem {
                DealNote(text: notice, colour: Atlas.bad)
            }
            if let verdict = page.verdict {
                (Text(verdict.strong.map { "\($0) " } ?? "").font(Atlas.strong(14)) + Text(verdict.text))
                    .font(Atlas.body(14))
                    .foregroundColor(toneColour(verdict.tone))
                    .lineLimit(3)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            ForEach(page.errors, id: \.self) { DealNote(text: $0, colour: Atlas.bad) }
            if let when = page.when {
                DealNote(text: when)
                    .accessibilityLabel(page.whenFull ?? when)
            }
            HStack(spacing: 8) {
                if page.ask {
                    offerButton
                    Button {
                        takenAt = Date()
                        game.dealTakeIt()
                    } label: { DealDockLabel(text: "What would it take?") }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                } else {
                    if page.usePrice {
                        Button("Use their price") {
                            takenAt = Date()
                            game.dealTakeIt()
                        }
                        .buttonStyle(AtlasButtonStyle())
                    }
                    offerButton
                }
            }
            .onChange(of: page.ask || page.usePrice) { offered in
                if !offered, Date().timeIntervalSince(takenAt) < 1 { offerFocused = true }
            }
        }
    }

    private var offerButton: some View {
        let filled = page.offerFilled && !page.ask
        return Button {
            guard Date().timeIntervalSince(takenAt) > 0.4 else { return }
            game.offerDeal()
        } label: {
            // Beside Use their price the minimum width would not fit a 320 pt screen.
            if filled && !page.usePrice { DealDockLabel(text: "Offer deal") } else { Text("Offer deal") }
        }
        .buttonStyle(AtlasButtonStyle(filled: filled))
        .disabled(!page.offerEnabled)
        .accessibilityFocused($offerFocused)
        .accessibilityValue(page.offerWhy ?? "")
        .accessibilityHint(page.whenFull ?? "")
    }
}

// MARK: Coalition

/// The coalition's section at the top of the Rivals page: the runaway in a short headline (the full sentence spoken),
/// the pact, what the move brings, why it can't be made, and the queued pledge with ×.
struct CoalitionSection: View {
    let call: CoalitionCall
    /// Declare War is armed: the dock says when the War starts, so the section doesn't.
    let armed: Bool
    @ObservedObject var game: NativeGame

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            SectionHeading(title: "Coalition")
            Text(call.headline)
                .font(Atlas.title(16))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityLabel(call.line)
            if let pact = call.pact { DealNote(text: pact) }
            ForEach(call.rule.filter { !armed || $0 != call.armed }, id: \.self) { DealNote(text: $0) }
            if let why = call.why { DealNote(text: why) }
            ForEach(Array(call.queued.enumerated()), id: \.offset) { _, part in
                QueuedTrace(text: part.name, detail: part.when) {
                    game.cancelCoalition(part: part.cancel, team: part.team)
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// Declare War from the coalition's call: the first tap arms it (the dock's War line turns red), a second tap within
/// 4 s declares (a tap within 0.35 s of arming is ignored, so a double tap never declares).
struct CoalitionDeclareButton: View {
    let call: CoalitionCall
    @ObservedObject var game: NativeGame
    @Binding var armedAt: Date?
    @State private var arming = 0

    var body: some View {
        Button(action: tap) {
            DealDockLabel(text: armedAt == nil ? (call.label ?? "Declare War") : "Tap again to declare")
        }
        .buttonStyle(AtlasButtonStyle(filled: true))
        .accessibilityLabel(armedAt == nil ? (call.spoken ?? call.label ?? "Declare War") : "Tap again: \(call.spoken ?? "Declare War")")
    }

    private func tap() {
        if let at = armedAt {
            guard Date().timeIntervalSince(at) > 0.35 else { return }
            armedAt = nil
            game.joinCoalition()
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

// MARK: Score ledger

/// The Score ledger: one empire at a time, yours first, every way it scores with its VP. A horizontal swipe or the
/// ‹ › buttons beside the name page through; the page draws straight into the frame's scroll view, so a long one is
/// never cut. Empires not met yet are left out and counted.
struct LedgerPageView: View {
    let ledger: ScoreLedger
    @ObservedObject var game: NativeGame
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var index = 0
    /// The way the last page turn went, for the slide.
    @State private var forward = true

    private var count: Int { ledger.pages.count }

    var body: some View {
        PageFrame(title: ledger.title, dismiss: .back, onBack: { game.openRivals() }) {
            if ledger.pages.isEmpty {
                DealNote(text: "No empire to show yet.")
            } else {
                let at = Swift.min(index, count - 1)
                pageView(ledger.pages[at])
                    .id(at)
                    .transition(reduceMotion ? .opacity : .asymmetric(
                        insertion: .move(edge: forward ? .trailing : .leading).combined(with: .opacity),
                        removal: .opacity))
                    .contentShape(Rectangle())
                    .simultaneousGesture(DragGesture(minimumDistance: 24).onEnded { drag in
                        let dx = drag.translation.width, dy = drag.translation.height
                        guard abs(dx) > 48, abs(dx) > abs(dy) * 1.5 else { return }
                        turn(dx < 0 ? 1 : -1)
                    })
            }
            if ledger.unmet > 0 {
                DealNote(text: ledger.unmet == 1 ? "1 empire not met yet" : "\(ledger.unmet) empires not met yet")
            }
        } dock: {
            Button { game.closeRivals() } label: { DealDockLabel(text: "Back to the map") }
                .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }

    private func turn(_ by: Int) {
        guard count > 1 else { return }
        forward = by > 0
        Feel.select()
        withAnimation(reduceMotion ? .easeOut(duration: 0.15) : .easeOut(duration: 0.22)) {
            index = (Swift.min(index, count - 1) + by + count) % count
        }
    }

    private func pager(_ glyph: String, label: String, by: Int) -> some View {
        Button { turn(by) } label: {
            Image(systemName: glyph)
                .font(.system(size: 16, weight: .semibold))
                .foregroundColor(Atlas.ink)
                .frame(width: 44, height: 44)
                .contentShape(Rectangle())
        }
        .accessibilityLabel(label)
    }

    private func pageView(_ page: LedgerPage) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .center, spacing: 0) {
                if count > 1 { pager("chevron.left", label: "Previous empire", by: -1) }
                PeoplePortrait(faction: page.faction)
                    .padding(.trailing, 8)
                VStack(alignment: .leading, spacing: 2) {
                    Text(page.name)
                        .font(Atlas.title(19))
                        .foregroundColor(Atlas.ink)
                        .lineLimit(1)
                        .minimumScaleFactor(0.7)
                        .accessibilityAddTraits(.isHeader)
                    // Under the name, which needs the row's width beside the portrait at 320 pt.
                    Text("\(page.vp)/\(page.target) VP")
                        .font(Atlas.number(16))
                        .foregroundColor(Atlas.ink)
                }
                Spacer(minLength: 8)
                if count > 1 { pager("chevron.right", label: "Next empire", by: 1) }
            }
            Meter(value: page.vp, max: page.target, colour: Atlas.ink)
            if let hold = page.hold {
                Text(hold).font(Atlas.title(14)).foregroundColor(Atlas.accent)
            }
            if let gold = page.gold {
                DealNote(text: "\(gold.formatted(.number.locale(Locale(identifier: "en_US")))) Gold in the treasury")
            }
            VStack(spacing: 0) {
                if page.lines.isEmpty {
                    Text("No VP yet.")
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.muted)
                        .padding(.horizontal, 12)
                        .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
                }
                ForEach(Array(page.lines.enumerated()), id: \.offset) { n, line in
                    if n > 0 { RowSeparator() }
                    lineView(line)
                }
            }
            .rowGroup()
        }
    }

    private func lineView(_ line: LedgerLine) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(line.label)
                        .font(Atlas.body(15))
                        .foregroundColor(Atlas.ink)
                        .fixedSize(horizontal: false, vertical: true)
                    if !line.value.isEmpty {
                        Text(line.value)
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.muted)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
                Spacer(minLength: 8)
                Text("\(line.vp) VP")
                    .font(Atlas.number(15))
                    .foregroundColor(line.vp > 0 ? Atlas.ink : Atlas.muted)
            }
            if let p = line.progress {
                // A goal of one step has nothing to measure: its line says it all.
                if p.target > 1 { Meter(value: p.value, max: p.target, colour: Atlas.accent) }
                Text(p.label).font(Atlas.body(12)).foregroundColor(Atlas.muted)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
        .accessibilityElement(children: .combine)
    }
}
