import SwiftUI

// The Research page (plans/native-client.md, Phase 2b; the web phone's pages/research/ResearchPage.tsx): what is being
// researched now, the queue in order, and every era as a list of technologies, each known, open or locked. A tap opens
// a technology's details over the list, where Research and + Queue are; opening one changes nothing. The session sends
// it as the snapshot's `research_page` while it is open (crates/native/src/research_page.rs), with every price, date
// and button already worked out; this file only draws it.

struct ResearchPageInfo: Decodable {
    let science: Int
    /// Where it comes from; none while nothing gives any.
    let sources: GoldSum?
    let known: Int
    let total: Int
    let now: ResearchNow?
    /// A Treatise takes all Science: the first in the queue waits.
    let paused: Bool
    /// The research goal, while nothing is queued: the core fills the queue with the way to it when the turn ends.
    let headingFor: ResearchHeading?
    /// Why research waits: a Treatise being paid, no Science.
    let notes: [String]
    /// Every queued technology in order, the one researched now first.
    let queue: [TechCardInfo]
    /// "3 queued · done turn 24".
    let summary: String
    /// "Masonry, then Mathematics, +2 more".
    let inOrder: String?
    /// The eras still to finish, then the finished ones.
    let eras: [ResearchEra]
    let knownEras: [ResearchEra]
    /// The technology the advisor points at.
    let advised: String?
    /// The technology whose details are open.
    let open: TechDetailInfo?

    var complete: Bool { known == total }
}

struct ResearchNow: Decodable {
    let tech: String
    let name: String
    let picture: PictureInfo
    let head: String
    let line: String
    let stored: Int
    let cost: Int
}

struct ResearchHeading: Decodable {
    let goal: ResearchGoalName
    let picture: PictureInfo
    let line: String
}

struct ResearchGoalName: Decodable {
    let item: String
    let name: String
}

enum TechState: String, Decodable {
    case known, researching, queued, open, locked
}

struct TechCardInfo: Decodable {
    let tech: String
    let name: String
    let picture: PictureInfo
    let state: TechState
    /// Its place in the queue, from 1.
    let order: Int?
    let cost: Int
    let when: String?
    let gives: String?
    let needs: String?
}

struct ResearchEra: Decodable {
    let era: Int
    let title: String
    let known: Int
    let total: Int
    /// Something in it is queued or can be researched now, so it starts unfolded.
    let open: Bool
    let techs: [TechCardInfo]
}

struct TechGift: Decodable {
    let line: String
    let note: String?
    let art: String?

    /// "Unlocks Granary: +2 Food"
    var inOneLine: String { note.map { "\(line): \($0)" } ?? line }
}

struct TechNeed: Decodable {
    let item: String
    let name: String
    let state: TechState
    let order: Int?
}

struct TechDetailInfo: Decodable {
    let tech: String
    let name: String
    let picture: PictureInfo
    let era: String
    let state: TechState
    let cost: Int
    let when: String
    let needs: [TechNeed]
    /// "3 older technologies", and which.
    let older: String?
    let olderNeeds: [TechNeed]
    let gives: [TechGift]
    let canResearch: Bool
    let canQueue: Bool
    let canGoFirst: Bool
    let canRemove: Bool
    let removes: String?
}

extension NativeGame {
    func openTech(_ tech: String) {
        Feel.select()
        send(["m": "open_tech", "tech": tech])
    }
    /// Back to the technology whose list led here, or to the page.
    func closeTech() { send(["m": "close_tech"]) }
    func closeEveryTech() { send(["m": "close_tech", "all": true]) }
    /// Research it now, after what it needs; the queue waits behind it.
    func researchTech(_ tech: String) { send(["m": "research", "tech": tech]) }
    func queueTech(_ tech: String) { send(["m": "queue_tech", "tech": tech]) }
    func researchFirst(_ tech: String) { send(["m": "research_first", "tech": tech]) }
    func removeTech(_ tech: String) { send(["m": "remove_tech", "tech": tech]) }
}

