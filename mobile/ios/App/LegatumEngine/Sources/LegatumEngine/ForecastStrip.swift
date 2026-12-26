import SwiftUI

// The forecast strip (app/src/mobile/trays/ForecastStrip.tsx): the previewed move or attack, with both sides of the
// fight. Every number and sentence is the session's (crates/client/src/fight.rs); "Why?" opens the page behind them
// (NativeForecastWhy.swift).

/// The previewed move or attack: when it arrives, what may stop it, and for an attack how the fight goes. Its
/// button (or a second tap on the same tile) gives the order.
struct ForecastStrip: View {
    let preview: Preview
    @ObservedObject var game: NativeGame

    private var forecast: Forecast? { preview.forecast }

    /// When a move arrives. An attack this turn needs no line, and one that arrives later says when in the forecast's own.
    private var when: String? {
        if preview.attack || preview.ranged == true { return nil }
        return preview.turns <= 1 ? "Arrives this turn · tap the tile again" : "Takes \(preview.turns) turns · tap the tile again"
    }

    private var verb: String {
        forecast?.verb ?? (preview.ranged == true ? "Ranged Attack" : preview.attack ? "Attack" : "Move")
    }

    /// The one warning the strip carries: what may stop the route comes before what the fight costs.
    private var warning: String? {
        if let risk = preview.riskText, preview.riskCalm != true { return risk }
        return forecast?.warn
    }

    var body: some View {
        // The strip stays low, so that the fight it is about can be seen above it: at most 180 pt with one-line words.
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .center, spacing: 6) {
                Group {
                    if let forecast {
                        ForecastHeadline(forecast: forecast)
                    } else {
                        Text(preview.ranged == true ? "Ranged Attack" : preview.attack ? "Attack" : "Move here")
                            .font(Atlas.title(22))
                            .foregroundColor(Atlas.ink)
                    }
                }
                .padding(.vertical, 4)
                Spacer(minLength: 0)
                CloseButton { game.deselect() }
            }
            VStack(alignment: .leading, spacing: 6) {
                if let forecast {
                    ForecastSides(forecast: forecast)
                }
                if preview.working == true {
                    Text("Working out the fight…")
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.muted)
                }
                if let when {
                    Text(when)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.muted)
                }
                if let calm = preview.riskText, preview.riskCalm == true {
                    Text(calm)
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
                if let warning {
                    ForecastWarning(text: warning)
                }
                // The strip hides the map tools and their key, so it carries the Settle key while Settle is on.
                if let lens = game.snapshot?.lens, lens.settle {
                    SettleTrayKey(lens: lens)
                }
                HStack(alignment: .center, spacing: 8) {
                    if let forecast, forecast.hasWhy {
                        ForecastWhyButton(forecast: forecast)
                    }
                    Spacer(minLength: 8)
                    Button {
                        game.confirm(preview)
                    } label: {
                        Text(verb).frame(minWidth: 116)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                    .disabled(preview.working == true)
                    .layoutPriority(1)
                    .advisorRing(game.ringed == "confirm")
                }
            }
            .padding(.trailing, 10)
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .padding(.top, 6)
        .padding(.bottom, 10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque()
    }
}

/// How a fight goes, as the Declare War page shows it: the outcome, both sides, the warning and "Why?".
struct ForecastRows: View {
    let forecast: Forecast

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForecastHeadline(forecast: forecast)
            ForecastSides(forecast: forecast)
            if let warn = forecast.warn {
                ForecastWarning(text: warn)
            }
            if forecast.hasWhy {
                ForecastWhyButton(forecast: forecast)
            }
        }
    }
}

/// What happens, in words, coloured by its own claim and marked so that the colour is never alone.
struct ForecastHeadline: View {
    let forecast: Forecast

    var body: some View {
        HStack(alignment: .center, spacing: 6) {
            if forecast.mark == .win {
                GameIcon(name: "ui-check", size: 18)
            } else if forecast.mark == .loss {
                GameIcon(name: "ui-alert", size: 18)
            }
            Text(forecast.title)
                .font(Atlas.title(19))
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityAddTraits(.isHeader)
        }
        .foregroundColor(forecast.tone.colour)
    }
}

private struct ForecastWarning: View {
    let text: String

    var body: some View {
        Text(text)
            .font(Atlas.body(14))
            .foregroundColor(Atlas.bad)
            .fixedSize(horizontal: false, vertical: true)
    }
}

/// The line under the headline, and both sides: yours on the left, theirs on the right.
private struct ForecastSides: View {
    let forecast: Forecast

