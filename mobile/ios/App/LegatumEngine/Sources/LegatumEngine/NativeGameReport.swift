import SwiftUI

// The game report (the web phone's Game report, app/src/mobile/moments/GameReportPage.tsx): a page behind the end
// plate's Game report, in three parts: Summary, Over time and Battles. Every number and word is worked out in Rust
// (crates/client/src/postgame.rs); this file only draws them.

struct GameReportInfo: Decodable {
    let standings: [GameReportStanding]
    let story: [GameReportEntry]
    let measures: [GameReportMeasure]
    let tallies: [GameReportTally]
    let battles: [GameReportEntry]
}

struct GameReportStanding: Decodable {
    let name: String
    /// "Won the game", "Fell on turn 140" or "Still standing".
    let fate: String
    /// "10 VP" or "Score 1,240".
    let value: String
    let mine: Bool
    let alive: Bool
}

struct GameReportEntry: Decodable {
    let turn: Int
    let text: String
    /// "mine", "against" or "neutral".
    let tone: String
}

struct GameReportTally: Decodable {
    let name: String
    /// "3 wars · 2 cities taken · 1 lost".
    let text: String
    let mine: Bool
}

/// One measure's chart, with its lines in the list's order (most at the end first).
struct GameReportMeasure: Decodable {
    let label: String
    let note: String
    let firstTurn: Int
    let lastTurn: Int
    let target: Int?
    let low: Int
    let high: Int
    let lowLabel: String
    let highLabel: String
    /// The chart in words, for VoiceOver.
    let spoken: String
    let lines: [GameReportLine]
}

struct GameReportLine: Decodable {
    let name: String
    let mine: Bool
    /// 0 is your own unbroken line; every other empire has a dash pattern of its own.
    let style: Int
    /// "#rrggbb".
    let ink: String
    let values: [Int]
    let last: String

    var colour: Color {
        let hex = UInt32(ink.dropFirst(), radix: 16) ?? 0
        return Color(red: Double((hex >> 16) & 0xFF) / 255, green: Double((hex >> 8) & 0xFF) / 255,
                     blue: Double(hex & 0xFF) / 255)
    }

    /// The borders' dash patterns (`theme.ts::PLAYER_BORDER_DASH`), so lines differ by more than colour.
    var stroke: StrokeStyle {
        let dashes: [[CGFloat]] = [[], [6, 3], [2, 3], [8, 3, 2, 3], [10, 4], [4, 3, 4, 7], [8, 3, 2, 3, 2, 3], [2, 3, 2, 7]]
        return StrokeStyle(lineWidth: mine ? 3 : 2, lineJoin: .round, dash: dashes[style % dashes.count])
    }
}

enum GameReportPart: String, CaseIterable {
    case summary = "Summary"
    case time = "Over time"
    case battles = "Battles"

    /// The part the page opens on (the screenshot tour sets it).
    static var opening = GameReportPart.summary
}

struct GameReportPage: View {
    let report: GameReportInfo
    let game: NativeGame
    @State private var part = GameReportPart.opening

    var body: some View {
        // Back leads to the result the report was opened from.
        PageFrame(title: "Game report", onBack: { game.send(["m": "show_end"]) }) {
            HStack(spacing: 6) {
                ForEach(GameReportPart.allCases, id: \.self) { segment($0) }
            }
            switch part {
            case .summary: summary
            case .time: GameReportOverTime(measures: report.measures)
            case .battles: battles
            }
        } dock: {
            HStack(spacing: 8) {
                Button("View the map") {
                    Feel.select()
                    game.closePage()
                }
                .buttonStyle(AtlasButtonStyle())
                Spacer(minLength: 0)
                // The pair fits 288 pt: the quiet one shrinks first.
                Button { leave() } label: {
                    Text(game.isOnline ? "Leave game" : "Back to title").frame(minWidth: 132)
                }
                .buttonStyle(AtlasButtonStyle(filled: true))
            }
        }
    }

    /// The host's leaving closes the game for every player, so it asks first, as the menu does.
    private func leave() {
        if game.isOnline { Feel.select() }
        if game.snapshot?.online?.host == true {
            game.askEndOnlineGame()
        } else {
            game.backToTitle()
        }
    }

