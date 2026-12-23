import SwiftUI

/// What a tap on the turn button does, for which turn, and whether a page or a picker covers it.
struct TurnButtonRole: Equatable {
    enum Does { case over, next, end, ready, keep }
    let does: Does
    let turn: Int
    let covered: Bool

    init(_ s: Snapshot) {
        turn = s.turn
        covered = s.picker != nil || s.pageOpen || s.moment != nil
        if s.finished {
            does = .over
        } else if s.online?.ready == true {
            does = .keep
        } else if !s.decisions.isEmpty {
            does = .next
        } else {
            does = s.online == nil ? .end : .ready
        }
    }

    /// It ends the turn, or answers Ready: a stray second tap must not.
    var ends: Bool { does == .end || does == .ready || does == .keep }
}

/// The tray (picker, forecast strip, unit or city) and the turn button. Only one control is ink-filled: the
/// tray's lead when it has one (Move or Attack, Found city where it can), else the turn button. While decisions are
/// left the turn button leads to the first of them (the web's Next); End turn anyway is on the turn's number beside it.
struct Foot: View {
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    private var trayLeads: Bool {
        // Once the game is over, Final standings leads.
        if snapshot.finished { return false }
        if snapshot.picker != nil || snapshot.preview != nil { return true }
        if snapshot.airAim?.target != nil || snapshot.campaignOffer != nil { return true }
        // The unit tray's filled orb (Found city, Ranged Attack) leads.
        if let selected = snapshot.selected, selected.isUnit, selected.actions?.contains(where: { $0.primary }) == true {
            return true
        }
        // The promotion chooser's Choose is the tray's call to action.
        if let selected = snapshot.selected, selected.isUnit, selected.promotion?.open == true { return true }
        return false
    }

    /// Whether the foot shows a bottom surface: the picker, a previewed move or attack, an aim, a campaign offer or
    /// a selected unit's tray (`surface`'s chain). The goal strip is left out on purpose: the map tools stay above
    /// it. Anything that shows or hides by "nothing at the foot" (NativeMapTools.swift) asks this.
    static func hasSurface(_ s: Snapshot) -> Bool {
        if s.picker != nil || s.preview != nil || s.airAim != nil || s.campaignOffer != nil { return true }
        if let selected = s.selected, selected.isUnit { return true }
        return false
    }

    /// The one bottom surface, in `hasSurface`'s order.
    @ViewBuilder private var surface: some View {
        if let picker = snapshot.picker {
            PickerSheet(picker: picker, snapshot: snapshot, game: game)
        } else if let preview = snapshot.preview {
            ForecastStrip(preview: preview, game: game)
        } else if let aim = snapshot.airAim {
            AirAimBar(aim: aim, game: game)
        } else if let offer = snapshot.campaignOffer {
            CampaignOfferPlate(offer: offer, game: game)
        } else if let selected = snapshot.selected, selected.isUnit {
            // Your city opens its page (NativeCity.swift), not a tray. A waiting promotion is the tray; a campaign's
            // member shows its campaign.
            if let promotion = selected.promotion, promotion.open {
                UnitOrderPromotionTray(unit: selected, promotion: promotion, game: game)
            } else if let card = snapshot.campaign, card.member {
                CampaignCardView(card: card, unit: selected, game: game)
            } else {
                UnitTray(unit: selected, game: game, campaign: snapshot.campaign)
            }
        }
    }

    /// The turn button: what it is about, with its picture, or End turn.
    private var turn: (kicker: String?, what: String, picture: PictureInfo?) {
        if game.busy { return (nil, "Ending turn…", nil) }
        if snapshot.finished { return ("Game over", "Final standings", nil) }
        if let online = snapshot.online, online.ready {
            // Ready: the button takes it back. It says who the turn waits for.
            let waiting = online.waitingFor.count
            let kicker = waiting == 0 ? "Ending the turn…" : waiting == 1 ? "Waiting for \(online.waitingFor[0])" : "Waiting for \(waiting) players"
            return (kicker, "Keep planning", nil)
        }
        if let next = snapshot.top?.next { return (next.kicker, next.what, next.picture) }
        return snapshot.online == nil ? ("Nothing left to do", "End turn", nil) : ("End planning", "Ready", nil)
    }

