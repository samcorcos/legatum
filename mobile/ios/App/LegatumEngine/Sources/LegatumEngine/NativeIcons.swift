import LegatumEngineC
import SwiftUI

// The web's icons on the native pages: the files of app/src/assets/icons (and the peoples' glyphs), which the app
// already carries for the map (tools/release/app-dist.sh). iOS 15 can't draw an SVG, so the map's rasteriser does
// (crates/native/src/icons.rs). Not here: the peoples' paintings (NativePortraits.swift) and the resources' painted
// medallions (`ResourceArt`, NativeSupply.swift).

/// The icons drawn so far, by name and size, as template images.
enum IconArt {
    private static let terrain = Bundle.main.url(forResource: "public", withExtension: nil)?
        .appendingPathComponent("terrain").path
    private static let cache = NSCache<NSString, UIImage>()

    private static func key(_ name: String, _ pixels: Int) -> NSString { "\(name) \(pixels)" as NSString }

    static func cached(_ name: String, pixels: Int) -> UIImage? { cache.object(forKey: key(name, pixels)) }

    /// Draws the icon off the main thread; nil when there is no such icon.
    static func load(_ name: String, pixels: Int) async -> UIImage? {
        if let image = cached(name, pixels: pixels) { return image }
        let image = await Task.detached(priority: .userInitiated) { draw(name, pixels) }.value
        if let image {
            cache.setObject(image, forKey: key(name, pixels))
        } else {
            #if DEBUG
            NSLog("GameIcon: no icon \"%@\" at %ld px", name, pixels)
            #endif
        }
        return image
    }

    private static func draw(_ name: String, _ pixels: Int) -> UIImage? {
        guard let terrain, (1...1024).contains(pixels) else { return nil }
        var rgba = [UInt8](repeating: 0, count: pixels * pixels * 4)
        let drawn = rgba.withUnsafeMutableBufferPointer { legatum_icon(terrain, name, UInt32(pixels), $0.baseAddress) }
        guard drawn == 1, let data = CGDataProvider(data: Data(rgba) as CFData),
              let image = CGImage(width: pixels, height: pixels, bitsPerComponent: 8, bitsPerPixel: 32,
                                  bytesPerRow: pixels * 4, space: CGColorSpaceCreateDeviceRGB(),
                                  bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
                                  provider: data, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
        else { return nil }
        return UIImage(cgImage: image).withRenderingMode(.alwaysTemplate)
    }
}

/// An icon of the web's set by its web name ("yield-food", "mark-heal", "faction-rome"), `size` points square, in the
/// foreground colour around it: the text's, or the yield's own where the web uses that. Resources use `ResourceArt`
/// (NativeSupply.swift), never `GameIcon`: the `resource-*` glyphs are retired. A people's glyph is for under 40 pt, and
/// the wordmark `logo-legatum` is not square, so never an icon. It keeps its place while it is drawn. It is decoration
/// beside its words, so VoiceOver skips it: a control that is only an icon names itself.
struct GameIcon: View {
    let name: String
    let size: CGFloat
    /// The icon drawn, and the name it was drawn for.
    @State private var drawn: (name: String, image: UIImage)?

    init(name: String, size: CGFloat) {
        self.name = name
        self.size = size
    }

    private var pixels: Int { Int((size * UIScreen.main.scale).rounded(.up)) }

    private var image: UIImage? {
        if let drawn, drawn.name == name { return drawn.image }
        return IconArt.cached(name, pixels: pixels)
    }

    var body: some View {
        ZStack {
            if let image {
                Image(uiImage: image).resizable()
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
        // It keeps the picture even when the cache had it: the cache may let it go while the icon is on screen.
        .task(id: "\(name) \(pixels)") {
            guard let made = await IconArt.load(name, pixels: pixels), !Task.isCancelled else { return }
            drawn = (name, made)
        }
    }
}
