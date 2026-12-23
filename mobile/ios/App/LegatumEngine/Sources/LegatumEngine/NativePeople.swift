import SwiftUI

// Choosing a people (plans/native-client.md, Phase 2b): the web phone's roster grid and people's card
// (app/src/mobile/pregame/PeopleRoster.tsx, FactionPager.tsx). The words are the web's own (peopleCard.ts), written out
// by peopleCardExport.test.ts to app/public/guide/peoples.json, which the web build carries and the app bundles;
// nothing is rewritten here.

/// The peoples' cards (`guide/peoples.json`), in the roster's order: Random first.
struct PeopleBook: Decodable {
    /// The link to the peoples' chapter of How to Play.
    let rules: String
    let peoples: [PeopleWords]

    /// Read once; nil if the file is missing or unreadable.
    static let bundled: PeopleBook? = {
        guard let web = Bundle.main.url(forResource: "public", withExtension: nil),
              let data = try? Data(contentsOf: web.appendingPathComponent("guide/peoples.json")) else { return nil }
        return try? JSONDecoder().decode(PeopleBook.self, from: data)
    }()

    static func words(_ faction: String) -> PeopleWords? { bundled?.peoples.first { $0.id == faction } }
}

/// What one people's tile and card say.
struct PeopleWords: Decodable, Identifiable {
    struct Goal: Decodable {
        let name: String
        let terms: [LinePiece]
    }

    let id: String
    let name: String
    let identity: String
    /// None for Random.
    let motto: String?
    let beta: Bool
    /// Random's one line.
    let note: [LinePiece]?
    let strengths: [[LinePiece]]
    let price: [LinePiece]?
    let goal: Goal?
    /// The filled button for your own seat, and for any other.
    let play: String
    let choose: String
}

/// A piece of a rule line: words, or an amount (`n`) whose unit is an icon. `t` is always the words in full.
struct LinePiece: Decodable {
    let t: String
    let n: String?
    let icon: String?
}

/// A rule line with its amounts as number and icon ("+1" and a coin), as the web's `Amounts` draws them. VoiceOver
/// reads the words.
struct PieceLine: View {
    let pieces: [LinePiece]
    /// What the line is, for VoiceOver only ("Weakness: "): its mark is hidden there.
    let kind: String
    /// Shown first, in bold ("The Reserve").
    let lead: String?
    @State private var icons: [String: UIImage]

    private static let side: CGFloat = 14
    private static var pixels: Int { Int((side * UIScreen.main.scale).rounded(.up)) }

    init(pieces: [LinePiece], kind: String = "", lead: String? = nil) {
        self.pieces = pieces
        self.kind = kind
        self.lead = lead
        var ready: [String: UIImage] = [:]
        for name in pieces.compactMap(\.icon) { ready[name] = Self.sized(IconArt.cached(name, pixels: Self.pixels)) }
        _icons = State(initialValue: ready)
    }

    /// Draws the icons every line uses ahead of the first card, so none arrives late.
    static func warm() async {
        for name in ["yield-gold", "yield-science", "yield-food", "yield-production", "vp"] {
            _ = await IconArt.load(name, pixels: pixels)
        }
    }

    /// The icon at its size in points: an image inside text is drawn at its own size.
    private static func sized(_ image: UIImage?) -> UIImage? {
        guard let drawn = image?.cgImage else { return nil }
        return UIImage(cgImage: drawn, scale: UIScreen.main.scale, orientation: .up).withRenderingMode(.alwaysTemplate)
    }

    private static func colour(_ icon: String) -> Color {
        switch icon {
        case "yield-gold", "vp": return Atlas.gold
        case "yield-science": return Atlas.science
        case "yield-food": return Atlas.food
        // The web's `--y-production`.
        case "yield-production": return Color(red: 0x96 / 255, green: 0x50 / 255, blue: 0x20 / 255)
        default: return Atlas.ink
        }
    }

    private var words: String { kind + (lead.map { $0 + ". " } ?? "") + pieces.map(\.t).joined() }

    private var line: Text {
        var out = Text(verbatim: lead.map { $0 + " · " } ?? "").font(Atlas.number(15))
        for piece in pieces {
            if let n = piece.n, let name = piece.icon, let icon = icons[name] {
                let mark = Text(Image(uiImage: icon)).foregroundColor(Self.colour(name)).baselineOffset(-2)
                out = out + Text(verbatim: n + "\u{202F}").font(Atlas.number(15)) + mark
            } else {
                out = out + Text(verbatim: piece.t)
            }
        }
        return out
    }

    var body: some View {
        line
            .font(Atlas.body(15))
            .foregroundColor(Atlas.ink)
            .fixedSize(horizontal: false, vertical: true)
            .accessibilityLabel(words)
            .task {
                for name in pieces.compactMap(\.icon) where icons[name] == nil {
                    icons[name] = Self.sized(await IconArt.load(name, pixels: Self.pixels))
                }
            }
    }
}

