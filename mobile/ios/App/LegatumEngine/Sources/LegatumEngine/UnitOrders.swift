import SwiftUI

// The unit orders beyond moving (crates/native/src/unit_orders.rs): the unit tray's row of orbs (More opens the unit's
// page, NativeUnitPage.swift), the promotion chooser that takes the tray's place, the Declare War page when a unit
// attacks an empire at Peace, and a captured city's raze toggle on its page. The session decides what is offered and why not; these views only draw it.

/// One button of the unit tray, or a row of its page (`UnitAction`).
struct UnitOrderAction: Decodable, Equatable {
    /// What it sends: `{"m": "unit_order", "do": key}`, except `cancel`, `skip`, `sleep` and `found` (their own
    /// requests).
    let key: String
    /// The web's icon for it, for `GameIcon`.
    let icon: String
    let label: String
    /// What it costs or pays, under the label.
    let sub: String?
    /// Why it cannot be given now, in a few words (greyed).
    let why: String?
    /// The full reason, for VoiceOver and the unit page.
    let whyFull: String?
    /// This turn's order (or the unit's standing order) is this one.
    let on: Bool
    /// Ask first, with this question.
    let confirm: String?
    /// The tray's one filled orb (Found city, Ranged Attack).
    let primary: Bool

    /// What VoiceOver adds: why it can't be given, or that a second tap takes the order back. Explore, Auto-fire and
    /// Add a stop say so in their own label.
    var hint: String {
        if why == nil, on, !["explore", "auto_fire", "stops"].contains(key) { return "Takes the order back" }
        return whyFull ?? ""
    }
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
    /// The attack it asks about, which Declare War sends back; no unit when it only declares.
    let unit: UInt32?
    let target: HexPos
    let team: Int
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
    /// Send one unit order (`{"m": "unit_order", "unit": 7, "do": ...}`). It names its unit (a city's raze and Keep the
    /// Peace have none) and the state it wants (`on`), never a bare toggle: sent twice, it is given once.
    func unitOrder(_ order: String, unit: UInt32? = nil, _ extra: [String: Any] = [:]) {
        var request = extra
        request["m"] = "unit_order"
        request["do"] = order
        if let unit { request["unit"] = Int(unit) }
        send(request)
    }

    /// A tray button or an order on the unit page was tapped. A pressed Found city, Fortify or Skip takes its order back (there is
    /// no Cancel beside it).
    func runUnitOrder(_ action: UnitOrderAction, unit: UInt32) {
        switch action.key {
        case "cancel": send(["m": "cancel_order", "unit": Int(unit)])
        case "found", "skip", "sleep": send(["m": action.key, "unit": Int(unit), "on": !action.on])
        default: unitOrder(action.key, unit: unit, ["on": !action.on])
        }
    }
}

/// The tray's orders as one row of orbs (docs/design/phone-native/02-spec.md §4): up to four, then More, which
/// opens the unit's page for its details and the orders that did not fit. The order the unit is most likely wanted for (Found city, Ranged Attack) is the one filled orb.
struct UnitOrderButtons: View {
    let unit: Selected
    /// Observed: the advisor's ring comes back when the turn's fights end, with the same unit and snapshot.
    @ObservedObject var game: NativeGame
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
            Button {
                Feel.select()
                game.unitOrder("page", unit: unit.id)
            } label: {
                UnitOrderOrb(icon: "ui-chevron-up", label: "More", sub: nil, why: nil, on: false, primary: false, column: column)
            }
            .buttonStyle(UnitOrderOrbStyle())
            // The advisor's step is under More ("Tap More, then Explore."): More carries its ring.
            .advisorRing(more.contains { $0.key == game.ringed }, corner: 16)
            .disabled(game.busy)
            .accessibilityLabel("More: \(unit.name) details and orders")
            Spacer(minLength: 0)
        }
        .frame(minWidth: 0, maxWidth: .infinity, alignment: .leading)
        .background(GeometryReader { proxy in
            Color.clear
                .onAppear { width = proxy.size.width }
                .onChange(of: proxy.size.width) { width = $0 }
        })
    }

    private func button(_ action: UnitOrderAction) -> some View {
        Button {
            game.runUnitOrder(action, unit: unit.id)
        } label: {
            UnitOrderOrb(icon: action.icon, label: action.label, sub: action.sub, why: action.why, on: action.on,
                         primary: action.primary, column: column)
        }
        .buttonStyle(UnitOrderOrbStyle())
        // The advisor rings the orb its step names (`found`, `sleep`, `explore`).
        .advisorRing(game.ringed == action.key, corner: 16)
        .disabled(action.why != nil || game.busy)
        .accessibilityLabel([action.label, action.sub].compactMap { $0 }.joined(separator: ", "))
        .accessibilityValue(action.on ? "Ordered" : action.why ?? "")
        .accessibilityHint(action.hint)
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
/// then what it costs or why it cannot be given (both muted, never dimmed; red is for losses and refusals). The filled
/// orb is ink; an order given this turn has an ink ring twice as heavy; one that cannot be given has a dashed grey ring,
/// no fill and a muted label.
struct UnitOrderOrb: View {
    /// The web's icon (`GameIcon`).
    let icon: String
    let label: String
    let sub: String?
    let why: String?
    let on: Bool
    let primary: Bool
    /// The column's width, from the tray's (`UnitOrderButtons`).
    let column: CGFloat
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        VStack(spacing: 3) {
            ZStack {
                Circle().fill(!isEnabled ? Color.clear : primary ? Atlas.ink : Atlas.vellum)
                Circle()
                    .strokeBorder(isEnabled ? Atlas.ink : Atlas.rule2,
                                  style: StrokeStyle(lineWidth: on ? 2 : 1, dash: isEnabled ? [] : [4, 3]))
                GameIcon(name: icon, size: 22)
                    .foregroundColor(!isEnabled ? Atlas.rule2 : primary ? Atlas.paper : Atlas.ink)
            }
            .frame(width: 48, height: 48)
            Text(label)
                .font(Atlas.strong(12))
                .foregroundColor(isEnabled ? Atlas.ink : Atlas.muted)
                .lineLimit(2)
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
            if let line = why ?? sub {
                Text(line)
                    .font(Atlas.body(12))
                    .foregroundColor(Atlas.muted)
                    .lineLimit(2)
                    .multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
                    // "promotion" is as wide as a 57 pt column: the line may reach into the gaps beside it.
                    .padding(.horizontal, -4)
            }
        }
        .frame(width: column, alignment: .top)
        .frame(minHeight: 44)
        .contentShape(Rectangle())
    }
}

