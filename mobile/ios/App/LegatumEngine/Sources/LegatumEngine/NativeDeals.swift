import SwiftUI

// The deal table, the coalition's call and the Score ledger (plans/native-client.md): the session works everything
// out (crates/native/src/deal.rs, crates/client/src/{deals,coalition,ledger}.rs); these views draw its snapshot and
// send its requests. Each page's one filled button is bottom right.

// MARK: Snapshot

/// The deal table (`DealPage`): the agreement chips, the two sides of terms, the rule, and the dock's answer.
struct DealPage: Decodable {
    let team: Int
    let name: String
    let kinds: [DealKindChip]
    /// Why the greyed agreements can't be offered, once per reason.
    let why: [String]
    /// Gold, Gold a turn and resources can be traded in this game.
    let deals: Bool
    let youGive: DealSide?
    let theyGive: DealSide?
    let explain: [String]
    let replaces: String?
    let forecasts: [DealForecast]
    let verdict: DealVerdict?
    let blocked: String?
    let canAsk: Bool
    /// They want more: What would it take? is the filled button, not Offer deal.
    let askFirst: Bool
    let when: String?
}

struct DealKindChip: Decodable {
    /// Sent back as it came ("OpenBorders").
    let kind: String
    let name: String
    let on: Bool
    let enabled: Bool
}

struct DealSide: Decodable {
    let title: String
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
    let error: String?
}

struct DealVerdict: Decodable {
    /// "muted", "yes" or "no".
    let tone: String
    let strong: String?
    let text: String
}

/// The coalition's call against the race's runaway, on the Rivals page's dock (`CoalitionDock`).
struct CoalitionCall: Decodable {
    let team: Int
    let line: String
    let pact: String?
    /// "queued", "pledge", "declare" or "blocked".
    let kind: String
    let label: String?
    let spoken: String?
    let notes: [String]
    let why: String?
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
    func openDeal(_ team: Int) { send(["m": "open_deal", "team": team]) }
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

/// A queued order's trace: a check, what is happening in the present tense, and × to cancel it, labelled.
struct QueuedTrace: View {
    let text: String
    var detail: String? = nil
    let cancel: () -> Void

    var body: some View {
        HStack(alignment: .center, spacing: 8) {
            Image(systemName: "checkmark")
                .font(Atlas.title(13))
                .foregroundColor(Atlas.good)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(text)
                    .font(Atlas.title(14))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
                if let detail {
                    Text(detail)
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                }
            }
            Spacer(minLength: 8)
            Button(action: cancel) {
                Image(systemName: "xmark")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundColor(Atlas.ink)
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel("Cancel: \(text)")
        }
    }
}

/// A muted line on a deal or race page.
private struct DealNote: View {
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

/// A filled dock button's label: the same minimum width on every page.
private struct DealDockLabel: View {
    let text: String

    var body: some View {
        Text(text).frame(minWidth: 132)
    }
}

// MARK: Deal table

/// The deal table: pick the agreement, put Gold, Gold a turn and strategic resources on either side, and see their
/// answer before you offer. The dock holds the forecasts and their verdict above `Offer deal`, the filled button,
/// or `What would it take?` filled when they want more.
struct DealPageView: View {
    let page: DealPage
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    var body: some View {
        PageFrame(title: "Deal with \(page.name)", dismiss: .back, onBack: { game.closeDeal() }) {
            kinds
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

    private var kinds: some View {
        VStack(alignment: .leading, spacing: 8) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(page.kinds, id: \.kind) { chip in
                        Button { game.dealKind(chip.kind) } label: {
                            Text(chip.name)
                                .font(Atlas.title(14))
                                .foregroundColor(chip.on ? Atlas.paper : (chip.enabled ? Atlas.ink : Atlas.muted))
                                .padding(.horizontal, 14)
                                .frame(minHeight: 44)
                                .background(Capsule().fill(chip.on ? Atlas.ink : Atlas.vellum))
                                .overlay(Capsule().stroke(chip.enabled ? Atlas.ink : Atlas.rule, lineWidth: 1))
                                .contentShape(Capsule())
                        }
                        .buttonStyle(.plain)
                        .disabled(!chip.enabled)
                        .accessibilityAddTraits(chip.on ? .isSelected : [])
                    }
                }
            }
            ForEach(page.why, id: \.self) { DealNote(text: $0) }
        }
    }

