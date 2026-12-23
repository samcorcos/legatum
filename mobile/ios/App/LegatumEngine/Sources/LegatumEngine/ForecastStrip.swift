import SwiftUI

// The forecast strip (app/src/mobile/trays/ForecastStrip.tsx): the previewed move or attack, with both sides of the
// fight. Every number and sentence is the session's (crates/client/src/fight.rs); "Why?" opens the page behind them
// (NativeForecastWhy.swift).

/// The previewed move or attack: when it arrives, what may stop it, and for an attack how the fight goes. Its
/// button (or a second tap on the same tile) gives the order.
struct ForecastStrip: View {
    let preview: Preview
    let game: NativeGame

    private var forecast: Forecast? { preview.forecast }

    /// A charge that arrives on a later turn says when in the forecast's own line.
    private var when: String? {
        if forecast?.mark == .later { return nil }
        let again = preview.attack ? "tap the target again" : "tap the tile again"
        if preview.ranged == true { return "Fires this turn · \(again)" }
        if preview.turns <= 1 {
            return "\(preview.attack ? "Attacks" : "Arrives") this turn · \(again)"
        }
        return "\(preview.attack ? "Reaches it in" : "Takes") \(preview.turns) turns · \(again)"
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
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .center, spacing: 6) {
                if let forecast {
                    ForecastHeadline(forecast: forecast)
                } else {
                    Text(preview.ranged == true ? "Ranged Attack" : preview.attack ? "Attack" : "Move here")
                        .font(Atlas.title(22))
                        .foregroundColor(Atlas.ink)
                }
                Spacer(minLength: 0)
                CloseButton { game.deselect() }
            }
            VStack(alignment: .leading, spacing: 8) {
                if let forecast {
                    ForecastSides(forecast: forecast)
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
                HStack(alignment: .center, spacing: 8) {
                    if let forecast, forecast.hasWhy {
                        ForecastWhyButton(forecast: forecast)
                    }
                    Spacer(minLength: 0)
                    Button {
                        game.confirm()
                    } label: {
                        Text(verb).frame(minWidth: 116)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                    .advisorRing(game.ringed == "confirm")
                }
            }
            .padding(.trailing, 10)
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .padding(.bottom, 12)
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
                ForecastSideView(side: you, picture: forecast.youPicture, whose: "Your")
                ForecastSideView(side: them, picture: forecast.themPicture, whose: "Their")
            }
        }
    }
}

/// One side: its picture and name, a city's Walls bar, then its health, each with the expected loss.
private struct ForecastSideView: View {
    let side: ForecastSide
    let picture: PictureInfo?
    let whose: String

    private var spoken: String {
        var words = "\(whose) \(side.name)"
        if let walls = side.walls { words += ", \(walls.name) \(walls.hp) to \(walls.after)" }
        words += ", health \(side.hp) to \(side.lost ? "lost" : String(side.after))"
        return words
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                GamePicture(picture, size: 36)
                Text(side.name)
                    .font(Atlas.title(15))
                    .foregroundColor(Atlas.ink)
                    .lineLimit(2)
                    .minimumScaleFactor(0.85)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if let walls = side.walls {
                bar(walls.name, walls.hp, walls.after, walls.max, lost: false, stone: true)
            }
            bar(side.walls == nil ? nil : "Health", side.hp, side.after, side.max, lost: side.lost, stone: false)
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(spoken)
    }

    private func bar(_ name: String?, _ hp: Int, _ after: Int, _ max: Int, lost: Bool, stone: Bool) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            if let name {
                Text(name)
                    .font(Atlas.body(12))
                    .foregroundColor(Atlas.muted)
            }
            LossBar(hp: hp, after: lost ? 0 : after, max: max, stone: stone)
            HStack(spacing: 6) {
                Text(lost ? "\(hp) → lost" : "\(hp) → \(after)")
                    .foregroundColor(Atlas.ink)
                if !lost, after < hp {
                    Text("−\(hp - after)")
                        .foregroundColor(Atlas.bad)
                }
            }
            .font(Atlas.number(13))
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
        .frame(height: 8)
    }
}
