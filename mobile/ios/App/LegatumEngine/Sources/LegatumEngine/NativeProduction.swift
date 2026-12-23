import SwiftUI

// The Production page (plans/native-client.md, Phase 2b; the web phone's trays/CityTray.tsx and BuildDetail.tsx): what
// a city makes now, the queue after it, and every build by kind. A tap opens a build's details over the list, where
// Build and + Queue are; opening one changes nothing. The session sends it as the snapshot's `production_page` while it
// is open (crates/native/src/production_page.rs), with every price, date and button already worked out.

struct ProductionPageInfo: Decodable {
    let city: UInt32
    let name: String
    /// "6 Production a turn".
    let rate: String
    let rows: [PickerRow]
    /// One a row, in the rows' order.
    let cards: [BuildCardInfo]
    let current: Int?
    let groups: [BuildGroupInfo]
    let now: BuildNowInfo?
    /// What the page says while nothing is queued.
    let idle: BuildIdleInfo?
    let queue: [QueuedBuildInfo]
    let open: BuildDetailInfo?
}

struct BuildCardInfo: Decodable {
    let picture: PictureInfo
    /// None for a project, which runs until changed.
    let price: PriceInfo?
    let state: BuildState
    let when: String?
    /// How many copies the queue holds, the one being made included.
    let queued: Int
}

enum BuildState: String, Decodable {
    case active, ready, waiting, later
}

struct BuildGroupInfo: Decodable {
    let title: String
    let rows: [Int]
}

struct BuildArtInfo: Decodable {
    let picture: PictureInfo
    let price: PriceInfo?
}

struct BuildNowInfo: Decodable {
    let item: JSONValue
    let name: String
    let art: BuildArtInfo
    let head: String
    let line: String
    let stored: Int
}

struct BuildIdleInfo: Decodable {
    let head: String
    let line: String
}

struct QueuedBuildInfo: Decodable {
    let index: Int
    let name: String
    let note: String

    /// Its row's id: a number would be taken for a build's row when the page scrolls to the advised one.
    var key: String { "queue \(index)" }
}

struct BuildFact: Decodable {
    let icon: String
    let value: String
    let word: String
    let bad: Bool
}

struct BuildDetailInfo: Decodable {
    let item: JSONValue
    let row: Int
    let art: BuildArtInfo
    let classLine: String
    let facts: [BuildFact]
    let effect: String?
    let notes: [String]
    /// "Build", or "Build now" over a build in hand; nil when it can't start.
    let build: String?
    let canQueue: Bool
}

extension NativeGame {
    func openBuild(_ item: JSONValue) {
        Feel.select()
        send(["m": "open_build", "item": item.any])
    }
    func closeBuild() { send(["m": "close_build"]) }
    /// Make it now: it goes first and the page closes.
    func build(_ item: JSONValue, in city: UInt32) { send(["m": "build", "city": Int(city), "item": item.any]) }
    func queueBuild(_ item: JSONValue) { send(["m": "queue_build", "item": item.any]) }
    func raiseBuild(_ index: Int) { send(["m": "raise_build", "index": index]) }
    func removeBuild(_ index: Int) { send(["m": "remove_build", "index": index]) }
}

/// The page: the list, with a build's details sliding over it. The list stays underneath, so Back returns to the place
/// it was scrolled to.
struct ProductionPageView: View {
    let page: ProductionPageInfo
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// When the details last closed.
    @State private var closed = Date.distantPast

    private var notice: String? { snapshot.notice ?? game.problem }

    /// The queue in order, for VoiceOver.
    private var spoken: String {
        guard let now = page.now else { return page.idle?.head ?? "" }
        return "In the queue: " + ([now.name] + page.queue.map(\.name)).joined(separator: ", then ")
    }

    var body: some View {
        ZStack {
            ProductionList(page: page, notice: page.open == nil ? notice : nil, closed: closed,
                           back: snapshot.cityPage == nil ? "Back to the map" : "Back to the city", game: game)
                .accessibilityHidden(page.open != nil)
            if let build = page.open, page.rows.indices.contains(build.row) {
                BuildDetailView(build: build, row: page.rows[build.row], when: page.cards[build.row].when,
                                city: page.city, cityName: page.name, notice: notice, game: game)
                    .transition(reduceMotion ? .opacity : .move(edge: .trailing))
                    .zIndex(1)
            }
        }
        .animation(.easeOut(duration: 0.22), value: page.open != nil)
        .onChange(of: page.open != nil) { open in
            if !open { closed = Date() }
        }
        // After + Queue, a move or a removal, once VoiceOver has moved to the list.
        .onChange(of: spoken) { said in
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { OnlineWords.announce(said) }
        }
    }
}