    private func sideView(_ side: DealSide, mine: Bool) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: side.title)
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
                                    .overlay(Capsule().stroke(Atlas.ink, lineWidth: 1))
                                    .contentShape(Capsule())
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel("\(side.title): add \(chip.label.replacingOccurrences(of: "+ ", with: ""))")
                        }
                    }
                }
            }
        }
    }

    /// One term: what it is, − amount +, and × to take it off the table.
    private func termRow(_ term: DealTerm, side: String, mine: Bool) -> some View {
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
            stepButton("minus", label: "\(term.step) less", disabled: term.value <= 1) {
                game.dealTerm(key: term.key, mine: mine, amount: Swift.max(1, term.value - term.step))
            }
            stepButton("plus", label: "\(term.step) more", disabled: term.value >= term.max) {
                game.dealTerm(key: term.key, mine: mine, amount: Swift.min(term.max, term.value + term.step))
            }
            stepButton("xmark", label: "Remove \(side): \(term.unit)", disabled: false) {
                game.dealTerm(key: term.key, mine: mine, amount: 0)
            }
        }
        .padding(.leading, 12)
        .padding(.trailing, 4)
        .padding(.vertical, 4)
        .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
    }

    private func stepButton(_ glyph: String, label: String, disabled: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: glyph)
                .font(.system(size: 15, weight: .semibold))
                .foregroundColor(disabled ? Atlas.muted : Atlas.ink)
                .frame(width: 44, height: 44)
                .contentShape(Rectangle())
        }
        .disabled(disabled)
        .accessibilityLabel(label)
    }

    /// Their answer above the buttons, so it is in view as the terms change.
    private var dock: some View {
        VStack(alignment: .trailing, spacing: 8) {
            if let notice = snapshot.notice ?? game.problem {
                DealNote(text: notice, colour: Atlas.bad)
            }
            ForEach(Array(page.forecasts.enumerated()), id: \.offset) { _, f in
                DealNote(text: f.error ?? f.text, colour: f.error != nil ? Atlas.bad : toneColour(f.tone))
            }
            if let verdict = page.verdict {
                (Text(verdict.strong.map { "\($0) " } ?? "").bold() + Text(verdict.text))
                    .font(Atlas.body(14))
                    .foregroundColor(toneColour(verdict.tone))
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            if let blocked = page.blocked { DealNote(text: blocked) }
            HStack(spacing: 8) {
                if page.askFirst {
                    offerButton(filled: false)
                    askButton(filled: true)
                } else {
                    if page.deals { askButton(filled: false) }
                    offerButton(filled: true)
                }
            }
            if let when = page.when { DealNote(text: when) }
        }
    }

    private func askButton(filled: Bool) -> some View {
        Button { game.dealTakeIt() } label: {
            if filled { DealDockLabel(text: "What would it take?") } else { Text("What would it take?") }
        }
        .buttonStyle(AtlasButtonStyle(filled: filled))
        .disabled(!page.canAsk)
    }

    private func offerButton(filled: Bool) -> some View {
        Button { game.offerDeal() } label: {
            if filled { DealDockLabel(text: "Offer deal") } else { Text("Offer deal") }
        }
        .buttonStyle(AtlasButtonStyle(filled: filled))
        .disabled(page.blocked != nil)
    }
}

// MARK: Coalition

/// The coalition's call on the Rivals page's dock: the runaway in one line, the pact, what is queued (each with ×),
/// what declaring brings (said before the tap), and the one button: Join the coalition, or Declare War armed by a
/// first tap. An offer to answer takes the button; the call still reads above it.
struct CoalitionCallView: View {
    let call: CoalitionCall
    @ObservedObject var game: NativeGame
    let armed: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(call.line)
                .font(Atlas.title(15))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
            if let pact = call.pact { DealNote(text: pact) }
            ForEach(Array(call.queued.enumerated()), id: \.offset) { _, part in
                QueuedTrace(text: part.name, detail: part.when) {
                    game.cancelCoalition(part: part.cancel, team: part.team)
                }
            }
            ForEach(call.notes, id: \.self) { DealNote(text: $0, colour: armed ? Atlas.bad : Atlas.muted) }
            if let why = call.why { DealNote(text: why) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// Declare War from the coalition's call: the first tap arms it (the notes turn red), a second tap within 4 s
/// declares (a tap within 0.35 s of arming is ignored, so a double tap never declares).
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

/// The Score ledger: one empire a page, yours first, swiped through; every way it scores with its VP. Empires not
/// met yet are left out and counted.
struct LedgerPageView: View {
    let ledger: ScoreLedger
    let title: String
    @ObservedObject var game: NativeGame
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var index = 0

    var body: some View {
        PageFrame(title: title, dismiss: .back, onBack: { game.openRivals() }) {
            if ledger.pages.isEmpty {
                DealNote(text: "No empire to show yet.")
            } else {
                TabView(selection: $index) {
                    ForEach(Array(ledger.pages.enumerated()), id: \.offset) { n, page in
                        pageView(page)
                            .frame(maxHeight: .infinity, alignment: .top)
                            .tag(n)
                    }
                }
                .tabViewStyle(.page(indexDisplayMode: .always))
                .indexViewStyle(.page(backgroundDisplayMode: .always))
                .frame(minHeight: 460)
                .animation(reduceMotion ? nil : .easeOut(duration: 0.22), value: index)
                if ledger.pages.count > 1 {
                    DealNote(text: "Swipe for the next empire")
                }
            }
            if ledger.unmet > 0 {
                DealNote(text: ledger.unmet == 1 ? "1 empire not met yet" : "\(ledger.unmet) empires not met yet")
            }
        } dock: {
            Button { game.closeRivals() } label: { DealDockLabel(text: "Back to the map") }
                .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }

    private func pageView(_ page: LedgerPage) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .firstTextBaseline) {
                Text(page.name)
                    .font(Atlas.title(19))
                    .foregroundColor(Atlas.ink)
                    .accessibilityAddTraits(.isHeader)
                Spacer(minLength: 8)
                Text("\(page.vp)/\(page.target) VP")
                    .font(Atlas.number(16))
                    .foregroundColor(Atlas.ink)
            }
            Meter(value: page.vp, max: page.target, colour: Atlas.ink)
            if let hold = page.hold {
                Text(hold).font(Atlas.title(14)).foregroundColor(Atlas.accent)
            }
            if let gold = page.gold {
                DealNote(text: "\(gold) Gold")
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
        .padding(.bottom, 36)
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
                Meter(value: p.value, max: p.target, colour: Atlas.accent)
                Text(p.label).font(Atlas.body(12)).foregroundColor(Atlas.muted)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
        .accessibilityElement(children: .combine)
    }
}