    var body: some View {
        if let line = forecast.line {
            Text(line)
                .font(Atlas.body(14))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
        }
        if let you = forecast.you, let them = forecast.them {
            HStack(alignment: .top, spacing: 14) {
                ForecastSideView(side: you, picture: forecast.youPicture, yours: true)
                ForecastSideView(side: them, picture: forecast.themPicture, yours: false)
            }
        }
    }
}

/// "150 → 100", "37 → lost", or "150" alone for a figure the attack leaves as it is.
func forecastFigures(_ hp: Int, _ after: Int?) -> String {
    guard let after else { return "\(hp) → lost" }
    return hp == after ? "\(hp)" : "\(hp) → \(after)"
}

/// The same, as VoiceOver says it: "health 100 to 63, loses 37", "health 37, destroyed", "health 150".
func forecastSpoken(_ name: String, _ hp: Int, _ after: Int?) -> String {
    guard let after else { return "\(name) \(hp), destroyed" }
    return hp == after ? "\(name) \(hp)" : "\(name) \(hp) to \(after), loses \(hp - after)"
}

/// One side: whose it is and its name, a unit's picture, a city's Walls bar, then its health, each with the expected
/// loss. A city has no picture: its name takes the room.
private struct ForecastSideView: View {
    let side: ForecastSide
    let picture: PictureInfo?
    let yours: Bool

    private var spoken: String {
        var words = "\(yours ? "Your" : "Their") \(side.name)"
        if let walls = side.walls {
            words += walls.hp == walls.after ? ", \(walls.name) \(walls.hp) health" : ", \(walls.name) \(walls.hp) to \(walls.after) health"
        }
        return words + ", " + forecastSpoken("health", side.hp, side.lost ? nil : side.after)
    }

    private var whose: some View {
        Text(yours ? "Yours" : "Theirs")
            .font(Atlas.body(12))
            .foregroundColor(Atlas.muted)
            .fixedSize()
    }

    /// A name never breaks inside a word: one word stays on one line and shrinks a little if it must.
    private var name: some View {
        Text(side.name)
            .font(Atlas.title(15))
            .foregroundColor(Atlas.ink)
            .lineLimit(side.name.contains(" ") ? 2 : 1)
            .minimumScaleFactor(0.8)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            if picture?.art == nil {
                HStack(alignment: .firstTextBaseline, spacing: 4) {
                    whose
                    name
                }
            } else {
                HStack(spacing: 8) {
                    GamePicture(picture, size: 28)
                    VStack(alignment: .leading, spacing: 0) {
                        whose
                        name
                    }
                }
            }
            if let walls = side.walls {
                bar("ui-siege", walls.hp, walls.after, walls.max, lost: false, stone: true)
            }
            bar("mark-heal", side.hp, side.after, side.max, lost: side.lost, stone: false)
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(spoken)
    }

    private func bar(_ icon: String, _ hp: Int, _ after: Int, _ max: Int, lost: Bool, stone: Bool) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            LossBar(hp: hp, after: lost ? 0 : after, max: max, stone: stone)
            HStack(spacing: 5) {
                GameIcon(name: icon, size: 13)
                    .foregroundColor(Atlas.muted)
                Text(forecastFigures(hp, lost ? nil : after))
                    .foregroundColor(Atlas.ink)
                if !lost, after < hp {
                    Text("−\(hp - after)")
                        .foregroundColor(Atlas.bad)
                }
            }
            .font(Atlas.number(13))
            .lineLimit(1)
            .minimumScaleFactor(0.93)
        }
    }
}

/// What is left of a bar, then what the attack takes from it.
private struct LossBar: View {
    let hp: Int
    let after: Int
    let max: Int
    let stone: Bool

    private func share(_ value: Int) -> CGFloat {
        CGFloat(Swift.min(1, Double(Swift.max(0, value)) / Double(Swift.max(1, max))))
    }

    var body: some View {
        GeometryReader { geo in
            HStack(spacing: 0) {
                Rectangle()
                    .fill(stone ? Atlas.stone : Atlas.health(Double(share(after))))
                    .frame(width: geo.size.width * share(after))
                Rectangle()
                    .fill(Atlas.bad.opacity(0.45))
                    .frame(width: geo.size.width * share(hp - Swift.max(0, after)))
                Spacer(minLength: 0)
            }
            .background(Atlas.rule.opacity(0.4))
            .clipShape(Capsule())
        }
        .frame(height: 6)
    }
}
