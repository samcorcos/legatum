import SwiftUI

// The unit orders beyond moving (crates/native/src/unit_orders.rs): the unit tray's row of orbs and its More pop-up, the
// promotion chooser that takes the tray's place, the Declare War page when a unit attacks an empire at Peace, and a
// captured city's raze toggle on its page. The session decides what is offered and why not; these views only draw it.

/// One button of the unit tray, or a line of its More pop-up (`UnitAction`).
struct UnitOrderAction: Decodable, Equatable {
    /// What it sends: `{"m": "unit_order", "do": key}`, except `cancel`, `skip`, `sleep` and `found` (their own
    /// requests).
    let key: String
    let label: String
    /// What it costs or pays, under the label.
    let sub: String?
    /// Why it cannot be given now, in a few words (greyed).
    let why: String?
    /// The full reason, for VoiceOver and the More pop-up.
    let whyFull: String?
    /// This turn's order (or the unit's standing order) is this one.
    let on: Bool
    /// Ask first, with this question.
    let confirm: String?
    /// The tray's one filled orb (Found city, Ranged Attack).
    let primary: Bool
}

/// A veteran perk on offer (`PerkChoice`).
struct UnitOrderPerk: Decodable, Equatable {
    let perk: String
    let name: String
    let summary: String
}

/// The selected unit's promotion, while one waits to be chosen (`PromotionOffer`).
struct UnitOrderPromotion: Decodable, Equatable {
    let choices: [UnitOrderPerk]
    let note: String
    /// The choice is the tray now; false once put off this turn.
    let open: Bool
}

/// Declare War on an empire at Peace, asked when a unit attacks it (`WarPrompt`).
struct UnitOrderWarPrompt: Decodable, Equatable {
    let empire: String
    /// What happens to the attack; only an attack Declare War queues is promised.
    let attack: String?
    /// The fight, when War starts now and the attack goes with the declaration.
    let forecast: Forecast?
    /// What the declaration brings beyond the attack: its cost, the betrayal, the wars it starts.
    let lines: [String]
    /// The diplomatic order to this empire it replaces this turn, said quietly above the buttons.
    let replaces: String?
    let blocked: String?
    let confirm: String
    /// Declare War also queues the attack (War starts now).
    let attacks: Bool
}

/// The raze toggle on a captured city's page (`RazeControl`).
struct UnitOrderRaze: Decodable, Equatable {
    let city: UInt32
    /// "off", "starting", "on" or "stopping".
    let step: String
    /// Taken in the turn just resolved: the page asks about razing above its defence.
    let capturedThisTurn: Bool
    /// While it is razed: "Being razed: 3 turns left".
    let status: String?
    let rule: String
}

extension NativeGame {
    /// Send one unit order (`{"m": "unit_order", "do": ...}`).
    func unitOrder(_ order: String, _ extra: [String: Any] = [:]) {
        var request = extra
        request["m"] = "unit_order"
        request["do"] = order
        send(request)
    }

    /// A tray button or a More line was tapped. A pressed Found city, Fortify or Skip takes its order back (there is
    /// no Cancel beside it).
    func runUnitOrder(_ action: UnitOrderAction) {
        if action.on, ["found", "sleep", "skip"].contains(action.key) {
            cancelOrder()
            return
        }
        switch action.key {
        case "cancel": cancelOrder()
        case "skip": skip()
        case "sleep": sleep()
        case "found": found()
        case "stops": unitOrder("stops", ["on": !action.on])
        default: unitOrder(action.key)
        }
    }
}

/// The tray's orders as one row of orbs (docs/design/phone-native/02-spec.md §4): up to four, then More when anything
/// is left for it. The order the unit is most likely wanted for (Found city, Ranged Attack) is the one filled orb.
struct UnitOrderButtons: View {
    let unit: Selected
    let game: NativeGame
    /// The order waiting for "Are you sure?" (Disband).
    @State private var asking: UnitOrderAction?
    /// The tray's inner width, measured: the five columns (four orders and More) share it.
    @State private var width: CGFloat = 320

    /// A column: 64 pt, or a fifth of the tray when that is less (58 at a 320 pt screen, 57 when the tray has 286).
    private var column: CGFloat { min(64, (width / 5).rounded(.down)) }

