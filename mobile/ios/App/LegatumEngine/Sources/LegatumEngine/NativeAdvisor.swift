import SwiftUI

// The advisor on the native screens (plans/native-client.md, Phase 2b): one card saying the next decision, why, and
// the exact tap, with a gilt ring on the control it points at (or on the map tile, drawn by the map's overlay). What
// to say is worked out in Rust (crates/client/src/advisor.rs, from the session's Hard plan for your seat); this file
// only draws it. The card never carries a filled button: the ring is the call to action, Got it and Not now are
// quiet links.

/// The advisor's suggestion (`AdvisorCard` in crates/native/src/session.rs).
struct AdvisorCard: Decodable, Equatable {
    let id: String
    let title: String
    let why: String
    let detail: String?
    let steps: [AdvisorStepTag]
    let current: Int
    let acknowledge: Bool
    /// The picker row the current step rings, when that picker is open.
    let row: Int?

    var step: AdvisorStepTag? { steps.indices.contains(current) ? steps[current] : nil }

    /// The control the current step rings ("turn", "research", "menu", "changeProduction", "found", "sleep",
    /// "confirm"; "build" and "tech" ring `row`).
    var ringed: String? {
        guard let target = step?.target, target.kind == "control" else { return nil }
        return target.name
    }
}

struct AdvisorStepTag: Decodable, Equatable {
    let instruction: String
    let target: AdvisorTargetTag?
}

struct AdvisorTargetTag: Decodable, Equatable {
    /// "tile" or "control".
    let kind: String
    let name: String?
}

extension Atlas {
    /// The advisor's ring (`--gilt` on the web).
    static let gilt = Color(red: 0x8F / 255, green: 0x6F / 255, blue: 0x1C / 255)
}

/// What the advisor remembers between games (enabled, lessons seen, routines practised), kept on the phone as the
/// session's own JSON.
enum AdvisorStore {
    static let key = "legatum.native.advisor.v1"

    /// The memory to hand a new session; an empty object starts fresh (the advisor on).
    static func load() -> Any {
        guard let text = UserDefaults.standard.string(forKey: key),
              let object = try? JSONSerialization.jsonObject(with: Data(text.utf8)) else { return [String: Any]() }
        return object
    }

    static func save(_ memory: JSONValue) {
        guard let data = try? JSONSerialization.data(withJSONObject: memory.any),
              let text = String(data: data, encoding: .utf8) else { return }
        if UserDefaults.standard.string(forKey: key) != text {
            UserDefaults.standard.set(text, forKey: key)
        }
    }
}

extension NativeGame {
    /// The control the advisor rings now, if any.
    var ringed: String? { snapshot?.advisor?.ringed }

    /// The advisor is on (it is unless the player turned it off).
    var advisorOn: Bool {
        if case .object(let memory)? = snapshot?.advisorMemory, case .bool(let on)? = memory["enabled"] { return on }
        return true
    }

    /// Got it: a lesson is learned.
    func advisorSeen(_ id: String) {
        Feel.select()
        send(["m": "advisor_seen", "id": id])
    }

    /// Not now: leave this suggestion for this turn.
    func advisorSkip(_ id: String) {
        Feel.select()
        send(["m": "advisor_skip", "id": id])
    }

    func setAdvisor(_ on: Bool) {
        Feel.select()
        send(["m": "advisor_on", "on": on])
    }

    /// Show every step again (for Settings).
    func resetAdvisor() { send(["m": "advisor_reset"]) }

    func openGuide() {
        Feel.select()
        guideOpen = true
    }

    func closeGuide() { guideOpen = false }

    /// Keep what the advisor remembers, and while its plan is still being worked out ask again shortly.
    func adviseAfter(_ next: Snapshot) {
        if let memory = next.advisorMemory { AdvisorStore.save(memory) }
        guard next.advisorPending == true, !advisorPolling else { return }
        advisorPolling = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { [weak self] in
            guard let self else { return }
            self.advisorPolling = false
            guard self.screen == .game, !self.busy else { return }
            self.send(["m": "snapshot"])
        }
    }
}

/// The advisor's card: the decision, why, the step to take now, and quiet links.
struct AdvisorCardView: View {
    let card: AdvisorCard
    let game: NativeGame

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(card.title)
                .font(Atlas.title(17))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
            Text(card.why)
                .font(Atlas.body(14))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
            // How a rule works is for reading before acting: the first step only.
            if let detail = card.detail, card.current == 0 {
                Text(detail)
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if let step = card.step {
                VStack(alignment: .leading, spacing: 1) {
                    if card.steps.count > 1 {
                        Text("Step \(card.current + 1) of \(card.steps.count)")
                            .font(Atlas.body(12))
                            .foregroundColor(Atlas.muted)
                    }
                    Text(step.instruction)
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundColor(Atlas.ink)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .padding(.top, 2)
            }
            HStack(spacing: 18) {
                Spacer(minLength: 0)
                Button(card.acknowledge ? "Got it" : "Not now") {
                    if card.acknowledge { game.advisorSeen(card.id) } else { game.advisorSkip(card.id) }
                }
                .buttonStyle(AdvisorLinkStyle())
                Button("Turn off") { game.setAdvisor(false) }
                    .buttonStyle(AdvisorLinkStyle())
                    .accessibilityLabel("Turn the advisor off")
            }
        }
        .padding(.horizontal, 14)
        .padding(.top, 10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque(corner: 14)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Advisor")
    }
}

/// A quiet link on the advisor's card: accent words, 44 points tall.
struct AdvisorLinkStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: 15, weight: .semibold))
            .foregroundColor(Atlas.accent)
            .frame(minHeight: 44)
            .contentShape(Rectangle())
            .opacity(configuration.isPressed ? 0.6 : 1)
    }
}

/// The gilt ring on the control the advisor points at: it swells and settles (still under Reduce Motion).
struct AdvisorRingMark: ViewModifier {
    let on: Bool
    let corner: CGFloat
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var swell = false

    func body(content: Content) -> some View {
        content.overlay(
            Group {
                if on {
                    RoundedRectangle(cornerRadius: corner)
                        .stroke(Atlas.gilt, lineWidth: 3)
                        .padding(-4)
                        .shadow(color: Atlas.gilt.opacity(0.55), radius: swell ? 9 : 3)
                        .scaleEffect(swell && !reduceMotion ? 1.05 : 1)
                        .onAppear {
                            guard !reduceMotion else { return }
                            withAnimation(.easeInOut(duration: 0.8).repeatForever(autoreverses: true)) { swell = true }
                        }
                        .onDisappear { swell = false }
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                }
            }
        )
    }
}

extension View {
    /// Ring this control while the advisor points at it.
    func advisorRing(_ on: Bool, corner: CGFloat = 22) -> some View {
        modifier(AdvisorRingMark(on: on, corner: corner))
    }
}
