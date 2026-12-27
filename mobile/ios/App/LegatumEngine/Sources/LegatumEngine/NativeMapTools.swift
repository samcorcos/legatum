import LegatumEngineC
import SwiftUI
import UIKit

// The map tools (docs/design/phone-native/02-spec.md §5 "Map tools", the web's `app/src/mobile/shell/MapTools.tsx`):
// two medallions on the right edge above the turn button, the Lens on top and the world map at the foot. The Lens
// opens a short sheet in the foot's place (Default or Settle; the web's `LensSwitcher` on a phone), and the Settle
// lens keeps its key on a slip above the medallions. The world map is a sheet the width of the screen over the
// dimmed map; a tap moves the map there and puts the sheet away. The tools hide while a surface is at the foot
// (`Foot.hasSurface`); every foot surface that leaves the Settle washes on screen then carries the Settle key's line
// (`SettleTrayKey`, while aiming an aircraft hides the sites instead). The lens and its sites are the session's (crates/native/src/lens.rs); the world map is drawn
// by the renderer (crates/render/src/minimap.rs, crates/native/src/worldmap.rs).

/// The map tool sheet open over the map.
enum MapTool {
    case lens
    case world
}

/// The lens part of the snapshot (`LensSnapshot` in crates/native/src/lens.rs).
struct LensSnapshot: Decodable, Equatable {
    /// "default", "settle" or "air": the lens on the map now.
    let lens: String
    let hasFighters: Bool
    let hasAirCoverage: Bool
    /// Settle: the top three sites, best first.
    let best: [SettleBest]
    /// Settle: scored for a stand-in Settler at the capital (no founder on the map).
    let fromCapital: Bool
    /// Settle: the founder's name, when scored for one.
    let founder: String?
    /// Rome: the gilt ring's key, or why no ring shows.
    let coloniaKey: String?
    /// Rome: a site that founds the Colonia Victrix is known, so only such sites are ever ranked.
    let coloniaKnown: Bool

    var settle: Bool { lens == "settle" }
}

struct SettleBest: Decodable, Equatable {
    let rank: Int
    let pos: HexPos
    let colonia: Bool
}

/// The world map's alarms and your capital (`WorldSnapshot` in crates/native/src/worldmap.rs).
struct WorldSnapshot: Decodable, Equatable {
    let alarms: [WorldAlarm]
    let capital: WorldPlace?

    /// The World map button's VoiceOver value: "1 city under attack, army closing on 2 cities".
    var alarmValue: String? {
        let attack = alarms.filter(\.attack).count
        let closing = alarms.count - attack
        let cities = { (n: Int) in n == 1 ? "1 city" : "\(n) cities" }
        var parts: [String] = []
        if attack > 0 { parts.append("\(cities(attack)) under attack") }
        if closing > 0 { parts.append("\(attack > 0 ? "army" : "Army") closing on \(cities(closing))") }
        return parts.isEmpty ? nil : parts.joined(separator: ", ")
    }
}

/// The world map's ring colours (`ATTACK` and `APPROACH` in crates/render/src/minimap.rs).
enum AlarmInk {
    static let attack = Color(red: 0xC1 / 255, green: 0x27 / 255, blue: 0x1B / 255)
    static let approach = Color(red: 0xB8 / 255, green: 0x65 / 255, blue: 0x1D / 255)
}

struct WorldAlarm: Decodable, Equatable {
    let name: String
    let pos: HexPos
    let attack: Bool
}

struct WorldPlace: Decodable, Equatable {
    let name: String
    let pos: HexPos
}

/// A site band's swatch (`SITE_BANDS`, the `--settle-*` tokens over the panel).
struct SettleBand {
    let name: String
    let colour: Color
    let alpha: Double
}