/// The unit's painting at the head of its tray. The web's stands half out of the tray's top; here it keeps inside, so
/// it never covers the line or strip above the tray.
struct UnitTrayPicture: View {
    let art: String?

    var body: some View {
        if let art { GamePicture(art: art, size: 52, frame: .plain) }
    }
}

/// The promotion chooser in the tray's place: two perk cards side by side; a tap picks one (ink outline), Choose
/// (the tray's one filled button, bottom right) takes it. × puts it off for this turn; Promote brings it back.
struct UnitOrderPromotionTray: View {
    let unit: Selected
    let promotion: UnitOrderPromotion
    @ObservedObject var game: NativeGame
    @State private var picked: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .center, spacing: 10) {
                UnitTrayPicture(art: unit.art)
                Text("Promote \(unit.name)")
                    .font(Atlas.title(22))
                    .foregroundColor(Atlas.ink)
                    .lineLimit(2)
                    .minimumScaleFactor(0.8)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
                CloseButton(label: "Decide later") { game.unitOrder("put_off_promotion", unit: unit.id) }
            }
            PerkCards(choices: promotion.choices, picked: $picked) { perk in
                game.unitOrder("promote", unit: unit.id, ["perk": perk])
            }
            .padding(.trailing, 10)
            // The promotion chooser hides the map tools and their key, so it carries the Settle key while Settle is on.
            if let lens = game.snapshot?.lens, lens.settle {
                SettleTrayKey(lens: lens)
                    .padding(.trailing, 10)
            }
            HStack(alignment: .center, spacing: 8) {
                Text(promotion.note)
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
                Button {
                    if let perk = picked { game.unitOrder("promote", unit: unit.id, ["perk": perk]) }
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
        .padding(.top, 8)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque()
        .onChange(of: unit.id) { _ in picked = nil }
    }
}

/// Two perk cards side by side (the tray's chooser, the unit page and the air wing page): a tap picks one (a 2 pt ink
/// outline, never a check mark), a second tap on the picked card takes it (`choose`), as the button that answers them does.
struct PerkCards: View {
    let choices: [UnitOrderPerk]
    @Binding var picked: String?
    let choose: (String) -> Void

    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            ForEach(choices, id: \.perk) { choice in
                let on = picked == choice.perk
                Button {
                    if on {
                        choose(choice.perk)
                    } else {
                        Feel.select()
                        picked = choice.perk
                    }
                } label: {
                    VStack(alignment: .leading, spacing: 4) {
                        // "Precision Bombing" wraps at 320 pt rather than shrink.
                        Text(choice.name)
                            .font(Atlas.strong(16))
                            .foregroundColor(Atlas.ink)
                            .lineLimit(2)
                            .fixedSize(horizontal: false, vertical: true)
                        Text(choice.summary)
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.ink)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .padding(10)
                    .frame(maxWidth: .infinity, minHeight: 72, alignment: .topLeading)
                    // Side by side, both cards take the taller one's height.
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                    .background(RoundedRectangle(cornerRadius: 12).fill(Atlas.vellum))
                    .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(on ? Atlas.ink : Atlas.rule, lineWidth: on ? 2 : 1))
                    .contentShape(RoundedRectangle(cornerRadius: 12))
                }
                .buttonStyle(UnitOrderOrbStyle())
                .accessibilityLabel("\(choice.name): \(choice.summary)")
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
        .fixedSize(horizontal: false, vertical: true)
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
            if let forecast = prompt.forecast {
                ForecastRows(forecast: forecast)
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
                    Button {
                        game.unitOrder("keep_peace")
                    } label: {
                        Text("Keep the Peace").frame(minWidth: prompt.blocked != nil ? 132 : nil)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: prompt.blocked != nil))
                    .layoutPriority(1)
                    if prompt.blocked == nil {
                        // On a 320 pt screen the longer labels take two lines beside Keep the Peace.
                        Button {
                            game.unitOrder("declare_war", unit: prompt.unit, [
                                "target": ["q": Int(prompt.target.q), "r": Int(prompt.target.r)], "team": prompt.team,
                            ])
                        } label: {
                            // "Declare War" alone keeps to one line at 320 pt; "Declare War and attack" takes two.
                            Text(prompt.confirm)
                                .lineLimit(prompt.confirm == "Declare War" ? 1 : 2)
                                .multilineTextAlignment(.center)
                                .padding(.vertical, 4)
                        }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                        .disabled(game.busy)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .trailing)
            }
        }
        .onAppear { Feel.sheet() }
        .onChange(of: prompt.team) { _ in Feel.sheet() }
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
