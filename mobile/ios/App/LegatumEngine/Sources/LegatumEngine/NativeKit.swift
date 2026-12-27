import SwiftUI

// The native page kit (legatum-ui, "Native page kit"): one frame for every page over the map or the title, its
// section heading, the outlined group tappable rows sit in, and a meter.

/// How a page is left: back to the page under it (a chevron), or closed back to the map (×).
enum PageDismiss {
    case back
    case close
}

/// A page: the leave control top left and the title (a kicker under it), a scrolling body, and a dock whose call to
/// action sits bottom right. Rules are 1 pt `Atlas.rule` hairlines. Over the map it is modal for VoiceOver.
/// The dock bar draws only when `showsDock` is true and the dock is not a literal `EmptyView()`. A dock that is an
/// `if` with no else still draws an empty bar when the `if` yields nothing: pass `showsDock` with the same condition.
struct PageFrame<Content: View, Dock: View>: View {
    let title: String
    let kicker: String?
    /// The painting of the one thing the page is about, beside its name (`GamePicture`'s path).
    let art: String?
    let dismiss: PageDismiss
    let showsDock: Bool
    /// Controls under the title that stay put while the body scrolls.
    let pinned: AnyView?
    /// Which part of the page shows: a new one starts at its top.
    let part: String
    /// What the dock's buttons do now: when it changes, they ignore a second tap meant for the ones before.
    let answers: String
    let onBack: () -> Void
    let content: () -> Content
    let dock: () -> Dock
    /// The advisor's tip, set by the game over its pages: it sits in the dock, above the call to action.
    @Environment(\.advisorPageTip) private var tip
    /// The page has just appeared, another took its place, or its dock changed (`answers`): its Back and dock ignore the
    /// second half of a double tap meant for the button that was there (TapGuard.swift). Its body always works.
    @State private var fresh = true
    /// Which appearance the pending end of `fresh` belongs to.
    @State private var appearance = 0

    init(title: String, kicker: String? = nil, art: String? = nil, dismiss: PageDismiss = .back, showsDock: Bool = true,
         pinned: AnyView? = nil, part: String = "", answers: String = "", onBack: @escaping () -> Void,
         @ViewBuilder content: @escaping () -> Content, @ViewBuilder dock: @escaping () -> Dock) {
        self.title = title
        self.kicker = kicker
        self.art = art
        self.dismiss = dismiss
        self.showsDock = showsDock
        self.pinned = pinned
        self.part = part
        self.answers = answers
        self.onBack = onBack
        self.content = content
        self.dock = dock
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack(alignment: .center, spacing: 4) {
                Button {
                    Feel.select()
                    onBack()
                } label: {
                    Image(systemName: dismiss == .back ? "chevron.left" : "xmark")
                        .font(.system(size: 18, weight: .semibold))
                        .frame(width: 44, height: 44)
                        .contentShape(Rectangle())
                }
                .foregroundColor(Atlas.ink)
                .allowsHitTesting(!fresh)
                .accessibilityLabel(dismiss == .back ? "Back" : "Close")
                if let art {
                    GamePicture(art: art, size: 60, frame: .plain)
                        .padding(.trailing, 6)
                }
                VStack(alignment: .leading, spacing: 2) {
                    Text(title)
                        .font(Atlas.title(26))
                        .foregroundColor(Atlas.ink)
                        .lineLimit(2)
                        .minimumScaleFactor(0.85)
                        .fixedSize(horizontal: false, vertical: true)
                    if let kicker {
                        Text(kicker)
                            .font(Atlas.body(14))
                            .foregroundColor(Atlas.ink2)
                    }
                }
                .padding(.vertical, 4)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 8)
            if let pinned {
                pinned
                    .padding(.horizontal, 16)
                    .padding(.bottom, 10)
            }
            Rectangle().fill(Atlas.rule).frame(height: 1)
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    content()
                }
                .padding(16)
                .frame(maxWidth: .infinity, alignment: .leading)
                .scrolledContent()
            }
            .id(part)
            .showsMoreBelow()
            let docked = dock()
            let hasDock = showsDock && !(docked is EmptyView)
            if hasDock || tip != nil {
                VStack(spacing: 10) {
                    if let tip { tip }
                    if hasDock {
                        HStack {
                            Spacer(minLength: 0)
                            docked
                        }
                    }
                }
                .padding(16)
                .background(Atlas.paper)
                .overlay(Rectangle().fill(Atlas.rule).frame(height: 1), alignment: .top)
                .allowsHitTesting(!fresh)
            }
        }
        .font(Atlas.body(17))
        .background(Atlas.paper.ignoresSafeArea())
        .onAppear(perform: appeared)
        .onChange(of: [title, part, answers]) { _ in appeared() }
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isModal)
    }

    private func appeared() {
        fresh = true
        appearance += 1
        let mine = appearance
        DispatchQueue.main.asyncAfter(deadline: .now() + TapGuard.seconds) {
            if appearance == mine { fresh = false }
        }
    }
}

