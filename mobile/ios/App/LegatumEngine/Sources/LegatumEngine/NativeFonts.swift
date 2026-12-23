import CoreText
import LegatumEngineC
import SwiftUI
import UIKit

/// The game's own faces, Cormorant and Libre Franklin (the web's, app/src/brand/fonts.ts), read from the files the map
/// letters with (`public/terrain/fonts`, with their licences). Screens ask `Atlas` for a font, never this. Main thread.
enum GameFonts {
    enum Role {
        case title, quote, text, strong
    }

    /// The file a role is set in. The Bold Text setting takes each a step heavier, as it does Apple's own font, except the
    /// italic, which has no heavier file.
    private static func file(_ role: Role, bold: Bool) -> String {
        switch role {
        case .title: return bold ? "cormorant-latin-700-normal" : "cormorant-latin-600-normal"
        case .quote: return "cormorant-latin-500-italic"
        case .text: return bold ? "libre-franklin-latin-600-normal" : "libre-franklin-latin-500-normal"
        case .strong: return bold ? "libre-franklin-latin-700-normal" : "libre-franklin-latin-600-normal"
        }
    }

    private static let folder = Bundle.main.url(forResource: "public", withExtension: nil)?
        .appendingPathComponent("terrain/fonts")
    /// Each file's font name once it is registered, "" when the app has no such face.
    private static var names: [String: String] = [:]
    private static var made: [String: Font] = [:]
    /// The faces that would not load, whose text is in Apple's font: the screenshot tour fails on any.
    private(set) static var missing: [String] = []

    /// The role's font at a fixed size, or Apple's font when the file is missing.
    static func font(_ role: Role, _ size: CGFloat) -> Font {
        let face = file(role, bold: UIAccessibility.isBoldTextEnabled)
        let key = "\(face) \(size)"
        if let font = made[key] { return font }
        let font = named(face).map { Font(lined($0, size)) } ?? system(role, size)
        made[key] = font
        return font
    }

    private static func system(_ role: Role, _ size: CGFloat) -> Font {
        switch role {
        case .title: return .system(size: size, weight: .semibold, design: .serif)
        case .quote: return .system(size: size, design: .serif).italic()
        case .text: return .system(size: size)
        case .strong: return .system(size: size, weight: .semibold)
        }
    }

    /// The font with its digits standing on the line: Cormorant's own hang, and its 1 reads as "ı".
    private static func lined(_ name: String, _ size: CGFloat) -> CTFont {
        let digits: [CFString: Any] = [kCTFontOpenTypeFeatureTag: "lnum", kCTFontOpenTypeFeatureValue: 1]
        let wanted: [CFString: Any] = [kCTFontNameAttribute: name, kCTFontFeatureSettingsAttribute: [digits]]
        return CTFontCreateWithFontDescriptor(CTFontDescriptorCreateWithAttributes(wanted as CFDictionary), size, nil)
    }

    private static func named(_ file: String) -> String? {
        if let known = names[file] { return known.isEmpty ? nil : known }
        let name = register(file)
        names[file] = name ?? ""
        if name == nil {
            missing.append(file)
            #if DEBUG
            NSLog("Legatum: the font %@ did not load, so Apple's font stands in.", file)
            #endif
        }
        return name
    }

    /// Unpacks the .woff (crates/native/src/fonts.rs) and gives the font to the system for this run of the app.
    private static func register(_ file: String) -> String? {
        guard let url = folder?.appendingPathComponent(file + ".woff"), let woff = try? Data(contentsOf: url) else {
            return nil
        }
        var len = 0
        let font = woff.withUnsafeBytes { raw in
            legatum_font_unpack(raw.bindMemory(to: UInt8.self).baseAddress, raw.count, &len)
        }
        guard let unpacked = font else { return nil }
        let data = Data(bytes: unpacked, count: len)
        legatum_online_free_bytes(unpacked, len)
        guard let provider = CGDataProvider(data: data as CFData), let face = CGFont(provider),
              let name = face.postScriptName as String?,
              CTFontManagerRegisterGraphicsFont(face, nil) else { return nil }
        return name
    }
}
