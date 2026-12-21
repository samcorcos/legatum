import SwiftUI

// The advisor on the native screens (plans/native-client.md, Phase 2b; docs/design/phone-native/02-spec.md §6): one
// line of at most 8 words, headed by your people's seal and closed by ×, saying the tap to make now, with a gilt ring
// on the control it points at (or on the map tile, drawn by the map's overlay). The reason is read by VoiceOver, or
// shown under the line when it is tapped. What to say is worked out in Rust (crates/client/src/advisor.rs, from the
// session's Hard plan for your seat); this file only draws it. The ring is the call to action; × does what Got it
// (a lesson) or Not now (a decision) did; the menu turns the advisor off.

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

    /// The tip's one line: the step to take now.
    var line: String { step?.instruction ?? title }

    /// Why, and how the rule works: read by VoiceOver, or shown when the line is tapped.
    var reason: String { [why, detail].compactMap { $0 }.joined(separator: " ") }

    /// The controls at the foot of the screen (the turn button, the tray's buttons, the open picker's rows): a tip
    /// pointing at one sits under the top bar instead of above the foot.
    static let lowControls: Set<String> = ["turn", "found", "sleep", "confirm", "build", "tech", "changeProduction"]
}

struct AdvisorStepTag: Decodable, Equatable {
    let instruction: String
    let target: AdvisorTargetTag?
}

struct AdvisorTargetTag: Decodable, Equatable {
    /// "tile" or "control".
    let kind: String
    let name: String?
    /// The map tile a "tile" target rings.
    let hex: HexPos?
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

    /// The tip's ×: a lesson is learned (Got it), a decision is left for this turn (Not now).
    func dismissAdvice(_ card: AdvisorCard) {
        if card.acknowledge { advisorSeen(card.id) } else { advisorSkip(card.id) }
    }

    /// The tip sits under the top bar, not above the foot: its target is in the lower third of the screen, or a tray
    /// (a unit, a picker, a forecast) fills the foot and a tip above it would stack two surfaces over the map.
    func adviceUp(_ card: AdvisorCard) -> Bool {
        if let snapshot, snapshot.picker != nil || snapshot.preview != nil || snapshot.selected?.isUnit == true {
            return true
        }
        if let name = card.ringed { return AdvisorCard.lowControls.contains(name) }
        return card.step?.target?.kind == "tile" && advisorTileLow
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

/// The advisor's tip (spec §6): your seal, the step in one line of 38 points, and × (44 points). A tap on the line
/// shows why under it; VoiceOver reads why as the hint.
struct AdvisorTipLine: View {
    let card: AdvisorCard
    @ObservedObject var game: NativeGame
    @State private var open = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 0) {
                Button {
                    Feel.select()
                    open.toggle()
                } label: {
                    HStack(spacing: 8) {
                        AdvisorSealMark(image: game.advisorSeal)
                        Text(card.line)
                            .font(.system(size: 15, weight: .semibold))
                            .foregroundColor(Atlas.ink)
                            .lineLimit(1)
                            .minimumScaleFactor(0.8)
                        Spacer(minLength: 0)
                    }
                    .frame(height: 38)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(card.line)
                .accessibilityHint(card.reason)
                Button {
                    game.dismissAdvice(card)
                } label: {
                    Image(systemName: "xmark")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundColor(Atlas.muted)
                        .frame(width: 44, height: 44)
                        .contentShape(Rectangle())
                }
                .frame(width: 44, height: 38)
                .accessibilityLabel(card.acknowledge ? "Got it" : "Not now")
            }
            if open {
                Text(card.reason)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.trailing, 12)
                    .padding(.bottom, 10)
                    .accessibilityHidden(true)
            }
        }
        .padding(.leading, 10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque(corner: 12)
        .onChange(of: card.id) { _ in open = false }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Advisor")
    }
}

/// Your people's seal at the head of the tip, tinted gilt; a gilt dot until it is drawn.
struct AdvisorSealMark: View {
    let image: UIImage?

    var body: some View {
        Group {
            if let image {
                Image(uiImage: image)
                    .resizable()
                    .renderingMode(.template)
                    .scaledToFit()
                    .foregroundColor(Atlas.gilt)
            } else {
                Circle().fill(Atlas.gilt).padding(6)
            }
        }
        .frame(width: 22, height: 22)
        .accessibilityHidden(true)
    }
}

/// Where a page shows the advisor's tip: in its dock, above its call to action (`PageFrame`).
private struct AdvisorPageTipKey: EnvironmentKey {
    static let defaultValue: AnyView? = nil
}

extension EnvironmentValues {
    var advisorPageTip: AnyView? {
        get { self[AdvisorPageTipKey.self] }
        set { self[AdvisorPageTipKey.self] = newValue }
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
