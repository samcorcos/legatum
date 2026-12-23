import SwiftUI

// "Why?" on a forecast (app/src/mobile/trays/WhySheet.tsx): every number of the fight and where it comes from, as rows
// of an icon and a figure. The session sends the whole page (crates/client/src/fight.rs), made from the engine's own
// forecast: nothing here adds, subtracts or words a number, but for the loss written beside "before → after".

/// What a line claims, which colours it.
enum ForecastTone: String, Decodable {
    case good, bad, even, plain, vp

    var colour: Color {
        switch self {
        case .good: return Atlas.good
        case .bad: return Atlas.bad
        case .vp: return Atlas.vp
        case .even, .plain: return Atlas.ink
        }
    }
}

enum ForecastMark: String, Decodable {
    case win, loss, survive, bombard, later
}

struct ForecastBar: Decodable, Equatable {
    /// The owner's name for them: "Walls", "Alpine Redoubt".
    let name: String
    let hp: Int
    let after: Int
    let max: Int
}

struct ForecastSide: Decodable, Equatable {
    let name: String
    let hp: Int
    let after: Int
    let max: Int
    let lost: Bool
    let walls: ForecastBar?
}

struct ForecastSaid: Decodable, Equatable {
    let text: String
    let tone: ForecastTone
}

struct ForecastTerm: Decodable, Equatable {
    /// Empty for a unit's base strength: the side's own picture names it.
    let icon: String
    let label: String
    let value: Int
    let base: Bool
}

struct ForecastStrength: Decodable, Equatable {
    let total: Int
    let terms: [ForecastTerm]
}

struct ForecastPart: Decodable, Equatable {
    let label: String
    let value: Int
}

struct ForecastHealth: Decodable, Equatable {
    let icon: String
    let label: String
    let hp: Int
    /// Nil: lost.
    let after: Int?
    let split: [ForecastPart]
}

struct ForecastNote: Decodable, Equatable {
    let key: String
    let text: String
    let tone: ForecastTone
    let icon: String
}

struct ForecastBlockRow: Decodable, Equatable {
    let label: String
    let value: String
    let note: String?
}

struct ForecastBlock: Decodable, Equatable {
    let title: String
    let rows: [ForecastBlockRow]
    let result: ForecastSaid
}

struct ForecastWhy: Decodable, Equatable {
    let detail: ForecastSaid
    let health: [ForecastHealth]
    let result: ForecastSaid?
    let you: ForecastStrength?
    let them: ForecastStrength?
    let block: ForecastBlock?
    let notes: [ForecastNote]
    let rules: [String]
}

/// One attack's forecast (`ForecastSummary` in crates/native/src/fight.rs).
struct Forecast: Decodable, Equatable {
    let mark: ForecastMark
    let title: String
    let tone: ForecastTone
    let line: String?
    let warn: String?
    let verb: String
    let you: ForecastSide?
    let them: ForecastSide?
    let youPicture: PictureInfo?
    let themPicture: PictureInfo?
    let why: ForecastWhy

    /// An attack that arrives on a later turn has nothing behind its line.
    var hasWhy: Bool { why.you != nil || !why.notes.isEmpty }
}

/// The forecast whose "Why?" is open. Not a view's own state, so the screenshot tour can open it; a forecast that
/// changes or goes away takes its page with it.
final class ForecastWhyState: ObservableObject {
    static let shared = ForecastWhyState()
    @Published var open: Forecast?
}

/// "Why?" with both strengths, bottom left of a forecast: opens the page.
struct ForecastWhyButton: View {
    let forecast: Forecast
    @ObservedObject private var state = ForecastWhyState.shared

    init(forecast: Forecast) {
        self.forecast = forecast
    }