    var body: some View {
        let actions = unit.actions ?? []
        let more = unit.more ?? []
        HStack(alignment: .top, spacing: 0) {
            ForEach(actions, id: \.key) { action in
                button(action)
            }
            if !more.isEmpty {
                Menu {
                    ForEach(more, id: \.key) { action in
                        Button {
                            tapped(action)
                        } label: {
                            Text(menuLabel(action))
                        }
                        .disabled(action.why != nil)
                    }
                } label: {
                    UnitOrderOrb(key: "more", label: "More", sub: nil, why: nil, on: false, primary: false, column: column)
                }
                .buttonStyle(UnitOrderOrbStyle())
                // The advisor's step is under More ("Tap More, then Explore."): More carries its ring.
                .advisorRing(more.contains { $0.key == game.ringed }, corner: 16)
                .accessibilityLabel("More orders")
            }
            Spacer(minLength: 0)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(GeometryReader { proxy in
            Color.clear
                .onAppear { width = proxy.size.width }
                .onChange(of: proxy.size.width) { width = $0 }
        })
        // The question is about this unit this turn: an online turn can end under it.
        .onChange(of: unit.id) { _ in asking = nil }
        .onChange(of: game.snapshot?.turn) { _ in asking = nil }
        .confirmationDialog(asking?.confirm ?? "", isPresented: Binding(
            get: { asking != nil },
            set: { if !$0 { asking = nil } }
        ), titleVisibility: .visible) {
            if let action = asking {
                Button(action.label, role: .destructive) { game.runUnitOrder(action) }
                Button("Cancel", role: .cancel) {}
            }
        }
    }

    /// A More line: its label, and what it costs or the full reason it cannot be given.
    private func menuLabel(_ action: UnitOrderAction) -> String {
        if let why = action.whyFull ?? action.why { return "\(action.label): \(why)" }
        if let sub = action.sub { return "\(action.label) (\(sub))" }
        return action.label
    }

    private func tapped(_ action: UnitOrderAction) {
        if action.confirm != nil {
            asking = action
        } else {
            game.runUnitOrder(action)
        }
    }

    private func button(_ action: UnitOrderAction) -> some View {
        Button {
            tapped(action)
        } label: {
            UnitOrderOrb(key: action.key, label: action.label, sub: action.sub, why: action.why, on: action.on,
                         primary: action.primary, column: column)
        }
        .buttonStyle(UnitOrderOrbStyle())
        // The advisor rings the orb its step names (`found`, `sleep`, `explore`).
        .advisorRing(game.ringed == action.key, corner: 16)
        .disabled(action.why != nil || game.busy)
        .accessibilityLabel([action.label, action.sub].compactMap { $0 }.joined(separator: ", "))
        .accessibilityValue(action.on ? "Ordered" : action.why ?? "")
        .accessibilityHint(action.whyFull ?? "")
    }
}

/// A press on a control that draws its own opaque fill (an orb, a perk card): a little darker, and a little smaller
/// unless Reduce Motion is on.
struct UnitOrderOrbStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        UnitOrderPressed(configuration: configuration)
    }
}

private struct UnitOrderPressed: View {
    let configuration: ButtonStyleConfiguration
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let pressed = configuration.isPressed
        return configuration.label
            .brightness(pressed ? -0.08 : 0)
            .scaleEffect(pressed && !reduceMotion ? 0.94 : 1)
            .animation(reduceMotion ? nil : .easeOut(duration: 0.12), value: pressed)
    }
}

/// One orb: a 48 pt round button with its glyph, in a column of at most 64 pt, its 12 pt label under it,
/// then what it costs (quiet) or why it cannot be given (red, never dimmed). The filled orb is ink; an order given this
/// turn has an ink ring twice as heavy; one that cannot be given has a dashed ring and a dimmed label.
struct UnitOrderOrb: View {
    let key: String
    let label: String
    let sub: String?
    let why: String?
    let on: Bool
    let primary: Bool
    /// The column's width, from the tray's (`UnitOrderButtons`).
    let column: CGFloat
    @Environment(\.isEnabled) private var isEnabled