/// The page: the list, with a technology's details sliding over it. The list stays underneath, so Back returns to the
/// place it was scrolled to.
struct ResearchPageView: View {
    let page: ResearchPageInfo
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// When the details last closed.
    @State private var closed = Date.distantPast

    private var notice: String? { snapshot.notice ?? game.problem }

    var body: some View {
        ZStack {
            ResearchList(page: page, economy: snapshot.economy, notice: page.open == nil ? notice : nil, closed: closed,
                         game: game)
                .accessibilityHidden(page.open != nil)
            if let tech = page.open {
                TechDetailView(tech: tech, paused: page.paused, notice: notice, game: game)
                    .transition(reduceMotion ? .opacity : .move(edge: .trailing))
                    .zIndex(1)
            }
        }
        .animation(.easeOut(duration: 0.22), value: page.open != nil)
        .onChange(of: page.open != nil) { open in
            if !open { closed = Date() }
        }
        // After Research, + Queue and Remove, once VoiceOver has moved to the list.
        .onChange(of: [page.summary] + page.queue.map(\.tech)) { said in
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { OnlineWords.announce(said[0]) }
        }
    }
}

/// A card that answers a press where its own paper covers `RowStyle`'s shade.
private struct CardStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .opacity(configuration.isPressed ? 0.7 : 1)
            .scaleEffect(configuration.isPressed && !UIAccessibility.isReduceMotionEnabled ? 0.985 : 1)
    }
}

/// What the last tap was refused for, in the dock above the button.
private struct ResearchNotice: View {
    let text: String

