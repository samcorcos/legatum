import SwiftUI

// Supply (#2556): a coin under the top bar for each revealed strategic resource, with its spare (the web phone's
// supply rail), marked when short or missing; a tap opens that supply's page, the web's supply tip. The session
// works out every word (crates/native/src/supply.rs, from crates/client/src/supply.rs); these views draw them.

// MARK: Snapshot

/// This part of the snapshot (`SupplySnapshot`).
struct SupplySnapshot: Decodable {
    let coins: [SupplyCoin]
    let page: SupplyPageInfo?
}

struct SupplyCoin: Decodable {
    let resource: String
    let name: String
    let spare: Int
    let total: Int
    let alert: Bool
    let spoken: String
}

/// Where a row's Show on map goes: a unit to select, or a place to look at.
struct SupplyShowTarget: Decodable {
    let unit: UInt32?
    let at: HexPos
}

struct SupplyRowInfo: Decodable {
    let label: String
    let count: Int
    let idle: String?
    let targets: [SupplyShowTarget]
}

struct SupplyDepositRow: Decodable {
    let label: String
    let value: String
}

/// A supply's page (`SupplyPage`).
struct SupplyPageInfo: Decodable {
    let resource: String
    let name: String
    let title: String
    /// When missing: who needs it (in red), then who holds the deposits (muted).
    let missing: String?
    let holders: String?
    let nearest: HexPos?
    let shortNote: String?
    let goes: String?
    let rows: [SupplyRowInfo]
    let nothing: String?
    /// When short: what needs it and what supplies it.
    let totals: [Int]?
    /// Left out when short, missing, or nothing supplies or uses it.
    let spare: Int?
    let spareText: String?
    let supplied: String
    let deposits: [SupplyDepositRow]
    let suppliedTotal: Int
    let noDeposit: String?
    let rule: String
}

// MARK: Requests

extension NativeGame {
    func openSupply(_ resource: String) { send(["m": "open_supply", "resource": resource]) }

    /// Close the page and show one of a row's users: select the unit, or look at its place.
    func showSupplyTarget(_ target: SupplyShowTarget) {
        closePage()
        if let unit = target.unit {
            if snapshot?.selected?.id == unit { Feel.select() }
            selectUnit(unit)
        } else {
            Feel.select()
        }
        focus(target.at)
    }
}

/// A resource's painting, bundled with the app (app-dist.sh copies them to `public/terrain/resources`).
enum ResourceArt {
    private static let cache = NSCache<NSString, UIImage>()

    static func image(_ resource: String) -> UIImage? {
        let key = resource as NSString
        if let image = cache.object(forKey: key) { return image }
        guard let file = Bundle.main.url(forResource: "public", withExtension: nil)?
            .appendingPathComponent("terrain/resources/\(resource.lowercased())-64.png"),
            let image = UIImage(contentsOfFile: file.path) else { return nil }
        cache.setObject(image, forKey: key)
        return image
    }
}

/// The painting, or the resource's first letter when the app has none.
private struct ResourceMark: View {
    let resource: String
    let size: CGFloat

    var body: some View {
        if let image = ResourceArt.image(resource) {
            Image(uiImage: image)
                .resizable()
                .interpolation(.high)
                .frame(width: size, height: size)
                .accessibilityHidden(true)
        } else {
            Text(String(resource.prefix(1)))
                .font(Atlas.title(size * 0.6))
                .foregroundColor(Atlas.ink)
                .frame(width: size, height: size)
                .accessibilityHidden(true)
        }
    }
}

// MARK: The coins

/// The supply coins under the top bar, left to right in era order.
struct SupplyRail: View {
    let coins: [SupplyCoin]
    @ObservedObject var game: NativeGame

    var body: some View {
        // Budgeted at 304 pt with all five coins alerted: the alert is a badge on the painting, never added width.
        HStack(spacing: 4) {
            ForEach(coins, id: \.resource) { coin in
                Button { game.openSupply(coin.resource) } label: {
                    HStack(spacing: 2) {
                        ResourceMark(resource: coin.resource, size: 24)
                            .overlay(alignment: .bottomTrailing) {
                                if coin.alert {
                                    Image(systemName: "exclamationmark.triangle.fill")
                                        .font(.system(size: 12, weight: .semibold))
                                        .foregroundColor(Atlas.bad)
                                        .background(Circle().fill(Atlas.paper).padding(-1))
                                        .offset(x: 4, y: 4)
                                }
                            }
                        Text("\(coin.spare)")
                            .font(Atlas.number(14))
                            .foregroundColor(Atlas.ink)
                            .fixedSize()
                    }
                    .padding(.horizontal, 6)
                    .frame(minWidth: 44, minHeight: 44)
                    .contentShape(Rectangle())
                }
                .buttonStyle(RowStyle())
                .plaque(corner: 22, edge: coin.alert ? Atlas.bad : Atlas.ink.opacity(0.85))
                .coversMap()
                .accessibilityLabel(coin.spoken)
                .accessibilityHint("Shows its supply")
            }
            Spacer(minLength: 0)
        }
    }
}

