import SwiftUI
#if canImport(UIKit)
import UIKit
#endif

// This turn (#2731), as the web phone's (app/src/mobile/sheets/ThisTurnSheet.tsx), opened by the turn's number: what
// still needs you, what is worth a look, and every order given with its ×. And the notice after an order, with Undo.
// The rows and words are the session's (crates/native/src/turn_list.rs).

/// This part of the snapshot (`TurnListSnapshot`).
struct TurnListSnapshot: Decodable {
    let page: TurnListPage?
    let undo: UndoNotice?
}

struct TurnListPage: Decodable {
    let title: String
    let kicker: String
    let needs: [TurnListRow]
    let look: [TurnListRow]
    /// What came to need you while the list was open.
    let also: [TurnListRow]
    /// "12 orders given".
    let given: String?
    let orders: [EconomyStripRow]
}

struct TurnListRow: Decodable {
    let id: String
    let picture: PictureInfo
    let alarm: Bool
    let subject: String
    let rest: String?
    let sub: String?
    /// What a tap sends, and the place it takes the map to.
    let go: JSONValue
    let pos: HexPos?
}

struct UndoNotice: Decodable, Equatable {
    let id: Int
    let text: String
}

extension NativeGame {
    func openThisTurn() {
        turnOrdersOpen = false
        send(["m": "open_this_turn"])
    }
}

/// Ending an online turn while every player it waits for is away asks first (the web's End turn confirmation).
struct AwayConfirmation: ViewModifier {
    @Binding var asking: Bool
    let online: OnlineTurnStatus?
    let end: () -> Void

    static func needed(_ online: OnlineTurnStatus?) -> Bool {
        guard let online, !online.ready, !online.awayNames.isEmpty else { return false }
        return online.waitingFor.allSatisfy { online.awayNames.contains($0) }
    }

    private var names: String {
        let names = online?.awayNames ?? []
        guard let last = names.last else { return "" }
        return names.count == 1 ? last : names.dropLast().joined(separator: ", ") + " and " + last
    }

    func body(content: Content) -> some View {
        content.confirmationDialog("End the turn without \(names)?", isPresented: $asking, titleVisibility: .visible) {
            Button("End the turn", action: end)
            Button((online?.awayNames.count ?? 0) == 1 ? "Wait for \(names)" : "Wait for them", role: .cancel) {}
        } message: {
            Text(online?.away ?? "")
        }
    }
}

struct TurnListPageView: View {
    let page: TurnListPage
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame
    /// End turn anyway was tapped once: the time of the tap.
    @State private var armed: Date?
    @State private var confirmingAway = false

    private var solo: Bool { snapshot.online == nil }
    private var ready: Bool { snapshot.online?.ready == true }
    /// Only the host can take a Ready.
    private var offline: Bool { snapshot.online.map { $0.connection != "open" } ?? false }

    private func end() {
        if AwayConfirmation.needed(snapshot.online) {
            confirmingAway = true
        } else {
            finish()
        }
    }

    private func finish() {
        game.closePage()
        game.endTurn()
    }

    /// What the list says now: a change disarms End turn anyway.
    private var signature: [String] {
        page.needs.map(\.id) + page.also.map(\.id) + page.orders.map { ($0.putBack == nil ? "" : "cancelled ") + $0.id }
    }

    /// The first tap arms it for 4 seconds; a second one ends the turn, past the reach of a double tap.
    private func endAnyway() {
        if let at = armed {
            guard Date().timeIntervalSince(at) > 0.35 else { return }
            armed = nil
            end()
            return
        }
        Feel.select()
        let now = Date()
        armed = now
        DispatchQueue.main.asyncAfter(deadline: .now() + 4) {
            if armed == now { armed = nil }
        }
    }

