// The turn's small news with a picture (plans/native-client.md; the web phone's `MomentStrip`): a city founded, taken or
// grown into something new, a camp cleared, a ruin explored, a treaty signed. One strip at a time under the top bar, for
// a few seconds each: it covers no page, holds up nothing and needs no tap. The session names them
// (`crates/native/src/moments/strips.rs`), and the turn report has every one.

import SwiftUI
import UIKit

/// One strip, as the session wrote it.
struct StripInfo: Decodable, Equatable {
    let title: String
    let line: String
    /// "good", "bad" or "neutral".
    let tone: String
    /// Its picture under `public/terrain`.
    let art: String?
    /// With no picture of its own: the people it is about.
    let people: String?
    /// Where it happened: a tap shows it on the map.
    let at: HexPos?
    /// How long it stands, in milliseconds.
    let ms: Int
}

/// How far the strips of one turn have played (`NativeGame.stripsAt`).
struct StripPlace: Equatable {
    let turn: Int
    var next: Int
}

extension NativeGame {
    /// The strip on screen, or waiting for the turn's summary or a page to close: nil once the turn's have played.
    var strip: StripInfo? {
        guard let place = stripsAt, let last = snapshot?.lastTurn, last.turn == place.turn,
              let strips = last.strips, place.next < strips.count else { return nil }
        return strips[place.next]
    }

    var stripsMore: Int {
        guard let place = stripsAt, let last = snapshot?.lastTurn, place.next + 1 == last.strips?.count else { return 0 }
        return last.stripsMore ?? 0
    }

    func nextStrip() { stripsAt?.next += 1 }

    /// Take the player to where it happened; its place in line goes to the next.
    func openStrip(_ strip: StripInfo) {
        Feel.select()
        if let at = strip.at { focus(at) }
        nextStrip()
    }

    /// "2 more": the turn report has them.
    func openStripsReport() {
        stripsAt = nil
        dismissSummary()
        openReport()
    }
}

struct MomentStrip: View {
    let strip: StripInfo
    /// The turn's other news of the kind, which only the turn report has: said on the last strip.
    let more: Int
    @ObservedObject var game: NativeGame

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            news
            if more > 0 {
                Button("\(more) more in the turn report") {
                    Feel.select()
                    game.openStripsReport()
                }
                .font(Atlas.body(14))
                .foregroundColor(Atlas.ink)
                .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                .overlay(Rectangle().fill(Atlas.rule).frame(height: 1), alignment: .top)
            }
        }
        .padding(.leading, 10)
        .padding(.vertical, 4)
        .modifier(Plaque(corner: 14, edge: strip.tone == "bad" ? Atlas.bad : Atlas.ink.opacity(0.85)))
        // Its time stops with a page over the map, and starts again when the page closes.
        .task(id: game.stripsAt) {
            UIAccessibility.post(notification: .announcement, argument: "\(strip.title). \(strip.line)")
            // VoiceOver reads for longer than the eye needs.
            let ms = UIAccessibility.isVoiceOverRunning ? strip.ms * 2 : strip.ms
            try? await Task.sleep(nanoseconds: UInt64(ms) * 1_000_000)
            if !Task.isCancelled { game.nextStrip() }
        }
    }

    private var news: some View {
        HStack(spacing: 10) {
            Button { game.openStrip(strip) } label: {
                HStack(spacing: 10) {
                    picture
                    VStack(alignment: .leading, spacing: 1) {
                        Text(strip.title)
                            .font(Atlas.title(17))
                            .foregroundColor(Atlas.ink)
                        Text(strip.line)
                            .font(Atlas.body(14))
                            .foregroundColor(strip.tone == "bad" ? Atlas.bad : Atlas.muted)
                    }
                    .multilineTextAlignment(.leading)
                    .fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 0)
                }
                .frame(minHeight: 44)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("\(strip.title). \(strip.line)")
            .accessibilityHint(strip.at == nil ? "Puts it away" : "Shows it on the map")
            .accessibilityAddTraits(.isButton)
            Button {
                Feel.select()
                game.nextStrip()
            } label: {
                Image(systemName: "xmark")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundColor(Atlas.muted)
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel("Dismiss")
        }
    }

    @ViewBuilder private var picture: some View {
        if let art = strip.art {
            GamePicture(art: art, size: 40, frame: .plain)
        } else if let people = strip.people {
            PeoplePortrait(faction: people, size: 40)
                .accessibilityHidden(true)
        }
    }
}