// MARK: The page

/// A supply's page: what is at work, where it goes (a tap on a row shows its units or city, the next one each time),
/// what is short, the spare and what it pays for, and what supplies it. Nothing to decide here: the dock's filled
/// button goes back to the map, or, for a supply you have none of, shows the nearest deposit you could take.
struct SupplyPageView: View {
    let page: SupplyPageInfo
    @ObservedObject var game: NativeGame

    /// Each row's next user to show (the web's Show next on map), kept while the page is away on the map.
    @MainActor private static var next: [String: Int] = [:]

    var body: some View {
        PageFrame(title: page.title, kicker: "\(page.name) supply", onBack: { game.closePage() }) {
            if let missing = page.missing { note(missing, colour: Atlas.bad) }
            if let holders = page.holders { note(holders) }
            if let short = page.shortNote { note(short, colour: Atlas.bad) }
            if let goes = page.goes {
                VStack(alignment: .leading, spacing: 8) {
                    SectionHeading(title: goes)
                    if let nothing = page.nothing {
                        note(nothing)
                    } else {
                        VStack(spacing: 0) {
                            ForEach(Array(page.rows.enumerated()), id: \.offset) { index, row in
                                if index > 0 { RowSeparator() }
                                userRow(row, index: index)
                            }
                        }
                        .rowGroup()
                    }
                }
            }
            // A supply you lack has nothing to sum: the title and the notes above say it all.
            if page.missing == nil {
                if page.totals != nil || page.spare != nil { sums }
                if let text = page.spareText { note(text) }
                VStack(alignment: .leading, spacing: 8) {
                    SectionHeading(title: page.supplied)
                    if let none = page.noDeposit {
                        note(none)
                    } else {
                        VStack(spacing: 0) {
                            ForEach(Array(page.deposits.enumerated()), id: \.offset) { index, row in
                                if index > 0 { RowSeparator() }
                                line(row.label, row.value)
                            }
                            if page.deposits.count >= 2 {
                                RowSeparator()
                                line("Total", "\(page.suppliedTotal)", bold: true)
                            }
                        }
                        .rowGroup()
                    }
                }
            }
            note(page.rule)
        } dock: {
            HStack {
                Spacer(minLength: 0)
                if let nearest = page.nearest {
                    Button {
                        game.closePage()
                        Feel.select()
                        game.focus(nearest)
                    } label: { Text("Show on map").frame(minWidth: 132) }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                        .accessibilityLabel("Show the nearest \(page.name) deposit on the map")
                } else {
                    Button { game.closePage() } label: { Text("Back to the map").frame(minWidth: 132) }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                }
            }
        }
    }

    private func note(_ text: String, colour: Color = Atlas.muted) -> some View {
        Text(text)
            .font(Atlas.body(14))
            .foregroundColor(colour)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func line(_ label: String, _ value: String, bold: Bool = false, colour: Color = Atlas.ink) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(label)
                .font(bold ? Atlas.title(15) : Atlas.body(15))
                .foregroundColor(colour)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 8)
            Text(value).font(Atlas.number(15)).foregroundColor(colour)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .frame(minHeight: 44)
        .accessibilityElement(children: .combine)
    }

    /// The needs and what supplies them when short (nothing is spare then), else the spare.
    private var sums: some View {
        VStack(spacing: 0) {
            if let totals = page.totals, totals.count == 2 {
                line("Needs", "\(totals[0])", colour: Atlas.bad)
                RowSeparator()
                line("Supplies", "\(totals[1])")
            } else if let spare = page.spare {
                line("Spare", "\(spare)", bold: true)
            }
        }
        .rowGroup()
    }

    @ViewBuilder
    private func userRow(_ row: SupplyRowInfo, index: Int) -> some View {
        let label = HStack(alignment: .firstTextBaseline, spacing: 8) {
            (Text(row.label).foregroundColor(Atlas.ink)
                + Text(row.idle ?? "").foregroundColor(Atlas.bad))
                .font(Atlas.body(15))
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 8)
            Text("\(row.count)").font(Atlas.number(15)).foregroundColor(Atlas.ink)
            if !row.targets.isEmpty {
                // It leaves the page for the map.
                Image(systemName: "mappin")
                    .font(Atlas.body(12))
                    .foregroundColor(Atlas.muted)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
        .contentShape(Rectangle())
        if row.targets.isEmpty {
            label.accessibilityElement(children: .combine)
        } else {
            Button {
                let key = "\(page.resource) \(row.label)"
                let at = Self.next[key, default: 0]
                Self.next[key] = at + 1
                game.showSupplyTarget(row.targets[at % row.targets.count])
            } label: { label }
                .buttonStyle(RowStyle())
                .accessibilityHint(row.targets.count > 1
                    ? "Shows the next one on the map, \(row.targets.count) in all" : "Shows it on the map")
        }
    }
}