    /// A plain ink glyph for each order (the web's painted orb icons are not in the app yet).
    private var glyph: String {
        switch key {
        case "found": return "flag.fill"
        case "aim": return "scope"
        case "upgrade": return "arrow.up"
        case "siege": return "hammer"
        case "heal": return "cross"
        case "pillage": return "flame"
        case "explore": return "binoculars"
        case "auto_fire": return "target"
        case "stops": return "mappin.and.ellipse"
        case "sleep": return "shield"
        case "skip": return "forward.end"
        case "cancel": return "arrow.uturn.backward"
        case "disband": return "xmark.bin"
        case "show_promotion": return "star"
        case "more": return "ellipsis"
        default: return "circle"
        }
    }

    var body: some View {
        let dim = isEnabled ? 1.0 : 0.5
        VStack(spacing: 3) {
            ZStack {
                Circle().fill(primary ? Atlas.ink : Atlas.vellum)
                Circle()
                    .strokeBorder(Atlas.ink, style: StrokeStyle(lineWidth: on ? 2 : 1, dash: isEnabled ? [] : [4, 3]))
                    .opacity(dim)
                Image(systemName: glyph)
                    .font(.system(size: 19, weight: .semibold))
                    .foregroundColor(primary ? Atlas.paper : Atlas.ink)
                    .opacity(dim)
            }
            .frame(width: 48, height: 48)
            Text(label)
                .font(.system(size: 12, weight: on ? .bold : .semibold))
                .foregroundColor(Atlas.ink)
                .opacity(dim)
                .lineLimit(2)
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
            if let line = why ?? sub {
                Text(line)
                    .font(Atlas.body(12))
                    .foregroundColor(why != nil ? Atlas.bad : Atlas.muted)
                    .lineLimit(2)
                    .multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .frame(width: column, alignment: .top)
        .frame(minHeight: 44)
        .contentShape(Rectangle())
    }
}

/// The promotion chooser in the tray's place: two perk cards side by side; a tap picks one (ink outline), Choose
/// (the tray's one filled button, bottom right) takes it. × puts it off for this turn; Promote brings it back.
struct UnitOrderPromotionTray: View {
    let unit: Selected
    let promotion: UnitOrderPromotion
    let game: NativeGame
    @State private var picked: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .firstTextBaseline) {
                Text("Promote \(unit.name)")
                    .font(Atlas.title(22))
                    .foregroundColor(Atlas.ink)
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
                Spacer()
                CloseButton(label: "Decide later") { game.unitOrder("put_off_promotion") }
            }
            HStack(alignment: .top, spacing: 8) {
                ForEach(promotion.choices, id: \.perk) { choice in
                    let on = picked == choice.perk
                    Button {
                        if on {
                            game.unitOrder("promote", ["perk": choice.perk])
                        } else {
                            Feel.select()
                            picked = choice.perk
                        }
                    } label: {
                        VStack(alignment: .leading, spacing: 4) {
                            HStack(spacing: 4) {
                                if on {
                                    Image(systemName: "checkmark")
                                        .font(.system(size: 12, weight: .bold))
                                }
                                Text(choice.name)
                                    .font(.system(size: 16, weight: .semibold))
                                    .lineLimit(1)
                                    .minimumScaleFactor(0.8)
                            }
                            .foregroundColor(Atlas.ink)
                            Text(choice.summary)
                                .font(Atlas.body(13))
                                .foregroundColor(Atlas.ink)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                        .padding(10)
                        .frame(maxWidth: .infinity, minHeight: 72, alignment: .topLeading)
                        .background(RoundedRectangle(cornerRadius: 12).fill(Atlas.vellum))
                        .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(on ? Atlas.ink : Atlas.rule, lineWidth: on ? 2 : 1))
                        .contentShape(RoundedRectangle(cornerRadius: 12))
                    }
                    .buttonStyle(UnitOrderOrbStyle())
                    .accessibilityLabel("\(choice.name): \(choice.summary)")
                    .accessibilityAddTraits(on ? .isSelected : [])
                }
            }
            .padding(.trailing, 10)
            HStack(alignment: .center, spacing: 8) {
                Text(promotion.note)
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
                Button {
                    if let perk = picked { game.unitOrder("promote", ["perk": perk]) }
                } label: {
                    Text("Choose").frame(minWidth: 132)
                }
                .buttonStyle(AtlasButtonStyle(filled: picked != nil))
                .disabled(picked == nil || game.busy)
            }
            .padding(.trailing, 10)
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque()
        .onChange(of: unit.id) { _ in picked = nil }
    }
}

