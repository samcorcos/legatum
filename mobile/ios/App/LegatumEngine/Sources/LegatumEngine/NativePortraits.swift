import ImageIO
import SwiftUI

// The peoples' paintings beside their names: the round portrait of a row (the web's `Portrait`,
// app/src/mobile/kit/Page.tsx) and the wide strip over a people's own card or page. The files are the web's
// 512 px paintings as JPEGs, copied by tools/release/native-portraits.sh. They are decoration beside a name, so VoiceOver skips them;
// with no painting in the app there is no picture and no gap.

/// The paintings in the app, scaled down for their place on screen and kept in memory.
enum PeopleArt {
    private static let folder = Bundle.main.url(forResource: "public", withExtension: nil)?
        .appendingPathComponent("people")
    private static let cache = NSCache<NSString, UIImage>()

    /// Random's painting, a still life: the web build's own file (`assets/random-choice-360-<hash>.jpg`), so it is in the
    /// app once.
    private static let random: URL? = {
        guard let assets = Bundle.main.url(forResource: "public", withExtension: nil)?.appendingPathComponent("assets"),
              let names = try? FileManager.default.contentsOfDirectory(atPath: assets.path) else { return nil }
        return names.first { $0.hasPrefix("random-choice-360-") }.map { assets.appendingPathComponent($0) }
    }()

    /// "Switzerland" is `people/switzerland.jpg`.
    private static func file(_ faction: String) -> URL? {
        faction == "Random" ? random : folder?.appendingPathComponent(faction.lowercased() + ".jpg")
    }

    private static func key(_ faction: String, _ pixels: Int) -> NSString { "\(faction) \(pixels)" as NSString }

    static func has(_ faction: String) -> Bool {
        file(faction).map { FileManager.default.fileExists(atPath: $0.path) } ?? false
    }

    static func cached(_ faction: String, pixels: Int) -> UIImage? { cache.object(forKey: key(faction, pixels)) }

    /// Reads and scales the painting off the main thread.
    static func load(_ faction: String, pixels: Int) async -> UIImage? {
        if let image = cached(faction, pixels: pixels) { return image }
        guard let file = file(faction) else { return nil }
        let image = await Task.detached(priority: .userInitiated) { () -> UIImage? in
            let options: [CFString: Any] = [
                kCGImageSourceCreateThumbnailFromImageAlways: true,
                kCGImageSourceThumbnailMaxPixelSize: pixels,
                kCGImageSourceShouldCacheImmediately: true,
            ]
            guard let source = CGImageSourceCreateWithURL(file as CFURL, nil),
                  let small = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else { return nil }
            return UIImage(cgImage: small)
        }.value
        if let image { cache.setObject(image, forKey: key(faction, pixels)) }
        return image
    }
}

/// A people's painting `points` wide, drawn by `framed` (nil for the moment it takes to load); nothing at all when the
/// app has none.
private struct PeoplePainting<Framed: View>: View {
    let faction: String
    let pixels: Int
    let framed: (Image?) -> Framed
    @State private var image: UIImage?
    @State private var missing: Bool

    init(faction: String, points: CGFloat, @ViewBuilder framed: @escaping (Image?) -> Framed) {
        self.faction = faction
        self.pixels = Int(points * UIScreen.main.scale)
        self.framed = framed
        _image = State(initialValue: PeopleArt.cached(faction, pixels: pixels))
        _missing = State(initialValue: !PeopleArt.has(faction))
    }

    var body: some View {
        if !missing {
            framed(image.map { Image(uiImage: $0) })
                .accessibilityHidden(true)
                .task {
                    guard image == nil else { return }
                    image = await PeopleArt.load(faction, pixels: pixels)
                    missing = image == nil
                }
        }
    }
}

/// A people's round portrait with an ink edge, for a row or a heading; nil is an empire not met yet, a random people,
/// or an open or closed online seat, the dashed "?".
struct PeoplePortrait: View {
    let faction: String?
    var size: CGFloat = 40

    var body: some View {
        if let faction {
            PeoplePainting(faction: faction, points: size) { image in
                ZStack {
                    Circle().fill(Atlas.rule.opacity(0.4))
                    image?.resizable()
                }
                .frame(width: size, height: size)
                .clipShape(Circle())
                .overlay(Circle().stroke(Atlas.ink, lineWidth: 1))
            }
            .id(faction)
        } else {
            Text("?")
                .font(Atlas.title(size * 0.45))
                .foregroundColor(Atlas.muted)
                .frame(width: size, height: size)
                .overlay(Circle().strokeBorder(Atlas.rule, style: StrokeStyle(lineWidth: 1.5, dash: [4, 3])))
                .accessibilityHidden(true)
        }
    }
}

/// The top half of a people's painting as a strip over the card or page that names them; `fades` melts its foot
/// into the page, and its sides melt wherever the card or page is wider. Its height follows the painting's width, never
/// the screen's height, so every phone shows the same half: both faces down to the chin (the lowest, in Russia's painting, is 45% down).
struct PeopleBanner: View {
    let faction: String?
    var fades = false
    /// Width over height: 2 is the top half; a people's own card shows most of the square painting.
    var ratio: CGFloat = 2
    @Environment(\.verticalSizeClass) private var vertical

    private static let points: CGFloat = 430

    /// Reads a people's painting ahead of the banner that shows it.
    static func warm(_ faction: String) async {
        _ = await PeopleArt.load(faction, pixels: Int(points * UIScreen.main.scale))
    }

    /// The painting stops growing here and sits in the middle of a wider page; smaller on a phone on its side, so the
    /// page's first lines still show.
    private var widest: CGFloat { vertical == .compact ? 260 : Self.points }

    var body: some View {
        if let faction {
            PeoplePainting(faction: faction, points: Self.points) { image in
                Color.clear
                    .aspectRatio(ratio, contentMode: .fit)
                    .overlay(alignment: .top) { image?.resizable().scaledToFill() }
                    .clipped()
                    .mask(LinearGradient(stops: [.init(color: .black, location: 0.9),
                                                 .init(color: fades ? .clear : .black, location: 1)],
                                         startPoint: .top, endPoint: .bottom))
                    .frame(maxWidth: widest)
                    .frame(maxWidth: .infinity)
                    .background(Atlas.rule.opacity(fades ? 0 : 0.4))
                    .mask(GeometryReader { geo in
                        // Only a painting narrower than its page has side edges to melt.
                        let side: Color = geo.size.width > widest ? .clear : .black
                        LinearGradient(stops: [.init(color: side, location: 0), .init(color: .black, location: 0.1),
                                               .init(color: .black, location: 0.9), .init(color: side, location: 1)],
                                       startPoint: .leading, endPoint: .trailing)
                            .frame(width: min(geo.size.width, widest))
                            .frame(maxWidth: .infinity)
                    })
            }
            .id(faction)
        }
    }
}