    var body: some View {
        VStack(spacing: 8) {
            // A refusal inside the open picker is said there, under its title.
            if snapshot.picker == nil, let line = snapshot.notice ?? game.problem {
                NoticeLine(text: line)
            }
            // One bottom surface: an offer that asks a question takes the tray's place, never stacks above it.
            if Foot.hasSurface(snapshot) {
                surface
            } else if let rows = snapshot.economy?.strip, !snapshot.finished, GoalStrip.shows(rows) {
                // The faction goal's action and the queued orders, over the turn button (NativeEconomy.swift).
                GoalStrip(rows: rows, game: game)
            }
            // The open picker is the decision: no turn row under it (its × puts it away).
            if snapshot.picker == nil {
                turnRow
            }
        }
        .onChange(of: snapshot.turn) { _ in confirmingAway = false }
    }

    /// Whether the turn button is the screen's filled one, and whether it waits (a turn resolving, no host).
    private var filled: Bool { !trayLeads && (snapshot.finished || snapshot.online?.ready != true) }
    private var waits: Bool {
        game.busy || (needsHost && (snapshot.online.map { $0.connection != "open" } ?? false))
    }

    private var turnRow: some View {
        HStack(spacing: 8) {
            TurnMedallion(snapshot: snapshot, game: game, endTurn: endTurn)
            Spacer(minLength: 0)
            Button {
                // After the game ends, the filled button shows the end again (NativeMoments.swift).
                if snapshot.finished {
                    game.momentShowEnd()
                } else if TurnButtonRole(snapshot).ends {
                    if game.turnButtonEnds() { endTurn() }
                } else {
                    game.next()
                }
            } label: {
                let about = self.turn
                HStack(spacing: 8) {
                    if game.busy {
                        ProgressView().tint(Atlas.ink)
                    } else if let picture = about.picture {
                        GamePicture(picture, size: 44)
                            .background(Circle().fill(Atlas.vellum))
                    }
                    VStack(alignment: .leading, spacing: 0) {
                        if let kicker = about.kicker {
                            Text(kicker)
                                .font(Atlas.body(12))
                                .foregroundColor(filled && !waits ? Atlas.rule : Atlas.muted)
                        }
                        // A long name ("Answer the Ottomans") is bold text, which stays readable where the title face
                        // would have to shrink: 161 points hold 16 characters of it on the narrowest phone.
                        let long = about.what.count > 16
                        Text(about.what)
                            .font(long ? Atlas.number(16) : Atlas.title(20))
                            .minimumScaleFactor(long ? 0.75 : 0.95)
                    }
                    .lineLimit(1)
                }
                .padding(.leading, about.picture == nil ? 20 : 5)
                .padding(.trailing, 16)
                .frame(minWidth: 150, alignment: .leading)
            }
            .buttonStyle(TurnPlaqueStyle(filled: filled))
            .advisorRing(game.ringed == "turn")
            .disabled(waits)
        }
        .confirmationDialog(awayTitle, isPresented: $confirmingAway, titleVisibility: .visible) {
            Button("End the turn") { game.endTurn() }
            Button(awayWait, role: .cancel) {}
        } message: {
            Text(snapshot.online?.away ?? "")
        }
    }

    /// The turn button is Ready or Keep planning, which only the host can take. Planning and Final standings work offline.
    private var needsHost: Bool { TurnButtonRole(snapshot).ends }

    /// Online, a Ready that would end the turn while players are away asks first (the web's End turn confirmation).
    @State private var confirmingAway = false

    private var awayNames: String {
        let names = snapshot.online?.awayNames ?? []
        guard let last = names.last else { return "" }
        return names.count == 1 ? last : names.dropLast().joined(separator: ", ") + " and " + last
    }

    private var awayTitle: String { "End the turn without \(awayNames)?" }

    private var awayWait: String {
        (snapshot.online?.awayNames.count ?? 0) == 1 ? "Wait for \(awayNames)" : "Wait for them"
    }

    private func endTurn() {
        if let online = snapshot.online, !online.ready, !online.awayNames.isEmpty,
           online.waitingFor.allSatisfy({ online.awayNames.contains($0) }) {
            confirmingAway = true
            return
        }
        game.endTurn()
    }
}

/// The turn button's plaque (the web phone's `.m-next`), 54 points tall: ink-filled when it is the screen's call to
/// action, vellum while a tray leads.
private struct TurnPlaqueStyle: ButtonStyle {
    let filled: Bool

    func makeBody(configuration: Configuration) -> some View {
        TurnPlaqueBody(configuration: configuration, filled: filled)
    }
}

