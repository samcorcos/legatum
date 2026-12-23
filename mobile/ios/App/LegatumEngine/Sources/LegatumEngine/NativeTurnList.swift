import SwiftUI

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
    /// "12 orders given".
    let given: String?
    let orders: [EconomyStripRow]
}

struct TurnListRow: Decodable {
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
            if let given = page.given {
                VStack(alignment: .leading, spacing: 8) {
                    SectionHeading(title: given)
                    VStack(spacing: 0) {
                        ForEach(Array(page.orders.enumerated()), id: \.offset) { index, row in
                            if index > 0 { RowSeparator() }
                            EconomyStripRowView(row: row, game: game)
                        }
                    }
                    .rowGroup()
                }
                // Ready: the turn is with the host, so nothing here changes until Keep planning.
                .disabled(ready)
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
    }

    @ViewBuilder private var dock: some View {
        if snapshot.finished || ready {
            filled("Back to the map") {
                Feel.select()
                game.closePage()
            }
        } else if page.needs.isEmpty {
            filled(solo ? "End turn" : "Ready", action: end)
                .disabled(game.busy || offline)
        } else {
            Button(action: endAnyway) {
                Text(armed != nil ? "Tap again" : solo ? "End turn anyway" : "Ready anyway")
                    .foregroundColor(armed != nil ? Atlas.accent : Atlas.ink)
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
            }
            .buttonStyle(AtlasButtonStyle())
            .accessibilityLabel(armed != nil ? "Tap again to end the turn" : solo ? "End turn anyway" : "Ready anyway")
            .disabled(game.busy || offline)
            filled("Next") { game.next() }
                .disabled(game.busy)
        }
    }

    private func filled(_ label: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(label).lineLimit(1).frame(minWidth: 96)
        }
        .buttonStyle(AtlasButtonStyle(filled: true))
        .layoutPriority(1)
    }

    private var chevron: some View {
        Image(systemName: "chevron.right")
            .font(.system(size: 12, weight: .semibold))
            .foregroundColor(Atlas.muted)
            .accessibilityHidden(true)
    }

    private func rows(_ rows: [TurnListRow]) -> some View {
        VStack(spacing: 0) {
            ForEach(Array(rows.enumerated()), id: \.offset) { index, row in
                if index > 0 { RowSeparator() }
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
    @ObservedObject var game: NativeGame
    /// The notice whose time is up.
    @State private var gone: Int?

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
                }
                .padding(.leading, 14)
                .modifier(FloatingCapsule())
                .accessibilityElement(children: .contain)
            }
        }
        // A new notice starts its own 6 seconds.
        .task(id: notice.id) {
            try? await Task.sleep(nanoseconds: 6_000_000_000)
            if !Task.isCancelled { gone = notice.id }
        }
    }
}
