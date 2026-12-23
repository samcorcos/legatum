import SwiftUI

// The rows of the production and research pickers, on the city page and in the tray over the map: each with its painting
// and its cost, as the web phone's build rows and research cards (app/src/mobile/pages/CityPage.tsx,
// pages/research/ResearchPage.tsx).

/// What a row draws beside its name (`RowArt` in crates/native/src/art.rs).
struct PickerRowArt: Decodable {
    let picture: PictureInfo
    /// None for a project, which runs until changed.
    let price: PriceInfo?
    /// A technology's headline: "Unlocks Granary".
    let line: String?
}

/// The rows of a picker (production or research): what can be chosen first, with its turns, then what cannot yet,
/// greyed with the reason. A tap chooses. A wonder or an improvement says which tile it goes on, and a menu under it
/// builds it on another.
struct PickerList: View {
    let picker: PickerSnapshot
    let game: NativeGame

    private static let picture: CGFloat = 40

    /// The row's right-hand figure: its turns, nothing for a project (it runs until changed), "—" when unknown.
    private func turns(_ row: PickerRow) -> String {
        if row.isProject { return "" }
        return count(row.turns)
    }

    private func count(_ turns: Int?) -> String {
        guard let n = turns else { return "—" }
        return n == 1 ? "1 turn" : "\(n) turns"
    }

    /// The other tiles of a row's build, in a menu: choosing one builds it there.
    private func otherTiles(_ row: PickerRow) -> some View {
        Menu {
            Section("Build it on another tile") {
                ForEach(Array(row.sites.dropFirst().enumerated()), id: \.offset) { _, site in
                    Button("\(site.place)\n\(site.note) · \(count(site.turns))") { game.choose(site.item, in: picker) }
                }
            }
        } label: {
            HStack(spacing: 6) {
                Text("Another tile")
                    .font(Atlas.body(14))
                Image(systemName: "chevron.down")
                    .font(.system(size: 12, weight: .semibold))
            }
            .foregroundColor(Atlas.ink)
            // Under the row's words, clear of its painting.
            .padding(.leading, 12 + Self.picture + 10)
            .padding(.trailing, 12)
            .frame(minHeight: 44)
            .contentShape(Rectangle())
        }
        .accessibilityLabel("Build \(row.name) on another tile")
    }

    private func rowArt(_ index: Int) -> PickerRowArt? {
        guard let all = picker.art, all.indices.contains(index) else { return nil }
        return all[index]
    }

    /// "Building now · 3 turns", under the name of the row chosen now.
    private func now(_ row: PickerRow) -> some View {
        let now = picker.isResearch ? "Researching now" : "Building now"
        let left = turns(row)
        return Label(left.isEmpty ? now : "\(now) · \(left)", systemImage: "checkmark")
            .font(Atlas.body(13))
            .foregroundColor(Atlas.good)
    }

    /// The cost with its yield's icon, then a technology's headline.
    @ViewBuilder private func cost(_ art: PickerRowArt?) -> some View {
        if let price = art?.price {
            HStack(alignment: .top, spacing: 3) {
                GameIcon(name: price.icon, size: 14)
                    .foregroundColor(Atlas.yield(price.unit))
                Text(art?.line.map { "\(price.amount) · \($0)" } ?? "\(price.amount)")
                    .font(Atlas.body(12))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityLabel(["\(price.amount) \(price.unit.capitalized)", art?.line].compactMap { $0 }.joined(separator: ", "))
            }
        }
    }

    private func words(_ row: PickerRow, art: PickerRowArt?, current: Bool) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(row.name)
                .font(Atlas.body(16))
                .foregroundColor(row.blocked == nil ? Atlas.ink : Atlas.muted)
            if current { now(row) }
            // A build that can't start says only why; a later technology also says what it is for.
            if row.blocked == nil || picker.isResearch { cost(art) }
            if let reason = row.blocked {
                Text(reason)
                    .font(Atlas.body(12))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            } else if let site = row.sites.first {
                Text("On \(site.place)\n\(site.note)")
                    .font(Atlas.body(12))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    var body: some View {
        LazyVStack(alignment: .leading, spacing: 0) {
            ForEach(Array(picker.rows.enumerated()), id: \.offset) { index, row in
                let current = index == picker.current
                let art = rowArt(index)
                if index > 0 { RowSeparator() }
                Button {
                    game.choose(row, in: picker)
                } label: {
                    HStack(alignment: .center, spacing: 10) {
                        GamePicture(art?.picture, size: Self.picture, frame: picker.isResearch ? .plain : .round,
                                    dimmed: row.blocked != nil)
                        words(row, art: art, current: current)
                        Spacer(minLength: 0)
                        if row.blocked == nil, !current {
                            Text(turns(row))
                                .font(Atlas.number(14))
                                .foregroundColor(Atlas.muted)
                                .fixedSize()
                        }
                    }
                    .padding(.vertical, 8)
                    .padding(.horizontal, 12)
                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(RowStyle())
                // Inside the row's own edge: the group clips anything outside it.
                .overlay(game.advisedRow == index ? RoundedRectangle(cornerRadius: 10).stroke(Atlas.gilt, lineWidth: 3).padding(3)
                    .allowsHitTesting(false).accessibilityHidden(true) : nil)
                .disabled(row.blocked != nil)
                .id(index)
                if row.blocked == nil, row.sites.count > 1 { otherTiles(row) }
            }
        }
    }
}