    var body: some View {
        Text(text)
            .font(Atlas.body(14))
            .foregroundColor(Atlas.bad)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// A place in the queue, in Science's blue.
private struct QueueNumber: View {
    let order: Int

    var body: some View {
        Text("\(order)")
            .font(Atlas.number(13))
            .foregroundColor(Atlas.paper)
            .padding(.horizontal, 6)
            .frame(minWidth: 26, minHeight: 26)
            .background(Capsule().fill(Atlas.science))
            .fixedSize()
            .accessibilityLabel("Number \(order)")
    }
}

/// Where a technology stands: its place in the queue, a check once known, a lock while it needs others, + when it can
/// be researched. Hidden from VoiceOver, which hears `TechState.words`.
private struct TechMark: View {
    let state: TechState
    let order: Int?

    var body: some View {
        mark.accessibilityHidden(true)
    }

    @ViewBuilder private var mark: some View {
        if let order {
            QueueNumber(order: order)
        } else if state == .known {
            GameIcon(name: "ui-check", size: 16)
                .foregroundColor(Atlas.good)
                .frame(width: 26)
        } else if state == .locked {
            GameIcon(name: "mark-lock", size: 16)
                .foregroundColor(Atlas.muted)
                .frame(width: 26)
        } else {
            Image(systemName: "plus")
                .font(.system(size: 13, weight: .semibold))
                .foregroundColor(Atlas.ink)
                .frame(width: 26, height: 26)
                .overlay(Circle().strokeBorder(Atlas.ink, lineWidth: 1))
        }
    }
}

private extension TechState {
    func words(order: Int?, paused: Bool = false) -> String {
        switch self {
        case .known: return "Known"
        case .researching: return paused ? "First in the queue" : "Researching now"
        case .queued: return "Number \(order ?? 0) in the queue"
        case .open: return "You can research it now"
        case .locked: return "Needs others first"
        }
    }
}

// MARK: The list

private struct ResearchList: View {
    let page: ResearchPageInfo
    let economy: EconomySnapshot?
    let notice: String?
    /// When a technology's details last closed: its Research button lay where this page's Done is.
    let closed: Date
    @ObservedObject var game: NativeGame
    /// The eras the player folded or unfolded, over how the session sent them.
    @State private var unfolded: [Int: Bool] = [:]
    @State private var knownOpen = false
    @State private var sourcesOpen = false
    /// The advisor's pick the list last scrolled to.
    @State private var revealed: String?

    private func isOpen(_ era: ResearchEra) -> Bool { unfolded[era.era] ?? era.open }

    var body: some View {
        // Around the page, whose scroll view it moves: a reader inside a scroll view finds none.
        ScrollViewReader { proxy in
            PageFrame(title: "Research", kicker: "\(page.science) Science a turn · \(page.known) of \(page.total) known",
                      dismiss: .close, onBack: { game.closePicker() }) {
                if page.complete, let options = economy?.conversion {
                    EconomyConversionPanel(options: options, game: game)
                } else if !page.complete {
                    now
                }
                ForEach(page.notes, id: \.self) { note in
                    Text(note)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
                if page.queue.count > 1 { queue }
                // What can be chosen, then the goal, then what is finished.
                ForEach(page.eras, id: \.era) { era in
                    section(era)
                }
                if !page.complete, let economy {
                    VStack(spacing: 0) { EconomyResearchGoalRow(goal: economy.researchGoal, art: economy.researchGoalArt, game: game) }
                        .rowGroup()
                }
                if !page.knownEras.isEmpty { finished }
                if let sources = page.sources {
                    VStack(alignment: .leading, spacing: 8) {
                        fold(sources.title, sources.total.value, open: sourcesOpen) { sourcesOpen.toggle() }
                        if sourcesOpen { GoldSumTable(sum: sources) }
                    }
                }
            } dock: {
                VStack(spacing: 8) {
                    if let notice { ResearchNotice(text: notice) }
                    // Across the page, where two long names fit at 320 points.
                    if let order = page.inOrder {
                        Text(order)
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.muted)
                            .fixedSize(horizontal: false, vertical: true)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    HStack(spacing: 12) {
                        Text(page.summary)
                            .font(Atlas.body(14))
                            .foregroundColor(Atlas.ink)
                            .fixedSize(horizontal: false, vertical: true)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        Button {
                            // The second tap of a double tap on Research is not Done.
                            guard Date().timeIntervalSince(closed) > 0.35 else { return }
                            Feel.select()
                            game.closePicker()
                        } label: {
                            Text(page.queue.isEmpty ? "Back to the map" : "Done").frame(minWidth: 132)
                        }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                    }
                }
            }
            .onAppear { reveal(proxy, page.advised) }
            .onChange(of: page.advised) { advised in reveal(proxy, advised) }
        }
    }

    /// Bring the technology the advisor names into view, once for each pick: the advice stops while its details are
    /// open and comes back with the list, which stays where the player left it.
    private func reveal(_ proxy: ScrollViewProxy, _ advised: String?) {
        guard let tech = advised, tech != revealed else { return }
        revealed = tech
        if let era = page.eras.first(where: { $0.techs.contains { $0.tech == tech } }) { unfolded[era.era] = true }
        let glide: Animation? = UIAccessibility.isReduceMotionEnabled ? nil : .easeOut(duration: 0.2)
        DispatchQueue.main.async { withAnimation(glide) { proxy.scrollTo(tech, anchor: .center) } }
    }

    @ViewBuilder private var now: some View {
        if let now = page.now {
            Button { game.openTech(now.tech) } label: {
                HStack(spacing: 12) {
                    GamePicture(now.picture, size: 56, frame: .plain)
                    VStack(alignment: .leading, spacing: 3) {
                        Text(now.head)
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.muted)
                        Text(now.name)
                            .font(Atlas.title(21))
                            .foregroundColor(Atlas.ink)
                            .fixedSize(horizontal: false, vertical: true)
                        HStack(spacing: 8) {
                            Meter(value: now.stored, max: now.cost, colour: Atlas.science)
                            YieldFigure(figure: "\(now.stored)/\(now.cost)", unit: "science", size: 13)
                        }
                        Text(now.line)
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.ink)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(12)
                .background(RoundedRectangle(cornerRadius: 12).fill(Atlas.vellum))
                .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Atlas.ink, lineWidth: 1))
                .contentShape(Rectangle())
            }
            .buttonStyle(CardStyle())
            .accessibilityElement(children: .combine)
            .accessibilityHint("Shows its details")
        } else if let heading = page.headingFor {
            Button { game.openTech(heading.goal.item) } label: {
                HStack(spacing: 12) {
                    GamePicture(heading.picture, size: 56, frame: .plain)
                    VStack(alignment: .leading, spacing: 3) {
                        Text("Heading for \(heading.goal.name)")
                            .font(Atlas.title(19))
                            .foregroundColor(Atlas.ink)
                            .fixedSize(horizontal: false, vertical: true)
                        Text(heading.line)
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.muted)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(12)
                .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Atlas.rule, lineWidth: 1))
                .contentShape(Rectangle())
            }
            .buttonStyle(CardStyle())
            .accessibilityElement(children: .combine)
            .accessibilityHint("Shows its details")
        } else {
            HStack(spacing: 12) {
                GameIcon(name: "yield-science", size: 26)
                    .foregroundColor(Atlas.science)
                    .frame(width: 56, height: 56)
                VStack(alignment: .leading, spacing: 3) {
                    Text("Nothing is being researched")
                        .font(Atlas.title(19))
                        .foregroundColor(Atlas.ink)
                        .fixedSize(horizontal: false, vertical: true)
                    Text("Tap a technology to choose")
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                }
                Spacer(minLength: 0)
            }
            .padding(12)
            .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Atlas.rule, lineWidth: 1))
            .accessibilityElement(children: .combine)
        }
    }

    /// What follows, in order: a tap opens one to move or remove it.
    private var queue: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Next")
            VStack(spacing: 0) {
                ForEach(page.queue.dropFirst(), id: \.tech) { tech in
                    if tech.order != 2 { RowSeparator() }
                    Button { game.openTech(tech.tech) } label: {
                        HStack(spacing: 10) {
                            QueueNumber(order: tech.order ?? 0)
                            // The date under the name, which needs the row's width at 320 points.
                            VStack(alignment: .leading, spacing: 2) {
                                Text(tech.name)
                                    .font(Atlas.body(16))
                                    .foregroundColor(Atlas.ink)
                                    .fixedSize(horizontal: false, vertical: true)
                                if let when = tech.when {
                                    Text(when)
                                        .font(Atlas.body(13))
                                        .foregroundColor(Atlas.muted)
                                        .fixedSize(horizontal: false, vertical: true)
                                }
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            Image(systemName: "chevron.right")
                                .font(.system(size: 12, weight: .semibold))
                                .foregroundColor(Atlas.muted)
                                .accessibilityHidden(true)
                        }
                        .padding(.vertical, 8)
                        .padding(.horizontal, 12)
                        .frame(maxWidth: .infinity, minHeight: 44)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(RowStyle())
                    .accessibilityElement(children: .combine)
                    .accessibilityHint("Shows its details")
                }
            }
            .rowGroup()
        }
    }

    private func section(_ era: ResearchEra) -> some View {
        let open = isOpen(era)
        return VStack(alignment: .leading, spacing: 8) {
            fold(era.title, "\(era.known) of \(era.total) known", open: open) { unfolded[era.era] = !open }
            if open { cards(era) }
        }
    }

    /// The finished eras, under one heading.
    private var finished: some View {
        VStack(alignment: .leading, spacing: 8) {
            fold("Finished eras", "\(page.knownEras.reduce(0) { $0 + $1.total }) technologies", open: knownOpen) { knownOpen.toggle() }
            if knownOpen {
                ForEach(page.knownEras, id: \.era) { era in
                    Text(era.title)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.muted)
                        .accessibilityAddTraits(.isHeader)
                    cards(era)
                }
            }
        }
    }

    /// A heading that folds what is under it.
    private func fold(_ title: String, _ count: String, open: Bool, _ toggle: @escaping () -> Void) -> some View {
        Button {
            Feel.select()
            toggle()
        } label: {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(title)
                    .font(Atlas.title(19))
                    .foregroundColor(Atlas.ink)
                Spacer(minLength: 8)
                Text(count)
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
                Image(systemName: open ? "chevron.up" : "chevron.down")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundColor(Atlas.ink)
                    .accessibilityHidden(true)
            }
            .frame(maxWidth: .infinity, minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
        .accessibilityValue(open ? "Open" : "Closed")
    }

    private func cards(_ era: ResearchEra) -> some View {
        ForEach(era.techs, id: \.tech) { tech in
            TechCardRow(tech: tech, paused: page.paused) { game.openTech(tech.tech) }
                .advisorRing(game.ringed == "tech" && page.advised == tech.tech, corner: 14)
                .id(tech.tech)
        }
    }
}

