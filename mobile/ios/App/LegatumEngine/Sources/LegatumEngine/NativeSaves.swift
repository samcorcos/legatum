import Foundation
import LegatumEngineC
import WebKit

/// What the title shows about a saved game (`SaveMeta` in crates/native/src/saves.rs).
struct SaveRecord: Decodable, Equatable {
    let campaign: String
    let turn: Int
    let savedAt: String
    let label: String
    /// The human players' peoples by id, e.g. "Switzerland".
    let faction: String?
    /// Human seats in the game. The native screens play only a game with one.
    let humans: Int?
    /// The game is over, unless its player went on after the end. Absent when not, or from the classic screens.
    let finished: Bool?

    var hasOtherPlayers: Bool { (humans ?? 1) > 1 }
}

/// The app's autosaves (crates/native/src/saves.rs): the native game screens keep one after each turn, and the
/// classic screens' autosaves are mirrored here (`AutosaveMirror`), so Continue opens whichever game was played last.
enum NativeSaves {
    /// Application Support/Autosaves: kept with the app's data and backed up with it.
    static let folder: URL = {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? FileManager.default.temporaryDirectory
        return base.appendingPathComponent("Autosaves", isDirectory: true)
    }()

    /// Saves touch no game, so they run on their own queue, off the main and engine threads.
    static let queue = DispatchQueue(label: "legatum.saves", qos: .utility)

    static var nowMs: Int64 { Int64((Date().timeIntervalSince1970 * 1000).rounded()) }

    /// The newest save, if any. Any thread.
    static func latest() -> SaveRecord? {
        guard let answer = folder.path.withCString({ legatum_saves_latest($0) }) else { return nil }
        defer { legatum_engine_free(answer) }
        return try? JSONDecoder().decode(SaveRecord.self, from: Data(String(cString: answer).utf8))
    }

    /// Keep a save the classic screens made: their autosave record (`AutosaveDraft` in app/src/platform/autosaveStore.ts).
    static func keepClassic(_ record: [String: Any]) {
        guard let text = record["text"] as? String else { return }
        var meta = record
        meta.removeValue(forKey: "text")
        guard let metaData = try? JSONSerialization.data(withJSONObject: meta),
              let metaJSON = String(data: metaData, encoding: .utf8) else { return }
        queue.async {
            let bytes = Array(text.utf8)
            _ = NativeSaves.folder.path.withCString { dir in
                metaJSON.withCString { meta in
                    bytes.withUnsafeBufferPointer { legatum_saves_keep(dir, meta, $0.baseAddress, $0.count) }
                }
            }
        }
    }
}

/// Receives the classic screens' autosaves (`app/src/platform/appSaves.ts` posts each one to `legatumAutosave`) and
/// keeps them in the app's store, so the native screens can continue a game played in the classic screens.
final class AutosaveMirror: NSObject, WKScriptMessageHandler {
    static let name = "legatumAutosave"

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        guard message.frameInfo.isMainFrame, let record = message.body as? [String: Any] else { return }
        NativeSaves.keepClassic(record)
    }
}