private struct TurnPlaqueBody: View {
    let configuration: ButtonStyleConfiguration
    let filled: Bool
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        let dark = filled && isEnabled
        return configuration.label
            .foregroundColor(dark ? Atlas.vellum : isEnabled ? Atlas.ink : Atlas.muted)
            .frame(height: 54)
            .modifier(FloatingCapsule(fill: dark ? Atlas.ink : isEnabled ? Atlas.vellum : Atlas.paper,
                                      edge: isEnabled ? Atlas.ink : Atlas.rule))
            .opacity(configuration.isPressed ? 0.8 : 1)
            .scaleEffect(configuration.isPressed && !UIAccessibility.isReduceMotionEnabled ? 0.96 : 1)
            .animation(.easeOut(duration: 0.12), value: configuration.isPressed)
            .contentShape(Capsule())
    }
}

/// The turn's number, with a count of what still needs you. Its menu ends the turn early and opens the turn report.
private struct TurnMedallion: View {
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame
    let endTurn: () -> Void

    private var waiting: Int { snapshot.online?.ready == true ? 0 : snapshot.decisions.count }

    /// Ending the turn with decisions left: opening the menu and choosing it are its two taps.
    private var early: Bool { waiting > 0 && !game.busy && !snapshot.finished }

    private var spoken: String {
        let limit = snapshot.top?.turnLimit.map { " of \($0)" } ?? ""
        let left = waiting == 0 ? "" : waiting == 1 ? ", 1 still needs you" : ", \(waiting) still need you"
        return "Turn \(snapshot.shownTurn)\(limit)\(left)"
    }

    private var face: some View {
        VStack(spacing: -1) {
            Text("Turn")
                .font(Atlas.body(12))
                .foregroundColor(Atlas.muted)
            Text(snapshot.top?.turnLimit.map { "\(snapshot.shownTurn)/\($0)" } ?? "\(snapshot.shownTurn)")
                .font(Atlas.number(16))
                // A score game's last five turns.
                .foregroundColor((snapshot.top?.turnLimit).map { snapshot.shownTurn > $0 - 5 } == true ? Atlas.bad : Atlas.ink)
                .minimumScaleFactor(0.75)
        }
        .lineLimit(1)
        .padding(.horizontal, 5)
        .modifier(Medallion(size: 54))
        .overlay(alignment: .topTrailing) {
            if waiting > 0 { MedallionBadge(text: "\(waiting)", fill: Atlas.accent).offset(x: 3, y: -3) }
        }
    }

    var body: some View {
        Group {
            if early || snapshot.lastTurn != nil {
                Menu {
                    if snapshot.lastTurn != nil {
                        Button("Turn report") { game.openReport() }
                    }
                    if early {
                        Button(snapshot.online == nil ? "End turn anyway" : "Ready anyway", action: endTurn)
                            .disabled(snapshot.online.map { $0.connection != "open" } ?? false)
                    }
                } label: { face }
                    .accessibilityLabel(spoken)
            } else {
                face
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(spoken)
            }
        }
    }
}

/// One line saying why the last tap or button did nothing.
struct NoticeLine: View {
    let text: String

    var body: some View {
        Text(text)
            .font(Atlas.body(14))
            .foregroundColor(Atlas.bad)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .plaque(corner: 14)
    }
}

/// The × at a tray's top right: puts the selection down (or, with its own `label`, what that says).
struct CloseButton: View {
    /// What VoiceOver says it does.
    var label = "Close"
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: "xmark")
                .font(.system(size: 15, weight: .semibold))
                .foregroundColor(Atlas.ink)
                .frame(width: 44, height: 44)
                .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .accessibilityLabel(label)
    }
}

/// What the turn that just ended did to you, for a few seconds (a tap opens the turn report).
struct TurnSummary: View {
    let lines: [SummaryLine]
    let open: () -> Void

    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            VStack(alignment: .leading, spacing: 4) {
                ForEach(Array(lines.enumerated()), id: \.offset) { _, line in
                    HStack(alignment: .firstTextBaseline, spacing: 8) {
                        ToneMark(tone: line.tone)
                        Text(line.text)
                            .font(Atlas.body(14))
                            .foregroundColor(Atlas.ink)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(ToneMark.said(line.tone, line.text))
                }
            }
            Spacer(minLength: 0)
            Image(systemName: "chevron.right")
                .font(.system(size: 12, weight: .semibold))
                .foregroundColor(Atlas.muted)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
        .plaque(corner: 14)
        .contentShape(Rectangle())
        .onTapGesture(perform: open)
        .accessibilityAddTraits(.isButton)
        .accessibilityHint("Opens the turn report")
    }
}