/// What the last tap was refused for, in the dock above the button.
private struct ProductionNotice: View {
    let text: String

    var body: some View {
        Text(text)
            .font(Atlas.body(14))
            .foregroundColor(Atlas.bad)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// "3 turns" beside a clock.
private struct TurnsLabel: View {
    let text: String
    var size: CGFloat = 13

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 4) {
            Image(systemName: "hourglass")
                .font(.system(size: size - 2, weight: .semibold))
                .accessibilityHidden(true)
            Text(text)
                .font(Atlas.body(size))
                .fixedSize(horizontal: false, vertical: true)
        }
        .foregroundColor(Atlas.ink)
    }
}

// MARK: The list

private struct ProductionList: View {
    let page: ProductionPageInfo
    let notice: String?
    /// When a build's details last closed: their + Queue lay where this page's Done is.
    let closed: Date
    /// Where this page was opened from, on its button while nothing is queued.
    let back: String
    @ObservedObject var game: NativeGame
    /// The advisor's row the list last scrolled to.
    @State private var revealed: Int?

    /// Bring the row the advisor names into view, once for each pick: the advice stops while details are open and comes
    /// back with the list, which stays where the player left it.
    private func reveal(_ proxy: ScrollViewProxy, _ advised: Int?) {
        guard let row = advised, row != revealed else { return }
        revealed = row
        let glide: Animation? = UIAccessibility.isReduceMotionEnabled ? nil : .easeOut(duration: 0.2)
        DispatchQueue.main.async { withAnimation(glide) { proxy.scrollTo(row, anchor: .center) } }
    }

    private var summary: String {
        let count = page.queue.count + (page.now == nil ? 0 : 1)
        return count == 0 ? page.idle?.head ?? "" : "\(count) in the queue"
    }

    var body: some View {
        // Around the page, whose scroll view it moves: a reader inside a scroll view finds none.
        ScrollViewReader { proxy in
            PageFrame(title: "Production", kicker: "\(page.name) · \(page.rate)", dismiss: .close,
                      onBack: { game.closePicker() }) {
                now
                if !page.queue.isEmpty { queue }
                ForEach(page.groups, id: \.title) { group in
                    VStack(alignment: .leading, spacing: 8) {
                        SectionHeading(title: group.title)
                        VStack(spacing: 0) {
                            ForEach(group.rows, id: \.self) { index in
                                if index != group.rows.first { RowSeparator() }
                                BuildRow(row: page.rows[index], card: page.cards[index],
                                         ringed: game.advisedRow == index) { game.openBuild(page.rows[index].item) }
                                    .id(index)
                            }
                        }
                        .rowGroup()
                    }
                }
            } dock: {
                VStack(spacing: 8) {
                    if let notice { ProductionNotice(text: notice) }
                    HStack(spacing: 12) {
                        Text(summary)
                            .font(Atlas.body(14))
                            .foregroundColor(Atlas.ink)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        Button {
                            // The second tap of a double tap on + Queue is not Done.
                            guard Date().timeIntervalSince(closed) > 0.35 else { return }
                            Feel.select()
                            game.closePicker()
                        } label: {
                            Text(page.idle == nil ? "Done" : back).frame(minWidth: 132)
                        }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                    }
                }
            }
            .onAppear { reveal(proxy, game.advisedRow) }
            .onChange(of: game.advisedRow) { row in reveal(proxy, row) }
        }
    }