/// The mark on the people you have now.
private struct ChosenMark: View {
    var body: some View {
        Image(systemName: "checkmark")
            .font(.system(size: 12, weight: .bold))
            .foregroundColor(Atlas.accent)
            .frame(width: 22, height: 22)
            .background(Circle().fill(Atlas.vellum))
            .overlay(Circle().stroke(Atlas.rule, lineWidth: 1))
    }
}

/// A page that stays under the one opened from it. It takes no touches while covered, nor for a moment after, so a
/// double tap on Back goes back once.
private struct Under: ViewModifier {
    let covered: Bool
    @State private var settling = false

    func body(content: Content) -> some View {
        content
            .allowsHitTesting(!covered && !settling)
            .accessibilityHidden(covered)
            .onChange(of: covered) { now in
                guard !now else { return }
                settling = true
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { settling = false }
            }
    }
}

/// Choosing a people: every people at once (Random first), and a tile opens that people's card, whose one button
/// chooses. The grid stays under the card, so Back returns to the same place in it.
struct PeoplePicker: View {
    @ObservedObject var game: NativeGame
    let title: String
    let chosen: String
    /// Your own seat: the card's button says "Play as", else "Choose".
    var own = false
    /// The people whose card is open.
    @State var viewing: String? = nil
    let onPick: (String) -> Void
    let onClose: () -> Void
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    private var peoples: [PeopleWords] { PeopleBook.bundled?.peoples ?? [] }

    var body: some View {
        ZStack {
            roster
                .modifier(Under(covered: viewing != nil))
            if let open = viewing, let book = PeopleBook.bundled, book.peoples.contains(where: { $0.id == open }) {
                PeopleCardPage(book: book, title: title, own: own, chosen: chosen, viewing: open, open: { viewing = $0 },
                               onPick: onPick, onBack: { viewing = nil })
                    .transition(reduceMotion ? .opacity : .move(edge: .trailing))
            }
        }
        .animation(.easeOut(duration: 0.22), value: viewing == nil)
        .task { await PieceLine.warm() }
    }

