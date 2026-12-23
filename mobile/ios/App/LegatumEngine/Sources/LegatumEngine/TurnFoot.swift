import SwiftUI

/// The tray (picker, forecast strip, unit or city) and the turn button. Only one control is ink-filled: the
/// tray's lead when it has one (Move or Attack, Found city where it can), else the turn button. While decisions are
/// left the turn button leads to the first of them (the web's Next), with End turn anyway beside it.
struct Foot: View {
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    private var trayLeads: Bool {
        // Once the game is over, Final standings leads.
        if snapshot.finished { return false }
        if snapshot.picker != nil || snapshot.preview != nil { return true }
        if snapshot.look?.leads == true { return true }
        if snapshot.airAim?.target != nil || snapshot.campaignOffer != nil { return true }
        // The unit tray's filled orb (Found city, Ranged Attack) leads.
        if let selected = snapshot.selected, selected.isUnit, selected.actions?.contains(where: { $0.primary }) == true {
            return true
        }
        // The promotion chooser's Choose is the tray's call to action.
        if let selected = snapshot.selected, selected.isUnit, selected.promotion?.open == true { return true }
        return false
    }

    /// Whether the foot shows a bottom surface: the picker, a previewed move or attack, an aim, a campaign offer, a
    /// selected unit's tray or a look at what is not yours (`surface`'s chain). The goal strip is left out on purpose:
    /// the map tools stay above it. Anything that shows or hides by "nothing at the foot" (NativeMapTools.swift) asks this.
    static func hasSurface(_ s: Snapshot) -> Bool {
        if s.picker != nil || s.preview != nil || s.airAim != nil || s.campaignOffer != nil { return true }
        if s.look?.open == true { return true }
        if let selected = s.selected, selected.isUnit { return true }
        return false
    }

    /// The one bottom surface, in `hasSurface`'s order.
    @ViewBuilder private var surface: some View {
        if let picker = snapshot.picker {
            PickerSheet(picker: picker, snapshot: snapshot, game: game)
        } else if let look = snapshot.look, look.open {
            // A long press's tile card carries the preview it made (NativeLook.swift).
            LookTray(look: look, preview: snapshot.preview, game: game)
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

    /// The turn button's words: the first decision left, in the web's words, or End turn.
    private var turnLabel: (title: String, sub: String?) {
        if game.busy { return ("Ending turn…", nil) }
        if snapshot.finished { return ("Final standings", nil) }
        if let online = snapshot.online, online.ready {
            // Ready: the button takes it back. It says who the turn waits for.
            let waiting = online.waitingFor.count
            return ("Keep planning", waiting == 0 ? "Ending the turn…" : waiting == 1 ? "Waiting for \(online.waitingFor[0])" : "Waiting for \(waiting) players")
        }
        guard let first = snapshot.decisions.first else {
            return snapshot.online == nil ? ("End turn", nil) : ("Ready", "End planning")
        }
        switch first.kind {
        case "city":
            let name = snapshot.cities.first { $0.id == first.id }?.name
            return ("Choose production", name)
        case "research":
            return ("Choose research", nil)
        case "air":
            return ("Aircraft ready", first.label)
        case "free_techs":
            return ("Choose free technologies", nil)
        case "diplomacy":
            return ("Answer \(first.empire ?? "the offer")", first.what)
        default:
            let units = snapshot.decisions.filter { $0.kind == "unit" }.count
            return (units == 1 ? "1 unit needs orders" : "\(units) units need orders", nil)
        }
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
        // An armed End turn anyway belongs to this turn's decisions: a new turn, or none left, disarms it (here on the
        // foot, which stays when the turn row hides), so a new turn always takes its own two taps.
        .onChange(of: snapshot.turn) { _ in
            armed = false
            confirmingAway = false
        }
        .onChange(of: snapshot.decisions.isEmpty) { _ in armed = false }
    }

    /// End turn anyway, armed by a first tap ("Tap again to end turn") and ended by a second within 4 s
    /// (docs/design/phone-native/02-spec.md §5), beside the turn button.
    @State private var armed = false
    /// Which arming the pending disarm belongs to: a later arming is not cut short by an earlier timer.
    @State private var arming = 0

    private var turnRow: some View {
        HStack(spacing: 8) {
            if !snapshot.decisions.isEmpty, !game.busy, !snapshot.finished, snapshot.online?.ready != true {
                Button {
                    guard !game.isSettling else { return }
                    if armed {
                        armed = false
                        // Two taps already confirmed it: no away question on top.
                        game.endTurn()
                    } else {
                        armed = true
                        // A double tap only arms it.
                        game.settle()
                        arming += 1
                        let mine = arming
                        DispatchQueue.main.asyncAfter(deadline: .now() + 4) {
                            if arming == mine { armed = false }
                        }
                    }
                } label: {
                    Text(armed ? (snapshot.online == nil ? "Tap again to end turn" : "Tap again to be Ready")
                         : (snapshot.online == nil ? "End turn anyway" : "Ready anyway"))
                        .foregroundColor(armed ? Atlas.accent : Atlas.ink)
                        .lineLimit(2)
                        .multilineTextAlignment(.center)
                }
                .buttonStyle(AtlasButtonStyle())
            }
            Spacer(minLength: 0)
            Button {
                // After the game ends, the filled button shows the end again (NativeMoments.swift).
                if snapshot.finished {
                    game.momentShowEnd()
                } else if snapshot.online?.ready == true || snapshot.decisions.isEmpty {
                    endTurn()
                } else {
                    game.next()
                }
            } label: {
                HStack(spacing: 8) {
                    if game.busy { ProgressView().tint(trayLeads ? Atlas.ink : Atlas.paper) }
                    VStack(spacing: 0) {
                        Text(turnLabel.title)
                        if let sub = turnLabel.sub {
                            Text(sub)
                                .font(Atlas.body(12))
                                .lineLimit(1)
                        }
                    }
                }
                .frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: !trayLeads && (snapshot.finished || snapshot.online?.ready != true)))
            .advisorRing(game.ringed == "turn")
            .disabled(game.busy || (needsHost && (snapshot.online.map { $0.connection != "open" } ?? false)))
        }
        .confirmationDialog(awayTitle, isPresented: $confirmingAway, titleVisibility: .visible) {
            Button("End the turn") { game.endTurn() }
            Button(awayWait, role: .cancel) {}
        } message: {
            Text(snapshot.online?.away ?? "")
        }
    }

    /// The turn button is Ready or Keep planning, which only the host can take. Planning and Final standings work offline.
    private var needsHost: Bool {
        !snapshot.finished && (snapshot.online?.ready == true || snapshot.decisions.isEmpty)
    }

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
        guard !game.isSettling else { return }
        if let online = snapshot.online, !online.ready, !online.awayNames.isEmpty,
           online.waitingFor.allSatisfy({ online.awayNames.contains($0) }) {
            confirmingAway = true
            return
        }
        game.endTurn()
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