/// One technology: raised with a + when it can be researched, one quiet line with a check once known, dashed and grey
/// while it needs others, its place in the queue as a number and a thin edge in Science's blue.
private struct TechCardRow: View {
    let tech: TechCardInfo
    let paused: Bool
    let open: () -> Void

    private var known: Bool { tech.state == .known }
    private var locked: Bool { tech.state == .locked }

    private var words: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(tech.name)
                .font(Atlas.title(known ? 17 : 19))
                .foregroundColor(locked ? Atlas.muted : Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
            if !known {
                HStack(spacing: 6) {
                    YieldFigure(figure: "\(tech.cost)", unit: "science", size: 13)
                    if let when = tech.when {
                        Text("· \(when)")
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.ink)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
                ForEach([tech.gives, tech.needs].compactMap { $0 }, id: \.self) { line in
                    Text(line)
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var edge: some View {
        let shape = RoundedRectangle(cornerRadius: 12)
        return shape.strokeBorder(tech.order == nil ? Atlas.rule : Atlas.science,
                                  style: StrokeStyle(lineWidth: 1, dash: locked && tech.order == nil ? [4, 3] : []))
            // A known one has a green bar down its leading side, as on the web.
            .overlay(alignment: .leading) {
                if known { Rectangle().fill(Atlas.good).frame(width: 4) }
            }
            .clipShape(shape)
    }

    var body: some View {
        Button(action: open) {
            HStack(spacing: 10) {
                GamePicture(tech.picture, size: known ? 28 : 42, frame: .plain, dimmed: locked)
                words
                TechMark(state: tech.state, order: tech.order)
            }
            .padding(.vertical, known ? 4 : 8)
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 44)
            .background(
                RoundedRectangle(cornerRadius: 12)
                    .fill(locked || known ? Color.clear : Atlas.vellum)
                    .shadow(color: Atlas.ink.opacity(locked || known ? 0 : 0.18), radius: 1, y: 1)
            )
            .overlay(edge)
            .contentShape(Rectangle())
        }
        .buttonStyle(CardStyle())
        .accessibilityElement(children: .combine)
        .accessibilityValue(tech.state.words(order: tech.order, paused: paused))
        .accessibilityHint("Shows its details")
    }
}

// MARK: A technology's details

private struct TechDetailView: View {
    let tech: TechDetailInfo
    let paused: Bool
    let notice: String?
    @ObservedObject var game: NativeGame

    var body: some View {
        PageFrame(title: tech.name, kicker: tech.era, part: tech.tech, onBack: { game.closeTech() }) {
            HStack(alignment: .center, spacing: 14) {
                GamePicture(tech.picture, size: 84, frame: .plain)
                VStack(alignment: .leading, spacing: 6) {
                    if tech.state != .known {
                        YieldFigure(figure: "\(tech.cost)", unit: "science", size: 20)
                    }
                    Text(tech.when)
                        .font(Atlas.body(15))
                        .foregroundColor(Atlas.ink)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            needs
            gives
            if let removes = tech.removes {
                Text(removes)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
        } dock: {
            VStack(alignment: .trailing, spacing: 8) {
                if let notice { ResearchNotice(text: notice) }
                HStack(spacing: 8) { buttons }
            }
        }
    }

    private func button(_ title: String, filled: Bool = false, spoken: String? = nil,
                        _ act: @escaping () -> Void) -> some View {
        Button(action: act) {
            Text(title).frame(minWidth: filled ? 132 : 0)
        }
        .buttonStyle(AtlasButtonStyle(filled: filled))
        .accessibilityLabel(spoken ?? title)
        .disabled(game.busy)
    }

    @ViewBuilder private var buttons: some View {
        if tech.canQueue { button("+ Queue") { game.queueTech(tech.tech) } }
        if tech.canRemove { button("Remove", spoken: "Remove \(tech.name) from the queue") { game.removeTech(tech.tech) } }
        if tech.canResearch {
            button("Research", filled: true) { game.researchTech(tech.tech) }
                .advisorRing(game.ringed == "startResearch")
        } else if tech.canGoFirst {
            button("Research first", filled: true) { game.researchFirst(tech.tech) }
        } else {
            button("All technologies", filled: true) {
                Feel.select()
                game.closeEveryTech()
            }
        }
    }

    @ViewBuilder private var needs: some View {
        if !tech.needs.isEmpty { needList("Needs first", tech.needs) }
        if let older = tech.older {
            needList(tech.needs.isEmpty ? "Needs \(older) first" : "And \(older)", tech.olderNeeds)
        }
    }

    /// Technologies it needs, each with where it stands; a tap opens one, and Back returns here.
    private func needList(_ title: String, _ list: [TechNeed]) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: title)
            VStack(spacing: 0) {
                ForEach(Array(list.enumerated()), id: \.element.item) { index, need in
                    if index > 0 { RowSeparator() }
                    Button { game.openTech(need.item) } label: {
                        HStack(spacing: 10) {
                            Text(need.name)
                                .font(Atlas.body(16))
                                .foregroundColor(Atlas.ink)
                                .fixedSize(horizontal: false, vertical: true)
                            Spacer(minLength: 8)
                            TechMark(state: need.state, order: need.order)
                            Image(systemName: "chevron.right")
                                .font(.system(size: 12, weight: .semibold))
                                .foregroundColor(Atlas.muted)
                                .accessibilityHidden(true)
                        }
                        .padding(.horizontal, 12)
                        .frame(maxWidth: .infinity, minHeight: 44)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(RowStyle())
                    .accessibilityElement(children: .combine)
                    .accessibilityValue(need.state.words(order: need.order, paused: paused))
                    .accessibilityHint("Shows its details")
                }
            }
            .rowGroup()
        }
    }

    private var gives: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "What it gives")
            if tech.gives.isEmpty {
                Text("Nothing new by itself")
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.muted)
            } else {
                VStack(spacing: 0) {
                    ForEach(Array(tech.gives.enumerated()), id: \.offset) { index, gift in
                        if index > 0 { RowSeparator() }
                        HStack(spacing: 10) {
                            GamePicture(art: gift.art, icon: "effect-insight", size: 42, frame: .plain)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(gift.line)
                                    .font(Atlas.body(16))
                                    .foregroundColor(Atlas.ink)
                                    .fixedSize(horizontal: false, vertical: true)
                                if let note = gift.note { YieldFigures(words: note) }
                            }
                            Spacer(minLength: 0)
                        }
                        .padding(.vertical, 6)
                        .padding(.horizontal, 12)
                        .accessibilityElement(children: .combine)
                    }
                }
                .rowGroup()
            }
        }
    }
}
