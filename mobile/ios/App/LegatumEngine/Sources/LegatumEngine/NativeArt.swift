import ImageIO
import SwiftUI

// The game's paintings beside the words that name them: units, buildings, improvements, projects, technology effects
// and resources (the web's `ItemPicture`, app/src/mobile/trays/CityTray.tsx, and `Art`, pages/research/ResearchPage.tsx).
// The files are the map's own, under `public/terrain` (tools/release/app-dist.sh), named by the session
// (crates/native/src/art.rs): "unlocks/building-granary-128.png". They are decoration beside a name, so VoiceOver skips
// them. The peoples' portraits are NativePortraits.swift.

/// What a picture is drawn from (`Picture` in crates/native/src/art.rs).
struct PictureInfo: Decodable, Equatable {
    /// The painting's path under `public/terrain`; nil while the game has none.
    let art: String?
    /// The engraved icon that stands in for a painting that is missing.
    let icon: String
}

/// The paintings in the app, scaled down for their place on screen and kept in memory.
enum GameArt {
    private static let folder = Bundle.main.url(forResource: "public", withExtension: nil)?
        .appendingPathComponent("terrain")
    /// Holds about 24 MB of pixels: a long list scrolled end to end stays decoded, and memory pressure empties it.
    private static let cache: NSCache<NSString, UIImage> = {
        let cache = NSCache<NSString, UIImage>()
        cache.totalCostLimit = 24 << 20
        return cache
    }()

    private static func key(_ art: String, _ pixels: Int) -> NSString { "\(art) \(pixels)" as NSString }

    static func cached(_ art: String, pixels: Int) -> UIImage? { cache.object(forKey: key(art, pixels)) }

    /// Reads and scales the painting off the main thread; nil when the app has none.
    static func load(_ art: String, pixels: Int) async -> UIImage? {
        if let image = cached(art, pixels: pixels) { return image }
        guard let file = folder?.appendingPathComponent(art) else { return nil }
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
        if let image { cache.setObject(image, forKey: key(art, pixels), cost: pixels * pixels * 4) }
        return image
    }
}

/// How a picture is set on the page.
enum PictureFrame {
    /// The web's round row picture: a disc with a hairline edge, a unit cut to its upper body so it reads small.
    case round
    /// The painting alone, whole (the research cards).
    case plain
}

/// One painting, `size` points square, named by its path under `public/terrain` ("units/spearman-256.png"). It keeps
/// its place while it loads and when the app has no such file, so a list's words stay in line.
struct GamePicture: View {
    let art: String?
    let size: CGFloat
    let frame: PictureFrame
    /// Greyed, for something that can't be chosen yet.
    let dimmed: Bool

    init(art: String?, size: CGFloat = 40, frame: PictureFrame = .round, dimmed: Bool = false) {
        self.art = art
        self.size = size
        self.frame = frame
        self.dimmed = dimmed
    }

    var body: some View {
        GamePainting(art: art, size: size, frame: frame)
            // A new painting starts afresh: the last one never shows under another name.
            .id(art)
            .grayscale(dimmed ? 0.7 : 0)
            .opacity(dimmed ? 0.55 : 1)
            .accessibilityHidden(true)
    }
}

private struct GamePainting: View {
    let art: String?
    let size: CGFloat
    let frame: PictureFrame
    /// A unit's miniature in a small disc: its top three quarters, as the web's `-card.png` cut.
    private let zoom: CGFloat
    private let pixels: Int
    @State private var image: UIImage?

    init(art: String?, size: CGFloat, frame: PictureFrame) {
        self.art = art
        self.size = size
        self.frame = frame
        let close = frame == .round && size <= 48 && art?.hasPrefix("units/") == true
        let scaled: CGFloat = close ? 1.3 : 1
        let wanted = Int((size * scaled * UIScreen.main.scale).rounded(.up))
        zoom = scaled
        pixels = wanted
        _image = State(initialValue: art.flatMap { GameArt.cached($0, pixels: wanted) })
    }

    var body: some View {
        framed
            .task {
                guard image == nil, let art else { return }
                image = await GameArt.load(art, pixels: pixels)
            }
    }

    @ViewBuilder private var painting: some View {
        if let image {
            Image(uiImage: image)
                .resizable()
                .scaledToFit()
                .frame(width: size * zoom, height: size * zoom)
        }
    }

    @ViewBuilder private var framed: some View {
        switch frame {
        case .round:
            Circle()
                .fill(Atlas.rule.opacity(0.3))
                .frame(width: size, height: size)
                .overlay(alignment: .top) { painting }
                .clipShape(Circle())
                .overlay(Circle().strokeBorder(Atlas.rule, lineWidth: 1))
        case .plain:
            Color.clear
                .frame(width: size, height: size)
                .overlay { painting }
        }
    }
}