    var body: some View {
        PageFrame(title: page.title, kicker: page.kicker, dismiss: .close, onBack: { game.closePage() }) {
            if !page.needs.isEmpty { rows(page.needs) }
            if !page.look.isEmpty {
                VStack(alignment: .leading, spacing: 8) {
                    SectionHeading(title: "Worth a look")
                    rows(page.look)
                }
            }
            if let given = page.given { orders(given) }
            if !page.also.isEmpty {
                VStack(alignment: .leading, spacing: 8) {
                    SectionHeading(title: "Also needs you")
                    rows(page.also)
                }
            }
            if snapshot.lastTurn != nil {
                Button { game.openReport() } label: {
                    HStack {
                        Text("Turn report")
                            .font(Atlas.number(15))
                            .foregroundColor(Atlas.ink)
                        Spacer(minLength: 0)
                        chevron
                    }
                    .padding(.horizontal, 14)
                    .frame(minHeight: 52)
                    .contentShape(Rectangle())
                }
                .buttonStyle(RowStyle())
                .rowGroup()
            }
        } dock: {
            dock
                .modifier(AwayConfirmation(asking: $confirmingAway, online: snapshot.online, end: finish))
        }
        .onChange(of: snapshot.turn) { _ in armed = nil }
        .onChange(of: signature) { _ in
            armed = nil
            // Put back stands where the × was.
            game.settle()
        }
    }

    /// The orders given, folded under their count until it is tapped.
    private func orders(_ given: String) -> some View {
        VStack(spacing: 0) {
            Button {
                Feel.select()
                game.turnOrdersOpen.toggle()
            } label: {
                HStack {
                    Text(given)
                        .font(Atlas.number(15))
                        .foregroundColor(Atlas.ink)
                    Spacer(minLength: 0)
                    Image(systemName: game.turnOrdersOpen ? "chevron.up" : "chevron.down")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundColor(Atlas.muted)
                        .accessibilityHidden(true)
                }
                .padding(.horizontal, 14)
                .frame(minHeight: 52)
                .contentShape(Rectangle())
            }
            .buttonStyle(RowStyle())
            .accessibilityHint(game.turnOrdersOpen ? "Hides them" : "Lists them")
            if game.turnOrdersOpen {
                ForEach(page.orders, id: \.id) { row in
                    RowSeparator()
                    EconomyStripRowView(row: row, game: game)
                }
                // Ready: the turn is with the host, so nothing here changes until Keep planning.
                .disabled(ready)
            }
        }
        .rowGroup()
    }

    /// Two buttons stand one over the other: at 320 points the second names what Next goes to.
    private var dock: some View {
        VStack(alignment: .trailing, spacing: 8) {
            if let line = snapshot.notice ?? game.problem {
                // Under the rows, which it must not move.
                Text(line)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
            }
            buttons
        }
    }

    @ViewBuilder private var buttons: some View {
        if snapshot.finished {
            filled("Back to the map") {
                Feel.select()
                game.closePage()
            }
        } else if ready {
            // Outlined above the filled button at the bottom right, matching End turn anyway above Next.
            Button { game.endTurn() } label: {
                Text("Keep planning")
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
            }
            .buttonStyle(AtlasButtonStyle())
            .disabled(game.busy || offline)
            filled("Back to the map") {
                Feel.select()
                game.closePage()
            }
        } else if snapshot.decisions.isEmpty {
            filled(solo ? "End turn" : "Ready", action: end)
                .disabled(game.busy || offline)
        } else {
            Button(action: endAnyway) {
                Text(early)
                    .foregroundColor(armed != nil ? Atlas.accent : Atlas.ink)
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
            }
            .buttonStyle(AtlasButtonStyle())
            .disabled(game.busy || offline)
            filled("Next: \(snapshot.top?.next?.what ?? "")") { game.next() }
                .disabled(game.busy)
        }
    }

    private var early: String {
        if armed != nil { return solo ? "Tap again to end turn" : "Tap again to be Ready" }
        return solo ? "End turn anyway" : "Ready anyway"
    }