    private func iconButton(_ symbol: String, _ label: String, _ act: @escaping () -> Void) -> some View {
        Button(action: act) {
            Image(systemName: symbol)
                .font(.system(size: 14, weight: .semibold))
                .foregroundColor(Atlas.ink)
                .frame(width: 44, height: 44)
                .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .disabled(game.busy)
        .accessibilityLabel(label)
    }

    @ViewBuilder private var now: some View {
        if let now = page.now {
            HStack(spacing: 0) {
                Button { game.openBuild(now.item) } label: {
                    HStack(spacing: 12) {
                        GamePicture(now.art.picture, size: 56)
                        VStack(alignment: .leading, spacing: 3) {
                            Text(now.head)
                                .font(Atlas.body(13))
                                .foregroundColor(Atlas.muted)
                            Text(now.name)
                                .font(Atlas.title(21))
                                .foregroundColor(Atlas.ink)
                                .fixedSize(horizontal: false, vertical: true)
                            if let price = now.art.price {
                                HStack(spacing: 8) {
                                    Meter(value: now.stored, max: price.amount, colour: Atlas.yield(price.unit))
                                    YieldFigure(figure: "\(now.stored)/\(price.amount)", unit: price.unit, size: 13)
                                }
                            }
                            Text(now.line)
                                .font(Atlas.body(13))
                                .foregroundColor(Atlas.ink)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .padding([.leading, .vertical], 12)
                    .contentShape(Rectangle())
                }
                .buttonStyle(RowStyle())
                .accessibilityElement(children: .combine)
                .accessibilityHint("Shows its details")
                iconButton("xmark", "Stop building \(now.name)") { game.removeBuild(0) }
            }
            .background(RoundedRectangle(cornerRadius: 12).fill(Atlas.vellum))
            .clipShape(RoundedRectangle(cornerRadius: 12))
            .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Atlas.ink, lineWidth: 1))
        } else if let idle = page.idle {
            VStack(alignment: .leading, spacing: 3) {
                Text(idle.head)
                    .font(Atlas.title(19))
                    .foregroundColor(Atlas.ink)
                Text(idle.line)
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
            }
            .padding(12)
            .frame(maxWidth: .infinity, alignment: .leading)
            .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Atlas.rule, lineWidth: 1))
            .accessibilityElement(children: .combine)
        }
    }

    private var queue: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Next")
            VStack(spacing: 0) {
                ForEach(page.queue, id: \.key) { build in
                    if build.index != page.queue.first?.index { RowSeparator() }
                    HStack(spacing: 0) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("\(build.index + 1). \(build.name)")
                                .font(Atlas.body(16))
                                .foregroundColor(Atlas.ink)
                                .fixedSize(horizontal: false, vertical: true)
                            if !build.note.isEmpty {
                                Text(build.note)
                                    .font(Atlas.body(13))
                                    .foregroundColor(Atlas.muted)
                                    .fixedSize(horizontal: false, vertical: true)
                            }
                        }
                        .padding(.vertical, 8)
                        .padding(.leading, 12)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .accessibilityElement(children: .combine)
                        iconButton("arrow.up", "Move \(build.name) up") { game.raiseBuild(build.index) }
                        iconButton("xmark", "Remove \(build.name) from the queue") { game.removeBuild(build.index) }
                    }
                }
            }
            .rowGroup()
        }
    }
}

/// One build: its painting, name, cost and turns, or why it can't start.
private struct BuildRow: View {
    let row: PickerRow
    let card: BuildCardInfo
    let ringed: Bool
    let open: () -> Void

    private var can: Bool { card.state == .ready || card.state == .active }

