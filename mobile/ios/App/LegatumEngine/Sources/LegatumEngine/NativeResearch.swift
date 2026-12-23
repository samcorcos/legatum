import SwiftUI

// The Research page (plans/native-client.md, Phase 2b; the web phone's pages/research/ResearchPage.tsx): what is being
// researched now, the queue in order, and every era as a list of technologies, each known, open or locked. A tap opens
// a technology's details over the list, where Research and + Queue are; opening one changes nothing. The session sends
// it as the snapshot's `research_page` while it is open (crates/native/src/research_page.rs), with every price, date
// and button already worked out; this file only draws it.

struct ResearchPageInfo: Decodable {
    let science: Int
    let known: Int
    let total: Int
    let now: ResearchNow?
    /// Why research waits: a Treatise being paid, no Science.
    let notes: [String]
    /// Every queued technology in order, the one researched now first.
    let queue: [TechCardInfo]
    /// "3 queued · done turn 24".
    let summary: String
    let eras: [ResearchEra]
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
}

struct TechNeed: Decodable {
    let item: String
    let name: String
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
    let older: String?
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
    func closeTech() { send(["m": "close_tech"]) }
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

    private var notice: String? { snapshot.notice ?? game.problem }

    var body: some View {
        ZStack {
            ResearchList(page: page, economy: snapshot.economy, notice: page.open == nil ? notice : nil, game: game)
                .accessibilityHidden(page.open != nil)
            if let tech = page.open {
                TechDetailView(tech: tech, notice: notice, game: game)
                    .transition(reduceMotion ? .opacity : .move(edge: .trailing))
                    .zIndex(1)
            }
        }
        .animation(.easeOut(duration: 0.22), value: page.open != nil)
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
    }
}

// MARK: The list

private struct ResearchList: View {
    let page: ResearchPageInfo
    let economy: EconomySnapshot?
    let notice: String?
    @ObservedObject var game: NativeGame
    /// The eras the player folded or unfolded, over how the session sent them.
    @State private var unfolded: [Int: Bool] = [:]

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
                ForEach(page.eras, id: \.era) { era in
                    section(era)
                }
                if !page.complete, let economy {
                    VStack(spacing: 0) { EconomyResearchGoalRow(goal: economy.researchGoal, art: economy.researchGoalArt, game: game) }
                        .rowGroup()
                }
            } dock: {
                VStack(spacing: 8) {
                    if let notice { ResearchNotice(text: notice) }
                    HStack(spacing: 12) {
                        Text(page.summary)
                            .font(Atlas.body(14))
                            .foregroundColor(Atlas.ink)
                            .fixedSize(horizontal: false, vertical: true)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        Button {
                            Feel.select()
                            game.closePicker()
                        } label: {
                            Text("Done").frame(minWidth: 100)
                        }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                    }
                }
            }
            .onAppear { reveal(proxy) }
            .onChange(of: page.advised) { _ in reveal(proxy) }
        }
    }

    /// Bring the technology the advisor names into view.
    private func reveal(_ proxy: ScrollViewProxy) {
        guard let tech = page.advised else { return }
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
            .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Atlas.rule, style: StrokeStyle(lineWidth: 1, dash: [4, 3])))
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
                            Text(tech.name)
                                .font(Atlas.body(16))
                                .foregroundColor(Atlas.ink)
                                .fixedSize(horizontal: false, vertical: true)
                            Spacer(minLength: 8)
                            Text(tech.when ?? "")
                                .font(Atlas.body(13))
                                .foregroundColor(Atlas.muted)
                                .fixedSize(horizontal: false, vertical: true)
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
                    .accessibilityHint("Move or remove it")
                }
            }
            .rowGroup()
        }
    }

    private func section(_ era: ResearchEra) -> some View {
        let open = isOpen(era)
        return VStack(alignment: .leading, spacing: 8) {
            Button {
                Feel.select()
                unfolded[era.era] = !open
            } label: {
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Text(era.title)
                        .font(Atlas.title(19))
                        .foregroundColor(Atlas.ink)
                    Spacer(minLength: 8)
                    Text("\(era.known) of \(era.total) known")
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
            if open {
                ForEach(era.techs, id: \.tech) { tech in
                    TechCardRow(tech: tech) { game.openTech(tech.tech) }
                        .advisorRing(game.ringed == "tech" && page.advised == tech.tech, corner: 14)
                        .id(tech.tech)
                }
            }
        }
    }
}