    private func filled(_ label: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            // A long name is bold text, as on the turn button.
            Text(label)
                .font(label.count > 22 ? Atlas.number(16) : Atlas.title(20))
                .lineLimit(1)
                .minimumScaleFactor(0.75)
                .frame(minWidth: 96)
        }
        .buttonStyle(AtlasButtonStyle(filled: true))
    }

    private var chevron: some View {
        Image(systemName: "chevron.right")
            .font(.system(size: 12, weight: .semibold))
            .foregroundColor(Atlas.muted)
            .accessibilityHidden(true)
    }

    private func rows(_ rows: [TurnListRow]) -> some View {
        VStack(spacing: 0) {
            ForEach(rows, id: \.id) { row in
                if row.id != rows.first?.id { RowSeparator() }
                Button {
                    game.economyRequest(row.go)
                    if let pos = row.pos { game.focus(pos) }
                } label: {
                    rowContent(row)
                }
                .buttonStyle(RowStyle())
                .disabled(game.busy || ready)
            }
        }
        .rowGroup()
    }

    private func rowContent(_ row: TurnListRow) -> some View {
        HStack(spacing: 10) {
            if row.picture.art == nil {
                GameIcon(name: row.picture.icon, size: 22)
                    .foregroundColor(row.alarm ? Atlas.bad : Atlas.ink)
                    .frame(width: 40, height: 40)
            } else {
                GamePicture(row.picture, size: 40)
            }
            VStack(alignment: .leading, spacing: 2) {
                (Text(row.subject).font(Atlas.number(15))
                    + Text(row.rest.map { " \($0)" } ?? "").font(Atlas.body(15)))
                    .foregroundColor(row.alarm ? Atlas.bad : Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
                if let sub = row.sub {
                    Text(sub)
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            .multilineTextAlignment(.leading)
            Spacer(minLength: 0)
            chevron
        }
        .padding(.vertical, 8)
        .padding(.horizontal, 12)
        .frame(maxWidth: .infinity, minHeight: 56, alignment: .leading)
        .contentShape(Rectangle())
    }
}

/// What the last order did, with Undo, for 6 seconds or until the next order. It hides nothing: it sits under the top
/// bar, and the order stays listed in This turn.
struct UndoNoticeLine: View {
    let notice: UndoNotice
    /// A page covers it: its time has not begun.
    let covered: Bool
    /// The notice whose time is up, shared with `GameView` so the news strip waits while Undo is on screen.
    @Binding var gone: Int?
    @ObservedObject var game: NativeGame
    /// The notice already spoken to VoiceOver.
    @State private var announced: Int? = nil

    private struct Showing: Equatable {
        let id: Int
        let covered: Bool
    }

    var body: some View {
        Group {
            if gone != notice.id {
                HStack(spacing: 4) {
                    Text(notice.text)
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.ink)
                        .lineLimit(2)
                        .fixedSize(horizontal: false, vertical: true)
                    Button { game.send(["m": "undo", "id": notice.id]) } label: {
                        Text("Undo")
                            .font(Atlas.number(14))
                            .foregroundColor(Atlas.accent)
                            .padding(.horizontal, 12)
                            .frame(minWidth: 44, minHeight: 44)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(FloatingStyle())
                    .fixedSize()
                    .disabled(game.busy)
                    .accessibilityLabel("Undo: \(notice.text)")
                }
                .padding(.leading, 14)
                .plaque(corner: 14)
                .accessibilityElement(children: .contain)
            }
        }
        // A new notice starts its own 6 seconds once the player can see it (longer for VoiceOver).
        .task(id: Showing(id: notice.id, covered: covered)) {
            guard !covered, gone != notice.id else { return }
            #if canImport(UIKit)
            if announced != notice.id {
                announced = notice.id
                UIAccessibility.post(notification: .announcement, argument: "\(notice.text). Undo available.")
            }
            let seconds: UInt64 = UIAccessibility.isVoiceOverRunning ? 12 : 6
            #else
            let seconds: UInt64 = 6
            #endif
            try? await Task.sleep(nanoseconds: seconds * 1_000_000_000)
            if !Task.isCancelled { gone = notice.id }
        }
    }
}