/// The site bands from paler to deeper green.
let settleBands: [SettleBand] = [
    SettleBand(name: "Poor", colour: Color(red: 0x17 / 255, green: 0xA0 / 255, blue: 0x5E / 255), alpha: 0.26),
    SettleBand(name: "Fair", colour: Color(red: 0x0E / 255, green: 0x8A / 255, blue: 0x4C / 255), alpha: 0.50),
    SettleBand(name: "Good", colour: Color(red: 0x09 / 255, green: 0x72 / 255, blue: 0x38 / 255), alpha: 0.66),
    SettleBand(name: "Great", colour: Color(red: 0x06 / 255, green: 0x55 / 255, blue: 0x2C / 255), alpha: 0.77),
    SettleBand(name: "Exceptional", colour: Color(red: 0x03 / 255, green: 0x38 / 255, blue: 0x20 / 255), alpha: 0.84),
]

/// The foot of the game screen with the map tools: the medallions above the turn button (or the open Lens sheet in
/// the foot's place). `foot` is the game's own foot (`Foot`).
struct MapToolsFoot<FootView: View>: View {
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame
    @Binding var tool: MapTool?
    @ViewBuilder let foot: () -> FootView
    @Environment(\.accessibilityReduceMotion) var reduceMotion

    /// Nothing else is at the foot (the goal strip stays under the tools), and the game goes on.
    private var free: Bool { !Foot.hasSurface(snapshot) && !snapshot.finished }

    var body: some View {
        VStack(alignment: .trailing, spacing: 8) {
            if free, tool == .lens, let lens = snapshot.lens {
                LensSheet(lens: lens, game: game) { tool = nil }
                    .coversMap(foot: true)
                    .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
            } else {
                if free, tool == nil {
                    MapToolsColumn(lens: snapshot.lens, world: snapshot.world, game: game, tool: $tool)
                        .transition(.opacity)
                }
                foot()
                    .coversMap(foot: true)
            }
        }
        .animation(.easeOut(duration: 0.18), value: tool)
        // The Lens sheet goes with the selection that hides the tools (a tap on the map), as the web's goes on a tap
        // outside it.
        .onChange(of: free) { stillFree in
            if !stillFree, tool == .lens { tool = nil }
        }
    }
}

/// The medallions: the Lens (marked while a lens other than Default is on) and the world map, with the Settle key
/// above them while Settle is on.
struct MapToolsColumn: View {
    let lens: LensSnapshot?
    let world: WorldSnapshot?
    let game: NativeGame
    @Binding var tool: MapTool?

    /// Red while a city is under attack, else amber for an army closing.
    private var alarmInk: Color? {
        guard let alarms = world?.alarms, !alarms.isEmpty else { return nil }
        return alarms.contains(where: \.attack) ? AlarmInk.attack : AlarmInk.approach
    }

    private func medallion(_ symbol: String, label: String, value: String? = nil, marked: Bool = false,
                           alarm: Color? = nil, open: MapTool) -> some View {
        Button {
            guard !game.isSettling else { return }
            Feel.select()
            tool = open
        } label: {
            Image(systemName: symbol)
                .font(.system(size: 19, weight: .semibold))
                .foregroundColor(Atlas.ink)
                .frame(width: 44, height: 44)
                .plaque(corner: 22)
                // The engraved double ring.
                .overlay(Circle().inset(by: 2).stroke(Atlas.rule, lineWidth: 1))
                .overlay(alignment: .topTrailing) {
                    if let alarm {
                        // A city of yours under attack or with an army closing: the dot wears its ring's colour.
                        Circle().fill(alarm).frame(width: 12, height: 12)
                            .overlay(Circle().stroke(Atlas.vellum, lineWidth: 1.5))
                    } else if marked {
                        Circle().fill(Atlas.accent).frame(width: 10, height: 10)
                            .overlay(Circle().stroke(Atlas.vellum, lineWidth: 1.5))
                    }
                }
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
        .accessibilityValue(value ?? "")
    }

    var body: some View {
        VStack(alignment: .trailing, spacing: 8) {
            if lens?.settle == true {
                // It spans a phone; the medallions alone leave the middle of the map, where fights play, clear.
                SettleKey()
                    .coversMap(foot: true)
            }
            medallion("square.3.layers.3d", label: "Lens", value: lens.map { $0.settle ? "Settle" : "Default" },
                      marked: lens?.settle == true, open: .lens)
            medallion("map", label: "World map", value: world?.alarmValue, alarm: alarmInk,
                      open: .world)
        }
        .padding(.trailing, 2)
    }
}

/// The Settle lens's key (the web phone's persistent legend): the bands from poor to exceptional sites.
struct SettleKey: View {
    var body: some View {
        SettleScale()
            .padding(.horizontal, 10)
            .padding(.vertical, 8)
            .plaque(corner: 12)
    }
}

/// The Settle key's line inside a foot surface (unit tray, campaign card, campaign offer, promotion chooser, forecast
/// strip and look cards) while the lens is on, since those surfaces hide the map tools and their key.
struct SettleTrayKey: View {
    let lens: LensSnapshot

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text("Darker green is better. Ringed: top three.")
            if let key = lens.coloniaKey {
                Text(key)
            }
        }
        .font(Atlas.body(13))
        .foregroundColor(Atlas.muted)
        .fixedSize(horizontal: false, vertical: true)
    }
}

