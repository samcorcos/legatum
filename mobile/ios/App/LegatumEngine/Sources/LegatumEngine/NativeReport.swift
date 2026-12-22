import SwiftUI

// The turn report (plans/native-client.md, Phase 2b): what the last turn did, in three sections, most important
// first. Opened from the game menu and from the end-of-turn summary; the session sends it as the snapshot's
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
    let text: String
    /// "good", "bad" or "neutral".
    let tone: String
    /// Where it happened: a tap shows it on the map.
    let at: HexPos?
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

    /// A good line is marked ▲, a bad one ▼ (and said so to VoiceOver); the rest a small dot.
    private func mark(_ tone: String) -> (symbol: String, colour: Color, size: CGFloat, said: String) {
        switch tone {
        case "good": return ("arrowtriangle.up.fill", Atlas.good, 12, "Good: ")
        case "bad": return ("arrowtriangle.down.fill", Atlas.bad, 12, "Bad: ")
        default: return ("circle.fill", Atlas.rule, 7, "")
        }
    }

    var body: some View {
        PageFrame(title: "Turn \(report.turn) report", dismiss: .close, onBack: { game.closePage() }) {
            if report.sections.isEmpty {
                Text("Nothing happened to your empire last turn.")
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.muted)
            }
            ForEach(Array(report.sections.enumerated()), id: \.offset) { _, section in
                VStack(alignment: .leading, spacing: 8) {
                    SectionHeading(title: section.title)
                    VStack(spacing: 0) {
                        ForEach(Array(section.rows.enumerated()), id: \.offset) { index, row in
                            if index > 0 { RowSeparator() }
                            line(row)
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

    private func line(_ row: ReportRow) -> some View {
        let mark = self.mark(row.tone)
        let label = HStack(alignment: .firstTextBaseline, spacing: 10) {
            Image(systemName: mark.symbol)
                .font(.system(size: mark.size))
                .foregroundColor(mark.colour)
                .frame(width: 12)
            Text(row.text)
                .font(Atlas.body(15))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 4)
            if row.at != nil {
                Image(systemName: "map")
                    .font(.system(size: 13))
                    .foregroundColor(Atlas.muted)
            }
        }
        .padding(.vertical, 10)
        .padding(.horizontal, 12)
        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
        .contentShape(Rectangle())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(mark.said + row.text)
        return Group {
            if let at = row.at {
                Button { game.showOnMap(at) } label: { label }
                    .buttonStyle(RowStyle())
                    .accessibilityHint("Shows it on the map")
            } else {
                label
            }
        }
    }
}
