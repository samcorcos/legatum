import SwiftUI

// The turn report (plans/native-client.md, Phase 2b): what the last turn did, in up to four sections, most
// important first. Opened from the game menu and from the end-of-turn summary; the session sends it as the snapshot's
// `report` while it is open (crates/native/src/report.rs).

struct TurnReport: Decodable {
    /// The turn that was resolved.
    let turn: Int
    let sections: [ReportSection]
}

struct ReportSection: Decodable {
    let title: String
    let rows: [ReportRow]
}

struct ReportRow: Decodable {
    /// A long line's first sentence. A line that shows a health change or opens with a unit's own name stays whole.
    let text: String
    /// The rest of a long line: it opens under the row.
    let more: String?
    /// "good", "bad" or "neutral".
    let tone: String
    /// Where it happened, for Show on map.
    let at: HexPos?
}

/// A line of the end-of-turn summary: a row's text and its tone.
struct SummaryLine: Decodable, Equatable {
    let text: String
    let tone: String
}

/// News is marked good with ▲ and bad with ▼ (and said so to VoiceOver); the rest has a small dot.
struct ToneMark: View {
    let tone: String

    var body: some View {
        Image(systemName: tone == "good" ? "arrowtriangle.up.fill" : tone == "bad" ? "arrowtriangle.down.fill" : "circle.fill")
            .font(.system(size: tone == "good" || tone == "bad" ? 12 : 7))
            .foregroundColor(tone == "good" ? Atlas.good : tone == "bad" ? Atlas.bad : Atlas.rule)
            .frame(width: 12)
            .accessibilityHidden(true)
    }

    /// A line for VoiceOver: its tone in words, and "200 to 120 health" for "200 → 120 health".
    static func said(_ tone: String, _ text: String) -> String {
        let mark = tone == "good" ? "Good: " : tone == "bad" ? "Bad: " : ""
        return mark + text.replacingOccurrences(of: " → ", with: " to ")
    }
}

extension NativeGame {
    func openReport() { send(["m": "open_report"]) }

    /// Put the report away and glide the map to where a line happened.
    func showOnMap(_ at: HexPos) {
        closePage()
        focus(at)
    }
}

struct ReportPage: View {
    let report: TurnReport
    let snapshot: Snapshot
    let game: NativeGame

    /// The rows whose rest is open, by section and row ("0.2").
    @State var opened: Set<String> = []

    var body: some View {
        PageFrame(title: "Turn \(report.turn) report", dismiss: .close, onBack: { game.closePage() }) {
            if report.sections.isEmpty {
                Text("Nothing happened to your empire last turn.")
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.muted)
            }
            ForEach(Array(report.sections.enumerated()), id: \.offset) { part, section in
                VStack(alignment: .leading, spacing: 8) {
                    SectionHeading(title: section.title)
                    VStack(spacing: 0) {
                        ForEach(Array(section.rows.enumerated()), id: \.offset) { index, row in
                            if index > 0 { RowSeparator() }
                            line(row, id: "\(part).\(index)")
                        }
                    }
                    .rowGroup()
                }
            }
        } dock: {
            Button {
                game.closePage()
            } label: {
                Text("Back to the map").frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }

    /// A row with more to say opens it; any other shows its place on the map.
    @ViewBuilder
    private func line(_ row: ReportRow, id: String) -> some View {
        if let more = row.more {
            let open = opened.contains(id)
            VStack(alignment: .leading, spacing: 0) {
                Button {
                    Feel.select()
                    if open { opened.remove(id) } else { opened.insert(id) }
                } label: {
                    label(row, glyph: open ? "minus" : "plus")
                }
                .buttonStyle(RowStyle())
                .accessibilityHint(open ? "Hides the rest" : "Shows the rest")
                if open {
                    VStack(alignment: .leading, spacing: 0) {
                        Text(more)
                            .font(Atlas.body(14))
                            .foregroundColor(Atlas.muted)
                            .fixedSize(horizontal: false, vertical: true)
                            .padding(.bottom, 10)
                            .accessibilityLabel(ToneMark.said("neutral", more))
                        if let at = row.at {
                            Button { game.showOnMap(at) } label: {
                                Label("Show on map", systemImage: "map")
                                    .font(Atlas.body(15))
                                    .foregroundColor(Atlas.ink)
                                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                                    .contentShape(Rectangle())
                            }
                            .buttonStyle(RowStyle())
                        }
                    }
                    // Under the sentence: past the mark and its gap.
                    .padding(.leading, 34)
                    .padding(.trailing, 12)
                }
            }
        } else if let at = row.at {
            Button { game.showOnMap(at) } label: { label(row, glyph: "map") }
                .buttonStyle(RowStyle())
                .accessibilityHint("Shows it on the map")
        } else {
            label(row, glyph: nil)
        }
    }

    private func label(_ row: ReportRow, glyph: String?) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            ToneMark(tone: row.tone)
            Text(row.text)
                .font(Atlas.body(15))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 4)
            if let glyph {
                Image(systemName: glyph)
                    .font(.system(size: 13))
                    .foregroundColor(Atlas.muted)
            }
        }
        .padding(.vertical, 10)
        .padding(.horizontal, 12)
        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
        .contentShape(Rectangle())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(ToneMark.said(row.tone, row.text))
    }
}
