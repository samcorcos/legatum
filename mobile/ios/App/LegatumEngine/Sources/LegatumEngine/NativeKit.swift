import SwiftUI

// The native page kit (legatum-ui, "Native page kit"): one frame for every page over the map or the title, its
// section heading, the outlined group tappable rows sit in, a meter, and the picker's rows.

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
    let dismiss: PageDismiss
    let showsDock: Bool
    /// Controls under the title that stay put while the body scrolls.
    let pinned: AnyView?
    /// Which part of the page shows: a new one starts at its top.
    let part: String
    let onBack: () -> Void
    let content: () -> Content
    let dock: () -> Dock
    /// The advisor's tip, set by the game over its pages: it sits in the dock, above the call to action.
    @Environment(\.advisorPageTip) private var tip
    /// The page has just appeared, or another took its place: its Back and dock ignore the second half of a double tap
    /// meant for the button that led here (TapGuard.swift). Its body always works.
    @State private var fresh = true
    /// Which appearance the pending end of `fresh` belongs to.
    @State private var appearance = 0

    init(title: String, kicker: String? = nil, dismiss: PageDismiss = .back, showsDock: Bool = true,
         pinned: AnyView? = nil, part: String = "", onBack: @escaping () -> Void,
         @ViewBuilder content: @escaping () -> Content, @ViewBuilder dock: @escaping () -> Dock) {
        self.title = title
        self.kicker = kicker
        self.dismiss = dismiss
        self.showsDock = showsDock
        self.pinned = pinned
        self.part = part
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
                VStack(alignment: .leading, spacing: 2) {
                    Text(title)
                        .font(Atlas.title(22))
                        .foregroundColor(Atlas.ink)
                        .lineLimit(2)
                        .minimumScaleFactor(0.85)
                        .fixedSize(horizontal: false, vertical: true)
                    if let kicker {
                        Text(kicker)
                            .font(Atlas.body(14))
                            .foregroundColor(Atlas.muted)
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
            }
            .id(part)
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
        .background(Atlas.paper.ignoresSafeArea())
        .onAppear(perform: appeared)
        .onChange(of: [title, part]) { _ in appeared() }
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
    /// The picker row the advisor points at (its step's "build" or "tech").
    var advisedRow: Int? {
        guard let card = snapshot?.advisor, card.ringed == "build" || card.ringed == "tech" else { return nil }
        return card.row
    }
}

/// Scrolls a `PickerList`'s advised row into view, when the list opens and when the advice comes later. It goes around
/// the scroll view that holds the list: a reader inside it finds no scroll view to move.
struct AdvisedRowReveal<Content: View>: View {
    let game: NativeGame
    @ViewBuilder let content: () -> Content

    var body: some View {
        ScrollViewReader { proxy in
            content()
                .onAppear { reveal(proxy) }
                .onChange(of: game.advisedRow) { _ in reveal(proxy) }
        }
    }

    private func reveal(_ proxy: ScrollViewProxy) {
        guard let row = game.advisedRow else { return }
        let glide: Animation? = UIAccessibility.isReduceMotionEnabled ? nil : .easeOut(duration: 0.2)
        DispatchQueue.main.async { withAnimation(glide) { proxy.scrollTo(row, anchor: .center) } }
    }
}

/// The rows of a picker (production or research): what can be chosen first, with its turns, then what cannot yet,
/// greyed with the reason. A tap chooses. A wonder or an improvement says which tile it goes on, and a menu under it
/// builds it on another.
struct PickerList: View {
    let picker: PickerSnapshot
    let game: NativeGame

    /// The row's right-hand figure: its turns, nothing for a project (it runs until changed), "—" when unknown.
    private func turns(_ row: PickerRow) -> String {
        if row.isProject { return "" }
        return count(row.turns)
    }

    private func count(_ turns: Int?) -> String {
        guard let n = turns else { return "—" }
        return n == 1 ? "1 turn" : "\(n) turns"
    }

    /// The other tiles of a row's build, in a menu: choosing one builds it there.
    private func otherTiles(_ row: PickerRow) -> some View {
        Menu {
            Section("Build it on another tile") {
                ForEach(Array(row.sites.dropFirst().enumerated()), id: \.offset) { _, site in
                    Button("\(site.place)\n\(site.note) · \(count(site.turns))") { game.choose(site.item, in: picker) }
                }
            }
        } label: {
            HStack(spacing: 6) {
                Text("Another tile")
                    .font(Atlas.body(14))
                Image(systemName: "chevron.down")
                    .font(.system(size: 12, weight: .semibold))
            }
            .foregroundColor(Atlas.ink)
            .padding(.horizontal, 12)
            .frame(minHeight: 44)
            .contentShape(Rectangle())
        }
        .accessibilityLabel("Build \(row.name) on another tile")
    }

    var body: some View {
        LazyVStack(alignment: .leading, spacing: 0) {
            ForEach(Array(picker.rows.enumerated()), id: \.offset) { index, row in
                let current = index == picker.current
                if index > 0 { RowSeparator() }
                Button {
                    game.choose(row, in: picker)
                } label: {
                    HStack(alignment: .firstTextBaseline, spacing: 8) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(row.name)
                                .font(Atlas.body(16))
                                .foregroundColor(row.blocked == nil ? Atlas.ink : Atlas.muted)
                            if let reason = row.blocked {
                                Text(reason)
                                    .font(Atlas.body(12))
                                    .foregroundColor(Atlas.muted)
                                    .fixedSize(horizontal: false, vertical: true)
                            } else if let site = row.sites.first {
                                Text("On \(site.place)\n\(site.note)")
                                    .font(Atlas.body(12))
                                    .foregroundColor(Atlas.muted)
                                    .fixedSize(horizontal: false, vertical: true)
                            }
                        }
                        Spacer(minLength: 8)
                        if current {
                            let now = picker.isResearch ? "Researching now" : "Building now"
                            let left = turns(row)
                            Label(left.isEmpty ? now : "\(now) · \(left)", systemImage: "checkmark")
                                .font(Atlas.body(13))
                                .foregroundColor(Atlas.good)
                        } else if row.blocked == nil {
                            Text(turns(row))
                                .font(Atlas.number(14))
                                .foregroundColor(Atlas.muted)
                        }
                    }
                    .padding(.vertical, 10)
                    .padding(.horizontal, 12)
                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(RowStyle())
                // Inside the row's own edge: the group clips anything outside it.
                .overlay(game.advisedRow == index ? RoundedRectangle(cornerRadius: 10).stroke(Atlas.gilt, lineWidth: 3).padding(3)
                    .allowsHitTesting(false).accessibilityHidden(true) : nil)
                .disabled(row.blocked != nil)
                .id(index)
                if row.blocked == nil, row.sites.count > 1 { otherTiles(row) }
            }
        }
    }
}