    private var roster: some View {
        PageFrame(title: title, onBack: onClose) {
            // Three across at 390 pt, two at 320.
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 104), spacing: 8)], spacing: 10) {
                if peoples.isEmpty {
                    // Without the words a tap still chooses.
                    ForEach([FactionChoice(id: "Random", name: "Random people")] + game.factions) { choice in
                        tile(id: choice.id, name: choice.name, identity: nil, beta: false) { onPick(choice.id) }
                    }
                } else {
                    ForEach(peoples) { people in
                        tile(id: people.id, name: people.name, identity: people.identity, beta: people.beta) {
                            viewing = people.id
                        }
                    }
                }
            }
        } dock: {
            // The people's own card chooses; Done keeps the one with the checkmark.
            Button {
                Feel.select()
                onClose()
            } label: {
                Text("Done").frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }

    private func tile(id: String, name: String, identity: String?, beta: Bool, onTap: @escaping () -> Void) -> some View {
        let on = id == chosen
        return Button {
            Feel.select()
            onTap()
        } label: {
            VStack(spacing: 2) {
                PeoplePortrait(faction: id == "Random" ? nil : id, size: 56)
                    .overlay(alignment: .bottomTrailing) {
                        if on { ChosenMark() }
                    }
                    .overlay(alignment: .topTrailing) {
                        if beta {
                            Text("Beta")
                                .font(Atlas.body(12))
                                .foregroundColor(Atlas.muted)
                                .fixedSize()
                                .padding(.horizontal, 5)
                                .background(Capsule().fill(Atlas.vellum))
                                .overlay(Capsule().stroke(Atlas.rule, lineWidth: 1))
                                .offset(x: 18, y: -2)
                        }
                    }
                    .padding(.bottom, 4)
                Text(name)
                    .font(Atlas.title(14))
                    .foregroundColor(Atlas.ink)
                if let identity {
                    Text(identity)
                        .font(Atlas.body(12))
                        .foregroundColor(Atlas.muted)
                }
            }
            .multilineTextAlignment(.center)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.vertical, 5)
            .padding(.horizontal, 4)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            .background(RoundedRectangle(cornerRadius: 14).fill(Atlas.vellum))
            .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(on ? Atlas.ink : Atlas.rule, lineWidth: on ? 1.5 : 1))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel([name, identity, beta ? "Beta" : nil].compactMap { $0 }.joined(separator: ", "))
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// A people's card: the large painting, name, motto, two strengths, the price, the goal with its VP and the way to the
/// full rules. A swipe on the painting or the name looks at the next people; only the button chooses.
struct PeopleCardPage: View {
    let book: PeopleBook
    let title: String
    let own: Bool
    let chosen: String
    let viewing: String
    let open: (String) -> Void
    let onPick: (String) -> Void
    let onBack: () -> Void
    /// The way the last swipe went (1 on, −1 back): the next painting slides in from that side.
    @State private var way: CGFloat = 0
    @State private var reading = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    private var at: Int { book.peoples.firstIndex { $0.id == viewing } ?? 0 }
    private var people: PeopleWords { book.peoples[at] }

    var body: some View {
        ZStack {
            GeometryReader { screen in card(short: screen.size.height < 600) }
                .modifier(Under(covered: reading))
            if reading {
                GuideView(close: { reading = false }, opensAt: "factions", heading: people.name)
                    .transition(reduceMotion ? .opacity : .move(edge: .bottom))
            }
        }
        .animation(.easeOut(duration: 0.22), value: reading)
        // The painting on either side is ready before the swipe that shows it.
        .task(id: viewing) {
            for step in [1, book.peoples.count - 1] {
                await PeopleBanner.warm(book.peoples[(at + step) % book.peoples.count].id)
            }
        }
    }

    private func go(_ step: Int) {
        Feel.select()
        way = CGFloat(step)
        open(book.peoples[(at + step + book.peoples.count) % book.peoples.count].id)
    }

    /// `short`: a small phone, or one on its side. The painting and the motto make room for the lines.
    private func card(short: Bool) -> some View {
        PageFrame(title: title, part: viewing, onBack: onBack) {
            VStack(alignment: .leading, spacing: 0) {
                SlideIn(from: reduceMotion ? 0 : way) {
                    PeopleBanner(faction: people.id, fades: true, ratio: short ? 2 : 1.25)
                }
                // The name sits in the painting's fade.
                .padding(.bottom, -14)
                heading(short: short)
                    .padding(.horizontal, 16)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            // Never over the lines or the filled button, and beside the page's own scrolling.
            .contentShape(Rectangle())
            .simultaneousGesture(DragGesture(minimumDistance: 24).onEnded { swiped($0) })
            .padding([.horizontal, .top], -16)
            lines
        } dock: {
            Button {
                Feel.select()
                onPick(people.id)
            } label: {
                Text(own ? people.play : people.choose).frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }

    /// Only a mostly sideways drag counts, as on the web. From the screen's left edge it is iOS's own Back.
    private func swiped(_ drag: DragGesture.Value) {
        let dx = drag.translation.width
        guard abs(dx) > 48, abs(dx) > abs(drag.translation.height) * 1.5 else { return }
        if drag.startLocation.x >= 24 {
            go(dx < 0 ? 1 : -1)
        } else if dx > 0 {
            Feel.select()
            onBack()
        }
    }

    private func heading(short: Bool) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(people.name)
                    .font(Atlas.title(34))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
                if people.beta {
                    Text("Beta")
                        .font(Atlas.body(12))
                        .foregroundColor(Atlas.muted)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 3)
                        .overlay(Capsule().stroke(Atlas.rule, lineWidth: 1))
                }
                if people.id == chosen {
                    ChosenMark().accessibilityHidden(true)
                }
            }
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(people.id == chosen ? [.isHeader, .isSelected] : .isHeader)
            .accessibilityAction(named: "Next people") { go(1) }
            .accessibilityAction(named: "Previous people") { go(-1) }
            if let motto = people.motto {
                Text(motto)
                    .font(Atlas.quote(short ? 19 : 20))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    private var lines: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let note = people.note {
                row(GameIcon(name: "ui-random", size: 20), Atlas.ink, PieceLine(pieces: note))
            }
            ForEach(Array(people.strengths.enumerated()), id: \.offset) { _, strength in
                row(GameIcon(name: "ui-trend-up", size: 20), Atlas.good, PieceLine(pieces: strength, kind: "Strength: "))
            }
            if let price = people.price {
                row(GameIcon(name: "ui-trend-down", size: 20), Atlas.bad, PieceLine(pieces: price, kind: "Weakness: "))
            }
            if let goal = people.goal {
                row(GameIcon(name: "vp", size: 20), Atlas.vp, PieceLine(pieces: goal.terms, kind: "Goal: ", lead: goal.name))
            }
            if people.id != "Random" {
                RowSeparator()
                Button {
                    Feel.select()
                    reading = true
                } label: {
                    Text(book.rules)
                        .font(Atlas.body(15))
                        .underline()
                        .foregroundColor(Atlas.accent)
                        .frame(minHeight: 44)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
        }
    }

    private func row(_ icon: GameIcon, _ colour: Color, _ line: PieceLine) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            RowSeparator()
            HStack(spacing: 10) {
                icon.foregroundColor(colour)
                line
                Spacer(minLength: 0)
            }
            .padding(.vertical, 8)
            .frame(minHeight: 44)
        }
    }
}

/// Its content slides in from one side as it appears (`from` 1: the right, −1: the left, 0: it is simply there), as
/// the web's painting does after a swipe.
private struct SlideIn<Content: View>: View {
    let from: CGFloat
    @ViewBuilder let content: () -> Content
    @State private var arrived = false

    var body: some View {
        let there = arrived || from == 0
        content()
            .offset(x: there ? 0 : from * 64)
            .opacity(there ? 1 : 0.2)
            .onAppear { withAnimation(.easeOut(duration: 0.22)) { arrived = true } }
    }
}