    var body: some View {
        Button {
            Feel.select()
            state.open = forecast
        } label: {
            VStack(alignment: .leading, spacing: 1) {
                Text("Why?")
                    .font(Atlas.title(16))
                    .underline()
                    .foregroundColor(Atlas.ink)
                if let you = forecast.why.you, let them = forecast.why.them {
                    // Beside a wide Ranged Attack at 320 pt it takes two lines ("vs 36" stays together), never a cut number.
                    Text("Strength \(you.total) vs\u{00A0}\(them.total)")
                        .font(Atlas.number(13))
                        .foregroundColor(Atlas.muted)
                        .multilineTextAlignment(.leading)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            .frame(minWidth: 44, minHeight: 44, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .fullScreenCover(isPresented: Binding(
            get: { state.open == forecast },
            set: { if !$0 { state.open = nil } }
        )) {
            ForecastWhyPage(forecast: forecast) { state.open = nil }
        }
        // A forecast that changes, or goes away with its strip, takes its page with it.
        .onChange(of: forecast) { _ in state.open = nil }
        .onDisappear { state.open = nil }
    }
}

/// Every number of the fight.
struct ForecastWhyPage: View {
    let forecast: Forecast
    let close: () -> Void

    private var why: ForecastWhy { forecast.why }

    var body: some View {
        PageFrame(title: forecast.title, onBack: close) {
            // What a capture scores can decide the attack: first.
            notes(why.notes.filter { $0.tone == .vp })
            // Who takes more damage: Health says it with the figures, when there are any.
            if why.health.isEmpty { said(why.detail) }
            if !why.health.isEmpty {
                section("Health") {
                    ForEach(Array(why.health.enumerated()), id: \.offset) { i, row in
                        if i > 0 { RowSeparator() }
                        health(row)
                    }
                }
                if let result = why.result { said(result) }
            }
            if let you = why.you { strength("Your strength", you, forecast.youPicture) }
            if let them = why.them { strength("Their strength", them, forecast.themPicture) }
            if let block = why.block {
                section(block.title) {
                    ForEach(Array(block.rows.enumerated()), id: \.offset) { i, row in
                        if i > 0 { RowSeparator() }
                        line(row.label, row.value, note: row.note)
                    }
                }
                if !block.result.text.isEmpty { said(block.result) }
            }
            notes(why.notes.filter { $0.tone != .vp })
            ForEach(why.rules, id: \.self) { rule in
                Text(rule)
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
        } dock: {
            Button {
                Feel.select()
                close()
            } label: {
                Text("Back").frame(minWidth: 116)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }

    private func said(_ said: ForecastSaid) -> some View {
        Text(said.text)
            .font(Atlas.body(15))
            .foregroundColor(said.tone.colour)
            .fixedSize(horizontal: false, vertical: true)
    }

    @ViewBuilder private func section<Rows: View>(_ title: String, total: Int? = nil, @ViewBuilder rows: () -> Rows) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .firstTextBaseline) {
                SectionHeading(title: title)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 8)
                if let total {
                    Text("\(total)")
                        .font(Atlas.number(20))
                        .foregroundColor(Atlas.ink)
                }
            }
            VStack(spacing: 0) { rows() }
                .rowGroup()
        }
    }

    /// A side's strength: the total, then every line that adds up to it.
    private func strength(_ title: String, _ strength: ForecastStrength, _ picture: PictureInfo?) -> some View {
        section(title, total: strength.total) {
            ForEach(Array(strength.terms.enumerated()), id: \.offset) { i, term in
                if i > 0 { RowSeparator() }
                HStack(spacing: 10) {
                    GameIcon(name: term.icon.isEmpty ? picture?.icon ?? "ui-alert" : term.icon, size: 18)
                        .foregroundColor(Atlas.muted)
                    words(term.label)
                    figure(term)
                }
                .modifier(WhyRow())
            }
        }
    }

    private func figure(_ term: ForecastTerm) -> some View {
        let sign = term.base || term.value == 0 ? "" : term.value > 0 ? "+" : "−"
        let colour = term.base || term.value == 0 ? Atlas.ink : term.value > 0 ? Atlas.good : Atlas.bad
        return Text("\(sign)\(term.base ? term.value : abs(term.value))")
            .font(Atlas.number(15))
            .foregroundColor(colour)
    }

    private func health(_ row: ForecastHealth) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 10) {
                GameIcon(name: row.icon, size: 18)
                    .foregroundColor(Atlas.muted)
                words(row.label)
                Text(forecastFigures(row.hp, row.after))
                    .font(Atlas.number(15))
                    .foregroundColor(Atlas.ink)
                if let after = row.after, after < row.hp {
                    Text("−\(row.hp - after)")
                        .font(Atlas.number(15))
                        .foregroundColor(Atlas.bad)
                }
            }
            if !row.split.isEmpty {
                Text(row.split.map { "\($0.label) −\($0.value)" }.joined(separator: " · "))
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
                    .padding(.leading, 28)
            }
        }
        .modifier(WhyRow())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(spoken(row))
    }

    /// "Your Archer, health 100 to 63, loses 37. City fire takes 27 health, counterattack takes 10".
    private func spoken(_ row: ForecastHealth) -> String {
        let walls = row.icon == "ui-siege"
        var words = walls ? "\(row.label) \(row.hp) to \(row.after ?? 0) health"
            : row.label + ", " + forecastSpoken("health", row.hp, row.after)
        let parts = row.split.enumerated().map { i, part in
            i == 0 ? "\(part.label) takes \(part.value) health" : "\(part.label.lowercased()) takes \(part.value)"
        }
        if !parts.isEmpty { words += ". " + parts.joined(separator: ", ") }
        return words
    }

    private func line(_ label: String, _ value: String, note: String?) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 10) {
                words(label)
                Text(value)
                    .font(Atlas.number(15))
                    .foregroundColor(Atlas.ink)
            }
            if let note {
                Text(note)
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .modifier(WhyRow())
    }

    private func words(_ text: String) -> some View {
        Text(text)
            .font(Atlas.body(15))
            .foregroundColor(Atlas.ink)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder private func notes(_ notes: [ForecastNote]) -> some View {
        if !notes.isEmpty {
            VStack(spacing: 0) {
                ForEach(Array(notes.enumerated()), id: \.offset) { i, note in
                    if i > 0 { RowSeparator() }
                    HStack(alignment: .top, spacing: 10) {
                        GameIcon(name: note.icon, size: 18)
                            .foregroundColor(note.tone == .plain ? Atlas.muted : note.tone.colour)
                        Text(note.text)
                            .font(Atlas.body(15))
                            .foregroundColor(note.tone.colour)
                            .fixedSize(horizontal: false, vertical: true)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .modifier(WhyRow())
                }
            }
            .rowGroup()
        }
    }
}

/// One row of the page: a line of facts, not a button.
private struct WhyRow: ViewModifier {
    func body(content: Content) -> some View {
        content
            .padding(.horizontal, 12)
            .padding(.vertical, 9)
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityElement(children: .combine)
    }
}