/// Declare War, a simple page over the map: what happens to the attack and how the fight goes, what else the
/// declaration brings, then Keep the Peace and the declaration filled bottom right. When War cannot be declared now it
/// says why and only Keep the Peace is offered. Declare War queues through the diplomacy path, so the race and empire
/// pages show "Declaring War" with its cancel; its haptic is `Feel.after`'s.
struct UnitOrderWarPage: View {
    let prompt: UnitOrderWarPrompt
    let snapshot: Snapshot
    let game: NativeGame

    init(prompt: UnitOrderWarPrompt, snapshot: Snapshot, game: NativeGame) {
        self.prompt = prompt
        self.snapshot = snapshot
        self.game = game
    }

    var body: some View {
        PageFrame(
            title: "Declare War on \(prompt.empire)?",
            kicker: "You are at Peace with them",
            dismiss: .close,
            onBack: { game.unitOrder("keep_peace") }
        ) {
            if let attack = prompt.attack {
                Text(attack)
                    .font(Atlas.body(16))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if let forecast = prompt.forecast {
                ForecastRows(forecast: forecast)
            }
            ForEach(prompt.lines, id: \.self) { line in
                Text(line)
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if let blocked = prompt.blocked {
                Text(blocked)
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
            }
        } dock: {
            VStack(alignment: .trailing, spacing: 8) {
                if let replaces = prompt.replaces {
                    Text(replaces)
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                HStack(spacing: 8) {
                    Spacer(minLength: 0)
                    Button {
                        game.unitOrder("keep_peace")
                    } label: {
                        Text("Keep the Peace").frame(minWidth: prompt.blocked != nil ? 132 : nil)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: prompt.blocked != nil))
                    if prompt.blocked == nil {
                        Button {
                            game.unitOrder("declare_war")
                        } label: {
                            Text(prompt.confirm).frame(minWidth: 132)
                        }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                        .disabled(game.busy)
                    }
                }
            }
        }
    }
}

/// A captured city's raze toggle on its page: one row, with no heading over it; razing is asked first. An original
/// capital has none.
struct UnitOrderRazeSection: View {
    let raze: UnitOrderRaze
    let game: NativeGame
    @State private var asking = false

    /// The row's words: Raze this city, Don't raze (taking back this turn's order), Stop razing, or Keep razing.
    private var label: String {
        switch raze.step {
        case "starting": return "Don't raze"
        case "on": return "Stop razing"
        case "stopping": return "Keep razing"
        default: return "Raze this city"
        }
    }

    private var status: String {
        switch raze.step {
        case "starting": return "Razing starts when you end the turn."
        case "on": return raze.status ?? "Being razed"
        case "stopping": return "Razing stops when you end the turn."
        default: return raze.rule
        }
    }

    var body: some View {
        Button {
            switch raze.step {
            case "off": asking = true
            // Resuming a raze already under way is a plain toggle.
            case "stopping": game.unitOrder("raze", ["city": Int(raze.city), "razing": true])
            default: game.unitOrder("raze", ["city": Int(raze.city), "razing": false])
            }
        } label: {
            VStack(alignment: .leading, spacing: 2) {
                Text(label)
                    .font(Atlas.body(16))
                    .foregroundColor(Atlas.ink)
                Text(status)
                    .font(Atlas.body(12))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .padding(.vertical, 10)
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .disabled(game.busy)
        .rowGroup()
        .confirmationDialog("Raze this city?", isPresented: $asking, titleVisibility: .visible) {
            Button("Raze it", role: .destructive) {
                game.unitOrder("raze", ["city": Int(raze.city), "razing": true])
            }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text(raze.rule)
        }
    }
}