/// The five bands, each a swatch over its name.
struct SettleScale: View {
    /// Measured row width: below 360 pt five equal columns squeeze "Exceptional" (~68 pt with Bold Text) below 12 pt,
    /// so we give "Exceptional" its intrinsic width and let the four shorter bands share the rest.
    @State private var width: CGFloat = 0

    var body: some View {
        let tight = width < 360
        HStack(alignment: .top, spacing: 4) {
            ForEach(settleBands, id: \.name) { band in
                let wide = tight && band.name == "Exceptional"
                VStack(alignment: .leading, spacing: 2) {
                    Rectangle()
                        .fill(Atlas.vellum)
                        .overlay(Rectangle().fill(band.colour.opacity(band.alpha)))
                        .frame(height: 10)
                    Text(band.name)
                        .font(Atlas.body(12))
                        .foregroundColor(Atlas.ink)
                        .lineLimit(1)
                        .fixedSize()
                }
                .fixedSize(horizontal: wide, vertical: false)
                .layoutPriority(wide ? 1 : 0)
            }
        }
        .background(GeometryReader { proxy in
            Color.clear
                .onAppear { width = proxy.size.width }
                .onChange(of: proxy.size.width) { width = $0 }
        })
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Site quality, from poor to exceptional")
    }
}

/// The Lens sheet: the lenses as radio rows (the chosen one checked), and under Settle its key and the top three
/// sites, each a button that moves the map there.
struct LensSheet: View {
    let lens: LensSnapshot
    let game: NativeGame
    let close: () -> Void