    var body: some View {
        Button(action: open) {
            HStack(spacing: 10) {
                GamePicture(card.picture, size: 42, dimmed: !can)
                VStack(alignment: .leading, spacing: 2) {
                    Text(row.name)
                        .font(Atlas.body(16))
                        .foregroundColor(can ? Atlas.ink : Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                    if card.state == .active {
                        Text("Building now")
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.good)
                    } else if card.queued > 0 {
                        Text(card.queued == 1 ? "In the queue" : "\(card.queued) in the queue")
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.good)
                    }
                    if let reason = row.blocked {
                        Text(reason)
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.muted)
                            .fixedSize(horizontal: false, vertical: true)
                    } else {
                        HStack(spacing: 10) {
                            if let price = card.price {
                                YieldFigure(figure: "\(price.amount)", unit: price.unit, size: 13)
                            }
                            if let when = card.when { TurnsLabel(text: when) }
                        }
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
        // Inside the row's own edge: the group clips anything outside it.
        .overlay(ringed ? RoundedRectangle(cornerRadius: 10).stroke(Atlas.gilt, lineWidth: 3).padding(3)
            .allowsHitTesting(false).accessibilityHidden(true) : nil)
        .accessibilityElement(children: .combine)
        .accessibilityHint("Shows its details")
    }
}

// MARK: A build's details

private struct BuildDetailView: View {
    let build: BuildDetailInfo
    let row: PickerRow
    let when: String?
    let city: UInt32
    let cityName: String
    let notice: String?
    @ObservedObject var game: NativeGame

    /// Over a build in hand, adding to the queue is the safe choice, so it is the filled one.
    private var queueFilled: Bool { build.canQueue }

    var body: some View {
        PageFrame(title: row.name, kicker: cityName, part: row.name, onBack: { game.closeBuild() }) {
            HStack(alignment: .center, spacing: 14) {
                GamePicture(build.art.picture, size: 84)
                VStack(alignment: .leading, spacing: 6) {
                    Text(build.classLine)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                    if let price = build.art.price {
                        YieldFigure(figure: "\(price.amount)", unit: price.unit, size: 20)
                    }
                    if let when { TurnsLabel(text: when, size: 15) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            if let effect = build.effect {
                Text(effect)
                    .font(Atlas.body(16))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if !build.facts.isEmpty { facts }
            if let reason = row.blocked {
                Text(reason)
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if !row.sites.isEmpty { sites }
            ForEach(build.notes, id: \.self) { note in
                Text(note)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
        } dock: {
            VStack(alignment: .trailing, spacing: 8) {
                if let notice { ProductionNotice(text: notice) }
                HStack(spacing: 8) { buttons }
            }
        }
    }

    private func button(_ title: String, filled: Bool, _ act: @escaping () -> Void) -> some View {
        Button(action: act) {
            Text(title).frame(minWidth: filled ? 132 : 0)
        }
        .buttonStyle(AtlasButtonStyle(filled: filled))
        .disabled(game.busy)
    }

    @ViewBuilder private var buttons: some View {
        if let word = build.build {
            // "Build now" sets the work in hand aside, so it is never the filled one.
            let quiet = queueFilled || word != "Build"
            button(word, filled: !quiet) { game.build(build.item, in: city) }
                .advisorRing(game.ringed == "startBuild")
        }
        if queueFilled {
            button("+ Queue", filled: true) { game.queueBuild(build.item) }
        } else if build.build != "Build" {
            button("All builds", filled: true) {
                Feel.select()
                game.closeBuild()
            }
        }
    }

    private var facts: some View {
        VStack(spacing: 0) {
            ForEach(Array(build.facts.enumerated()), id: \.offset) { index, fact in
                if index > 0 { RowSeparator() }
                HStack(spacing: 10) {
                    GameIcon(name: fact.icon, size: 18)
                        .foregroundColor(fact.bad ? Atlas.bad : Atlas.ink)
                        .frame(width: 24)
                    Text(fact.value)
                        .font(Atlas.number(16))
                        .foregroundColor(fact.bad ? Atlas.bad : Atlas.ink)
                    Text(fact.word)
                        .font(Atlas.body(15))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 0)
                }
                .padding(.horizontal, 12)
                .frame(minHeight: 40)
                .accessibilityElement(children: .combine)
            }
        }
        .rowGroup()
    }

    /// Where it stands: one tile is a line; several are a choice, the first of them the one Build uses.
    private var sites: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Tile")
            VStack(spacing: 0) {
                ForEach(Array(row.sites.enumerated()), id: \.offset) { index, site in
                    if index > 0 { RowSeparator() }
                    Button { game.openBuild(site.item) } label: {
                        HStack(spacing: 10) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(site.place)
                                    .font(Atlas.body(16))
                                    .foregroundColor(Atlas.ink)
                                    .fixedSize(horizontal: false, vertical: true)
                                Text(site.note)
                                    .font(Atlas.body(13))
                                    .foregroundColor(Atlas.muted)
                                    .fixedSize(horizontal: false, vertical: true)
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            if index == 0 {
                                GameIcon(name: "ui-check", size: 16)
                                    .foregroundColor(Atlas.good)
                            }
                        }
                        .padding(.vertical, 8)
                        .padding(.horizontal, 12)
                        .frame(maxWidth: .infinity, minHeight: 44)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(RowStyle())
                    .disabled(index == 0)
                    .accessibilityElement(children: .combine)
                    .accessibilityAddTraits(index == 0 ? .isSelected : [])
                }
            }
            .rowGroup()
        }
    }
}