/// One technology: raised with a + when it can be researched, one quiet line with a check once known, dashed and grey
/// while it needs others, its place in the queue in blue.
private struct TechCardRow: View {
    let tech: TechCardInfo
    let open: () -> Void

    private var known: Bool { tech.state == .known }
    private var locked: Bool { tech.state == .locked }

    private var spoken: String {
        switch tech.state {
        case .known: return "Known"
        case .researching: return "Researching now"
        case .queued: return "Number \(tech.order ?? 0) in the queue"
        case .open: return "You can research it now"
        case .locked: return "Locked"
        }
    }

    @ViewBuilder private var mark: some View {
        if let order = tech.order {
            QueueNumber(order: order)
        } else if known {
            GameIcon(name: "ui-check", size: 16)
                .foregroundColor(Atlas.good)
                .frame(width: 26)
        } else if locked {
            GameIcon(name: "mark-lock", size: 16)
                .foregroundColor(Atlas.muted)
                .frame(width: 26)
        } else {
            Image(systemName: "plus")
                .font(.system(size: 13, weight: .semibold))
                .foregroundColor(Atlas.ink)
                .frame(width: 26, height: 26)
                .overlay(Circle().strokeBorder(Atlas.ink, lineWidth: 1))
                .accessibilityHidden(true)
        }
    }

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
        let ink = tech.order != nil ? Atlas.science : Atlas.rule
        return shape.strokeBorder(ink, style: StrokeStyle(lineWidth: 1, dash: locked ? [4, 3] : []))
    }

    var body: some View {
        Button(action: open) {
            HStack(spacing: 10) {
                GamePicture(tech.picture, size: known ? 28 : 42, frame: .plain, dimmed: locked)
                words
                mark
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
        .accessibilityValue(spoken)
        .accessibilityHint("Shows its details")
    }
}

// MARK: A technology's details

private struct TechDetailView: View {
    let tech: TechDetailInfo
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
            if !tech.needs.isEmpty || tech.older != nil { needs }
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

    private func button(_ title: String, filled: Bool = false, _ act: @escaping () -> Void) -> some View {
        Button(action: act) {
            Text(title).frame(minWidth: filled ? 100 : 0)
        }
        .buttonStyle(AtlasButtonStyle(filled: filled))
        .disabled(game.busy)
    }

    @ViewBuilder private var buttons: some View {
        if tech.canQueue { button("+ Queue") { game.queueTech(tech.tech) } }
        if tech.canRemove { button("Remove") { game.removeTech(tech.tech) } }
        if tech.canResearch {
            button("Research", filled: true) { game.researchTech(tech.tech) }
                .advisorRing(game.ringed == "startResearch")
        } else if tech.canGoFirst {
            button("Research first", filled: true) { game.researchFirst(tech.tech) }
        } else {
            button("All technologies", filled: true) {
                Feel.select()
                game.closeTech()
            }
        }
    }

    private var needs: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Needs first")
            VStack(spacing: 0) {
                ForEach(Array(tech.needs.enumerated()), id: \.element.item) { index, need in
                    if index > 0 { RowSeparator() }
                    Button { game.openTech(need.item) } label: {
                        HStack {
                            Text(need.name)
                                .font(Atlas.body(16))
                                .foregroundColor(Atlas.ink)
                                .fixedSize(horizontal: false, vertical: true)
                            Spacer(minLength: 8)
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
                }
                if let older = tech.older {
                    if !tech.needs.isEmpty { RowSeparator() }
                    Text(older)
                        .font(Atlas.body(16))
                        .foregroundColor(Atlas.muted)
                        .padding(.horizontal, 12)
                        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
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
                                if let note = gift.note {
                                    Text(note)
                                        .font(Atlas.body(13))
                                        .foregroundColor(Atlas.muted)
                                        .fixedSize(horizontal: false, vertical: true)
                                }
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