    private func row(_ id: String, _ name: String) -> some View {
        let chosen = lens.lens == id
        return Button {
            Feel.select()
            if !chosen { game.setLens(id) }
            // Settle grows the sheet to its key and top three; Default is done.
            if id == "default" { close() }
        } label: {
            HStack {
                Text(name)
                    .font(Atlas.body(16))
                    .foregroundColor(Atlas.ink)
                Spacer(minLength: 8)
                if chosen {
                    Image(systemName: "checkmark")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundColor(Atlas.accent)
                }
            }
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }

    /// `LensSwitcher`'s words for the top three. The sheet opens only with no unit in hand, so it is "your", not "this".
    private var topKey: String {
        if lens.fromCapital { return "Top three from your capital, marked on the map:" }
        return "Top three for your \(lens.founder ?? "Settler"), marked on the map:"
    }

    /// The map badge's words (`drawLens`).
    private func label(_ site: SettleBest) -> String {
        if site.rank == 1 { return site.colonia ? "Best Colonia site" : "Best spot" }
        return "#\(site.rank)"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .firstTextBaseline) {
                Text("Map lens")
                    .font(Atlas.title(22))
                    .foregroundColor(Atlas.ink)
                    .accessibilityAddTraits(.isHeader)
                Spacer()
                CloseButton(label: "Close map options") {
                    Feel.select()
                    close()
                }
            }
            VStack(spacing: 0) {
                row("default", "Default")
                RowSeparator()
                row("settle", "Settle")
                if lens.hasFighters || lens.lens == "air" {
                    RowSeparator()
                    row("air", "Air superiority")
                }
            }
            .rowGroup()
            .padding(.trailing, 10)
            if lens.lens == "air" {
                note(lens.hasAirCoverage
                    ? "Blue shows your Fighter coverage. Deeper blue means more Fighters in reach. Each can fight once."
                    : "No Fighter coverage this turn. A Fighter on Air Superiority covers tiles in its strike range.")
            }
            if lens.settle {
                SettleScale()
                    .padding(.trailing, 10)
                if lens.best.isEmpty {
                    // Known Colonia sites are already ringed: the way on is to walk toward one, not to explore.
                    note(lens.coloniaKnown
                        ? "No safe Colonia site within reach. Move closer to a gold ring, or clear nearby threats."
                        : "No safe spot within reach. Explore more or clear nearby threats.")
                } else {
                    note(topKey)
                    VStack(spacing: 0) {
                        ForEach(Array(lens.best.enumerated()), id: \.element.rank) { i, site in
                            if i > 0 { RowSeparator() }
                            Button {
                                Feel.select()
                                close()
                                game.focus(site.pos)
                            } label: {
                                HStack {
                                    Text(label(site))
                                        .font(Atlas.body(16))
                                        .foregroundColor(Atlas.ink)
                                    Spacer(minLength: 8)
                                    Image(systemName: "chevron.right")
                                        .font(.system(size: 12, weight: .semibold))
                                        .foregroundColor(Atlas.muted)
                                        .accessibilityHidden(true)
                                }
                                .padding(.horizontal, 12)
                                .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(RowStyle())
                            .accessibilityLabel(site.rank == 1 ? label(site) : "Recommended site \(site.rank)")
                            .accessibilityHint("Moves the map there")
                        }
                    }
                    .rowGroup()
                    .padding(.trailing, 10)
                }
                if lens.fromCapital {
                    note("Travel is counted from your capital. Train a Settler to count from where it is.")
                }
                // A Roman veteran ready to found, though none is in hand: the gilt ring's key.
                if let key = lens.coloniaKey {
                    note(key)
                }
            }
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .padding(.top, 6)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque()
        .accessibilityElement(children: .contain)
    }

    private func note(_ text: String) -> some View {
        Text(text)
            .font(Atlas.body(13))
            .foregroundColor(Atlas.muted)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.trailing, 10)
    }
}

/// The world map over the dimmed map: the renderer's drawing of what you know, edge to edge, and its key. A tap moves
/// the map there and puts the sheet away; a drag pans the map under the finger and puts it away a moment after.
struct WorldMapLayer: View {
    @ObservedObject var game: NativeGame
    @Binding var tool: MapTool?
    @State var image: CGImage? = nil
    /// The box the image was drawn into, in points.
    @State var drawn: CGSize = .zero
    /// The finger moved: the map follows it, and the sheet goes a moment after it lifts.
    @State var dragged = false
    @State var leaving = false
    @Environment(\.displayScale) var displayScale

    private func close() {
        tool = nil
    }

    private func load(_ box: CGSize) {
        guard box != drawn, box.width > 0, box.height > 0 else { return }
        drawn = box
        redraw()
    }

    /// Draw the world map again into the box it has (a new turn, or the map's view moved under it).
    private func redraw() {
        guard drawn.width > 0, drawn.height > 0 else { return }
        game.worldMap(box: drawn, scale: displayScale) { image = $0 }
    }

    /// Move the map to a place and put the sheet away (the VoiceOver actions).
    private func go(_ pos: HexPos) {
        game.focus(pos)
        close()
    }

    /// The VoiceOver actions: your cities under attack or with an army closing, then your capital.
    private var places: [(String, HexPos)] {
        guard let world = game.snapshot?.world else { return [] }
        var out = world.alarms.map { a in
            ("Go to \(a.name), \(a.attack ? "under attack" : "army closing")", a.pos)
        }
        if let capital = world.capital { out.append(("Go to \(capital.name)", capital.pos)) }
        return out
    }

