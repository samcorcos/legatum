import SwiftUI

// The unit orders beyond moving (crates/native/src/unit_orders.rs): the unit tray's buttons and its More pop-up, the
// promotion chooser that takes the tray's place, the Declare War page when a unit attacks an empire at Peace, and a
// captured city's raze toggle on its page. The session decides what is offered and why not; these views only draw it.

/// One button of the unit tray, or a line of its More pop-up (`UnitAction`).
struct UnitOrderAction: Decodable, Equatable {
    /// What it sends: `{"m": "unit_order", "do": key}`, except `cancel`, `skip` and `sleep` (their own requests).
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
    let attack: String?
    let blocked: String?
    let confirm: String
}

/// The raze toggle on a captured city's page (`RazeControl`).
struct UnitOrderRaze: Decodable, Equatable {
    let city: UInt32
    /// "off", "starting", "on" or "stopping".
    let step: String
    let allowed: Bool
    let why: String?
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

    /// A tray button or a More line was tapped.
    func runUnitOrder(_ action: UnitOrderAction) {
        switch action.key {
        case "cancel": cancelOrder()
        case "skip": skip()
        case "sleep": sleep()
        case "stops": unitOrder("stops", ["on": !action.on])
        default: unitOrder(action.key)
        }
    }
}

/// The tray's order buttons, two rows of three at most, the last of them More when anything is left for it.
struct UnitOrderButtons: View {
    let unit: Selected
    let game: NativeGame
    /// The order waiting for "Are you sure?" (Disband).
    @State private var asking: UnitOrderAction?

    private let columns = Array(repeating: GridItem(.flexible(), spacing: 8, alignment: .top), count: 3)

    var body: some View {
        let actions = unit.actions ?? []
        let more = unit.more ?? []
        LazyVGrid(columns: columns, alignment: .leading, spacing: 8) {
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
                    UnitOrderLabel(label: "More", sub: nil, why: nil, on: false)
                }
                .accessibilityLabel("More orders")
            }
        }
        .padding(.trailing, 10)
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

    private func menuLabel(_ action: UnitOrderAction) -> String {
        if let why = action.why { return "\(action.label): \(why)" }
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
            UnitOrderLabel(label: action.label, sub: action.sub, why: action.why, on: action.on)
        }
        .buttonStyle(RowStyle())
        .disabled(action.why != nil || game.busy)
        .accessibilityLabel(action.label)
        .accessibilityValue(action.on ? "Ordered" : "")
        .accessibilityHint(action.whyFull ?? action.sub ?? "")
    }
}

/// A tray button: its label, and under it what it costs (quiet) or why it cannot be given (red). An order given this
/// turn is drawn with an ink outline twice as heavy and a check.
struct UnitOrderLabel: View {
    let label: String
    let sub: String?
    let why: String?
    let on: Bool
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        VStack(spacing: 1) {
            HStack(spacing: 4) {
                if on {
                    Image(systemName: "checkmark")
                        .font(.system(size: 11, weight: .bold))
                }
                Text(label)
                    .font(.system(size: 15, weight: .semibold))
                    .lineLimit(1)
                    .minimumScaleFactor(0.75)
            }
            .foregroundColor(Atlas.ink)
            if let line = why ?? sub {
                Text(line)
                    .font(Atlas.body(11))
                    .foregroundColor(why != nil ? Atlas.bad : Atlas.muted)
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
            }
        }
        .padding(.horizontal, 6)
        .frame(maxWidth: .infinity, minHeight: 44)
        .background(RoundedRectangle(cornerRadius: 12).fill(Atlas.vellum))
        .overlay(
            RoundedRectangle(cornerRadius: 12)
                .strokeBorder(on ? Atlas.ink : Atlas.rule, style: StrokeStyle(lineWidth: on ? 2 : 1, dash: isEnabled ? [] : [4, 3]))
        )
        .opacity(isEnabled ? 1 : 0.6)
        .contentShape(RoundedRectangle(cornerRadius: 12))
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
                CloseButton { game.unitOrder("put_off_promotion") }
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
                    .buttonStyle(RowStyle())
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
                Button("Choose") {
                    if let perk = picked { game.unitOrder("promote", ["perk": perk]) }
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

/// Declare War, a simple page over the map: what happens to the attack, Keep the peace, and the declaration filled
/// bottom right. When War cannot be declared now it says why and only Keep the peace is offered.
struct UnitOrderWarPage: View {
    let prompt: UnitOrderWarPrompt
    let game: NativeGame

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
            if let blocked = prompt.blocked {
                Text(blocked)
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
            }
        } dock: {
            HStack(spacing: 8) {
                Button("Keep the peace") { game.unitOrder("keep_peace") }
                    .buttonStyle(AtlasButtonStyle(filled: prompt.blocked != nil))
                if prompt.blocked == nil {
                    Button(prompt.confirm) {
                        Feel.commitAttack()
                        game.unitOrder("declare_war")
                    }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                    .disabled(game.busy)
                }
            }
        }
    }
}

/// A captured city's raze toggle on its page: one row; razing is asked first.
struct UnitOrderRazeSection: View {
    let raze: UnitOrderRaze
    let game: NativeGame
    @State private var asking = false

    private var razing: Bool { raze.step == "on" || raze.step == "starting" }

    private var status: String {
        switch raze.step {
        case "starting": return "Razing starts when you end the turn."
        case "on": return "Razing: the city loses 1 population each turn."
        case "stopping": return "Razing stops when you end the turn."
        default: return raze.rule
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Raze")
            Button {
                if razing {
                    game.unitOrder("raze", ["city": Int(raze.city), "razing": false])
                } else {
                    asking = true
                }
            } label: {
                VStack(alignment: .leading, spacing: 2) {
                    Text(razing ? "Stop razing" : "Raze this city")
                        .font(Atlas.body(16))
                        .foregroundColor(raze.allowed ? Atlas.ink : Atlas.muted)
                    Text(raze.why ?? status)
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
            .disabled(!raze.allowed || game.busy)
            .rowGroup()
        }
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