    /// The chosen part is an ink outline: the one filled control is the dock's.
    private func segment(_ this: GameReportPart) -> some View {
        let on = this == part
        return Button {
            if !on { Feel.select() }
            part = this
        } label: {
            Text(this.rawValue)
                .font(Atlas.body(15).weight(.semibold))
                .lineLimit(1)
                .minimumScaleFactor(0.85)
                .foregroundColor(on ? Atlas.ink : Atlas.muted)
                .frame(maxWidth: .infinity, minHeight: 44)
                .background(RoundedRectangle(cornerRadius: 12).fill(Atlas.vellum))
                .overlay(RoundedRectangle(cornerRadius: 12)
                    .strokeBorder(on ? Atlas.ink : Atlas.rule, lineWidth: on ? 1.5 : 1))
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    @ViewBuilder private var summary: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Final standings")
            VStack(spacing: 0) {
                ForEach(Array(report.standings.enumerated()), id: \.offset) { index, row in
                    if index > 0 { RowSeparator() }
                    HStack(spacing: 8) {
                        named(row.name, under: row.fate, mine: row.mine, muted: !row.alive)
                        Spacer(minLength: 8)
                        Text(row.value)
                            .font(Atlas.number(15))
                            .foregroundColor(Atlas.ink)
                            .fixedSize()
                    }
                    .modifier(GameReportRow())
                }
            }
            .rowGroup()
        }
        if !report.story.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Your story")
                entries(report.story)
            }
        }
    }

    @ViewBuilder private var battles: some View {
        if report.battles.isEmpty {
            Text("No wars were fought this game.")
                .font(Atlas.body(15))
                .foregroundColor(Atlas.muted)
        } else {
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Wars and cities")
                VStack(spacing: 0) {
                    ForEach(Array(report.tallies.enumerated()), id: \.offset) { index, row in
                        if index > 0 { RowSeparator() }
                        named(row.name, under: row.text, mine: row.mine, muted: false)
                            .modifier(GameReportRow())
                    }
                }
                .rowGroup()
            }
            entries(report.battles)
        }
    }

    private func named(_ name: String, under: String, mine: Bool, muted: Bool) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(name)
                .font(Atlas.body(16).weight(mine ? .semibold : .regular))
                .foregroundColor(muted ? Atlas.muted : Atlas.ink)
            Text(under)
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
        }
        .fixedSize(horizontal: false, vertical: true)
    }

    /// Dated lines: yours in semibold, one that went against you in red.
    private func entries(_ rows: [GameReportEntry]) -> some View {
        LazyVStack(spacing: 0) {
            ForEach(Array(rows.enumerated()), id: \.offset) { index, row in
                if index > 0 { RowSeparator() }
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Text(row.text)
                        .font(Atlas.body(15).weight(row.tone == "neutral" ? .regular : .semibold))
                        .foregroundColor(row.tone == "against" ? Atlas.bad : Atlas.ink)
                        .fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 8)
                    Text("Turn \(row.turn)")
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                        .fixedSize()
                }
                .modifier(GameReportRow())
            }
        }
        .rowGroup()
    }
}

/// A row's padding and least height; VoiceOver reads it as one.
private struct GameReportRow: ViewModifier {
    func body(content: Content) -> some View {
        content
            .padding(.vertical, 8)
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            .contentShape(Rectangle())
            .accessibilityElement(children: .combine)
    }
}