    private func withActions<V: View>(_ view: V) -> AnyView {
        places.reduce(AnyView(view)) { v, place in
            AnyView(v.accessibilityAction(named: Text(place.0)) { go(place.1) })
        }
    }

    var body: some View {
        GeometryReader { geo in
            let box = CGSize(width: geo.size.width, height: max(160, geo.size.height - 260))
            ZStack(alignment: .bottom) {
                Color.black.opacity(0.28)
                    .ignoresSafeArea()
                    .onTapGesture { close() }
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 8) {
                    HStack(alignment: .firstTextBaseline, spacing: 8) {
                        Text("World map")
                            .font(Atlas.title(22))
                            .foregroundColor(Atlas.ink)
                            .accessibilityAddTraits(.isHeader)
                        Text("Tap to go there")
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.muted)
                        Spacer(minLength: 0)
                        CloseButton {
                            Feel.select()
                            close()
                        }
                    }
                    .padding(.leading, 14)
                    .padding(.trailing, 4)
                    worldImage(box)
                        .frame(maxWidth: .infinity)
                    WorldMapKey(alarms: game.snapshot?.world?.alarms ?? [])
                        .padding(.horizontal, 14)
                        .padding(.bottom, 12)
                }
                .background(Atlas.paper.ignoresSafeArea(edges: .bottom))
                .overlay(Rectangle().fill(Atlas.rule).frame(height: 1), alignment: .top)
                .accessibilityElement(children: .contain)
                .accessibilityAddTraits(.isModal)
            }
            .onAppear { load(box) }
            .onChange(of: box) { load($0) }
            .onChange(of: game.snapshot?.turn) { _ in redraw() }
        }
    }

    @ViewBuilder private func worldImage(_ box: CGSize) -> some View {
        if let image {
            let size = CGSize(width: CGFloat(image.width) / displayScale, height: CGFloat(image.height) / displayScale)
            withActions(Image(decorative: image, scale: displayScale)
                .resizable()
                .frame(width: size.width, height: size.height)
                .contentShape(Rectangle())
                .gesture(
                    DragGesture(minimumDistance: 0)
                        .onChanged { drag in
                            guard !leaving else { return }
                            if hypot(drag.translation.width, drag.translation.height) > 3 { dragged = true }
                            if dragged {
                                game.worldMapGo(box: drawn, at: drag.location, animate: false)
                            }
                        }
                        .onEnded { drag in
                            guard !leaving else { return }
                            leaving = true
                            game.worldMapGo(box: drawn, at: drag.location, animate: !dragged)
                            // The view frame follows the drag before the sheet goes.
                            if dragged { redraw() }
                            Feel.select()
                            DispatchQueue.main.asyncAfter(deadline: .now() + (dragged ? 0.4 : 0)) { close() }
                        }
                )
                .accessibilityElement()
                .accessibilityLabel("Map of the known world. Tap to move the map there.")
                .accessibilityAddTraits(.isImage))
        } else {
            ProgressView()
                .frame(width: box.width, height: min(box.height, 160))
        }
    }
}

/// The key to the world map's marks (the web's `MinimapLegend`), the alarm rings only while one is drawn.
struct WorldMapKey: View {
    let alarms: [WorldAlarm]
    private var attack: Bool { alarms.contains(where: \.attack) }
    private var approach: Bool { alarms.contains { !$0.attack } }
    private let dark = Color(red: 0x2B / 255, green: 0x24 / 255, blue: 0x19 / 255)
    private let light = Color(red: 0xFF / 255, green: 0xFA / 255, blue: 0xF0 / 255)

    /// The dark line round an alarm ring, as on the map: without it the amber dashes read as loose arcs.
    private var keyline: some View {
        Circle().stroke(dark, lineWidth: 1).frame(width: 13.4, height: 13.4)
    }

    private func item<Mark: View>(_ name: String, @ViewBuilder mark: () -> Mark) -> some View {
        HStack(spacing: 4) {
            mark().frame(width: 14, height: 14)
            Text(name)
                .font(Atlas.body(12))
                .foregroundColor(Atlas.ink)
                .lineLimit(1)
                .fixedSize()
        }
    }