/// Where a scrolling body's content ends on the screen.
private struct ContentBottom: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = max(value, nextValue()) }
}

extension View {
    /// The whole content of a scroll view that `showsMoreBelow`.
    func scrolledContent() -> some View {
        background(GeometryReader { geo in
            Color.clear.preference(key: ContentBottom.self, value: geo.frame(in: .global).maxY)
        })
    }

    /// A short fade with a chevron at a scroll view's foot while its content (`scrolledContent`) goes on below: rows can
    /// end exactly at the dock, and then nothing else says there are more. It goes away at the end, whose last 16 points
    /// are the content's own margin. The fade reaches solid paper above the chevron so the mark never sits over words.
    func showsMoreBelow() -> some View {
        overlayPreferenceValue(ContentBottom.self) { bottom in
            GeometryReader { geo in
                if bottom > geo.frame(in: .global).maxY + 17 {
                    LinearGradient(
                        stops: [
                            .init(color: Atlas.paper.opacity(0), location: 0),
                            .init(color: Atlas.paper.opacity(0.92), location: 0.48),
                            .init(color: Atlas.paper, location: 0.60),
                            .init(color: Atlas.paper, location: 1),
                        ],
                        startPoint: .top,
                        endPoint: .bottom
                    )
                    .overlay(
                        Image(systemName: "chevron.down")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundColor(Atlas.ink2)
                            .padding(.bottom, 3),
                        alignment: .bottom
                    )
                    .frame(height: 40)
                    .frame(maxHeight: .infinity, alignment: .bottom)
                }
            }
            // With no dock the content runs on to the screen's edge, and so does the fade.
            .ignoresSafeArea(.container, edges: .bottom)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
        }
    }
}

/// A section's heading on a page: sentence case, the serif title face, ink.
struct SectionHeading: View {
    let title: String

    var body: some View {
        Text(title)
            .font(Atlas.title(19))
            .foregroundColor(Atlas.ink)
            .accessibilityAddTraits(.isHeader)
    }
}

/// The 1 pt separator between the rows of an outlined group.
struct RowSeparator: View {
    var body: some View {
        Rectangle().fill(Atlas.rule.opacity(0.6)).frame(height: 1)
    }
}

extension View {
    /// Tappable rows sit in one rounded group on vellum, outlined in `Atlas.rule`.
    func rowGroup() -> some View {
        self
            .background(RoundedRectangle(cornerRadius: 14).fill(Atlas.vellum))
            .clipShape(RoundedRectangle(cornerRadius: 14))
            .overlay(RoundedRectangle(cornerRadius: 14).stroke(Atlas.rule, lineWidth: 1))
    }
}

/// A thin progress bar (stored of needed).
struct Meter: View {
    let value: Int
    let max: Int
    let colour: Color

    var body: some View {
        GeometryReader { geo in
            ZStack(alignment: .leading) {
                Capsule().fill(Atlas.rule.opacity(0.4))
                Capsule()
                    .fill(colour)
                    .frame(width: geo.size.width * CGFloat(Swift.min(1, Double(Swift.max(0, value)) / Double(Swift.max(1, max)))))
            }
        }
        .frame(height: 6)
        .accessibilityHidden(true)
    }
}

extension NativeGame {
    /// The Production page's row the advisor points at (its step's "build"), hidden together with `advice`.
    var advisedRow: Int? {
        guard let card = advice, card.ringed == "build" else { return nil }
        return card.row
    }
}

/// The house star (the web's `Star`, app/src/brand/ornaments.tsx), four points in the colour around it: a capital, a
/// treaty. Never Apple's five-pointed star.
struct HouseStar: Shape {
    func path(in rect: CGRect) -> Path {
        let unit = min(rect.width, rect.height) / 10
        let points: [(CGFloat, CGFloat)] = [(0, -5), (0.95, -0.95), (5, 0), (0.95, 0.95), (0, 5), (-0.95, 0.95),
                                            (-5, 0), (-0.95, -0.95)]
        return Path { path in
            path.addLines(points.map { CGPoint(x: rect.midX + $0.0 * unit, y: rect.midY + $0.1 * unit) })
            path.closeSubpath()
        }
    }
}