/// One measure at a time, full width: every empire's line, yours drawn heavier, and the final values under it. A tap
/// on an empire picks out its line.
private struct GameReportOverTime: View {
    let measures: [GameReportMeasure]
    @State private var chosen = 0
    /// The picked empire, by its line's `style` (one per empire).
    @State private var focus: Int?

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            if measures.indices.contains(chosen) {
                let measure = measures[chosen]
                Menu {
                    Picker("Measure", selection: $chosen) {
                        ForEach(measures.indices, id: \.self) { Text(measures[$0].label).tag($0) }
                    }
                } label: {
                    HStack(spacing: 6) {
                        Text(measure.label).font(Atlas.title(19))
                        Image(systemName: "chevron.down").font(.system(size: 12, weight: .semibold))
                    }
                    .foregroundColor(Atlas.ink)
                    .padding(.horizontal, 16)
                    .frame(minHeight: 44)
                    .background(Capsule().fill(Atlas.vellum))
                    .overlay(Capsule().stroke(Atlas.rule, lineWidth: 1))
                    .contentShape(Rectangle())
                }
                .accessibilityLabel("Measure: \(measure.label)")
                .onChange(of: chosen) { _ in Feel.select() }
                VStack(spacing: 6) {
                    HStack(spacing: 6) {
                        VStack(alignment: .trailing) {
                            Text(measure.highLabel)
                            Spacer(minLength: 0)
                            Text(measure.lowLabel)
                        }
                        GameReportChart(measure: measure, focus: focus)
                    }
                    .frame(height: 200)
                    HStack(alignment: .firstTextBaseline, spacing: 8) {
                        Text("Turn \(measure.firstTurn)").fixedSize()
                        Text(measure.note)
                            .multilineTextAlignment(.center)
                            .frame(maxWidth: .infinity)
                            .fixedSize(horizontal: false, vertical: true)
                        Text("Turn \(measure.lastTurn)").fixedSize()
                    }
                }
                .font(Atlas.body(12).monospacedDigit())
                .foregroundColor(Atlas.muted)
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(measure.spoken)
                .accessibilityAddTraits(.isImage)
                VStack(alignment: .leading, spacing: 8) {
                    SectionHeading(title: "At the end")
                    VStack(spacing: 0) {
                        ForEach(Array(measure.lines.enumerated()), id: \.offset) { index, line in
                            if index > 0 { RowSeparator() }
                            row(line)
                        }
                    }
                    .rowGroup()
                }
            }
        }
    }

    private func row(_ line: GameReportLine) -> some View {
        let on = focus == line.style
        return Button {
            Feel.select()
            focus = on ? nil : line.style
        } label: {
            HStack(spacing: 10) {
                Path { path in
                    path.move(to: CGPoint(x: 0, y: 6))
                    path.addLine(to: CGPoint(x: 36, y: 6))
                }
                .stroke(line.colour, style: line.stroke)
                .frame(width: 36, height: 12)
                .accessibilityHidden(true)
                Text(line.name)
                    .font(Atlas.body(16).weight(line.mine ? .semibold : .regular))
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 8)
                if on {
                    Image(systemName: "checkmark")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundColor(Atlas.accent)
                        .accessibilityHidden(true)
                }
                Text(line.last).font(Atlas.number(15))
            }
            .foregroundColor(Atlas.ink)
            .modifier(GameReportRow())
        }
        .buttonStyle(RowStyle())
        .accessibilityAddTraits(on ? .isSelected : [])
        .accessibilityHint("Highlights this line on the chart")
    }
}

/// The lines, the baseline and the VP target.
private struct GameReportChart: View {
    let measure: GameReportMeasure
    let focus: Int?

    var body: some View {
        GeometryReader { geo in
            // Half the heaviest line stays inside the frame at the top and the foot.
            let height = geo.size.height - 4
            let turns = CGFloat(max(1, measure.lastTurn - measure.firstTurn))
            let span = CGFloat(max(1, measure.high - measure.low))
            let y = { (value: Int) -> CGFloat in 2 + height * (1 - CGFloat(value - measure.low) / span) }
            let level = { (value: Int) -> Path in
                Path { path in
                    path.move(to: CGPoint(x: 0, y: y(value)))
                    path.addLine(to: CGPoint(x: geo.size.width, y: y(value)))
                }
            }
            level(0).stroke(Atlas.rule, lineWidth: 1)
            if let target = measure.target {
                level(target).stroke(Atlas.vp, style: StrokeStyle(lineWidth: 1, dash: [4, 3]))
            }
            // Yours last, over the others.
            ForEach(measure.lines.filter { !$0.mine } + measure.lines.filter { $0.mine }, id: \.style) { line in
                Path { path in
                    path.addLines(line.values.enumerated().map { turn, value in
                        CGPoint(x: geo.size.width * CGFloat(turn) / turns, y: y(value))
                    })
                }
                .stroke(line.colour, style: line.stroke)
                .opacity(focus == nil || focus == line.style ? 1 : 0.2)
            }
        }
    }
}