    var body: some View {
        // Two rows, and a third for the alarms: in one row the key is wider than a 320 pt screen.
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 10) {
                item("City") {
                    Rectangle().fill(Atlas.muted).frame(width: 8, height: 8).overlay(Rectangle().stroke(dark, lineWidth: 1.4))
                }
                item("Capital") {
                    Rectangle().fill(Atlas.muted).frame(width: 9, height: 9)
                        .overlay(Rectangle().stroke(dark, lineWidth: 1.4))
                        .padding(2)
                        .overlay(Rectangle().stroke(dark, lineWidth: 1.6))
                }
                item("Unit") {
                    Circle().fill(Atlas.muted).frame(width: 6, height: 6).overlay(Circle().stroke(dark, lineWidth: 1))
                }
            }
            HStack(spacing: 10) {
                item("Your scout") {
                    Rectangle().fill(light).frame(width: 7, height: 7)
                        .overlay(Rectangle().stroke(dark, lineWidth: 1))
                        .rotationEffect(.degrees(45))
                }
                item("Your view") {
                    Rectangle().stroke(dark, lineWidth: 1.5).frame(width: 12, height: 9)
                }
            }
            if !alarms.isEmpty {
                HStack(spacing: 10) {
                    if attack {
                        item("Under attack") {
                            Circle().stroke(AlarmInk.attack, lineWidth: 2.4).frame(width: 10, height: 10).overlay(keyline)
                        }
                    }
                    if approach {
                        item("Army closing") {
                            Circle().stroke(AlarmInk.approach, style: StrokeStyle(lineWidth: 2.4, dash: [3.14, 2.1]))
                                .frame(width: 10, height: 10).overlay(keyline)
                        }
                    }
                }
            }
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel("World map key: city, capital, unit, your scout, your view"
            + (attack ? ", under attack" : "") + (approach ? ", army closing" : ""))
    }
}

// MARK: Engine

extension NativeGame {
    /// Show the map through a lens ("default" or "settle").
    func setLens(_ lens: String) {
        send(["m": "set_lens", "lens": lens])
    }

    /// The world map drawn into `box` points, then handed to `done` on the main thread (nil with no game shown).
    func worldMap(box: CGSize, scale: CGFloat, done: @escaping (CGImage?) -> Void) {
        let engine = self.engine
        EngineThread.shared.async {
            let image = engine.worldMap(box: box, scale: scale)
            DispatchQueue.main.async { done(image) }
        }
    }

    /// Centre the map on the point under `at` of the world map drawn into `box`.
    func worldMapGo(box: CGSize, at: CGPoint, animate: Bool) {
        fightsOver()
        let engine = self.engine
        // Reduce Motion: the map jumps there instead of gliding.
        let glide = animate && !UIAccessibility.isReduceMotionEnabled
        EngineThread.shared.async { engine.worldMapGo(box: box, at: at, animate: glide) }
    }
}

extension EngineSide {
    /// The world map of the shown game (crates/native/src/worldmap.rs), drawn into `box` points at `scale`.
    func worldMap(box: CGSize, scale: CGFloat) -> CGImage? {
        guard let map else { return nil }
        var width: UInt32 = 0
        var height: UInt32 = 0
        guard let pixels = legatum_map_minimap(map, Float(box.width), Float(box.height), Double(scale), &width, &height)
        else { return nil }
        defer { legatum_map_minimap_free(pixels, width, height) }
        let data = Data(bytes: pixels, count: Int(width) * Int(height) * 4)
        guard let provider = CGDataProvider(data: data as CFData),
              let space = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
        return CGImage(
            width: Int(width), height: Int(height), bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: Int(width) * 4,
            space: space, bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
            provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent
        )
    }

    func worldMapGo(box: CGSize, at: CGPoint, animate: Bool) {
        guard let map else { return }
        legatum_map_minimap_go(map, Float(box.width), Float(box.height), Float(at.x), Float(at.y), animate ? 1 : 0)
    }
}
