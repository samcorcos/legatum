import Foundation
import LegatumEngineC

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

    var hasOtherPlayers: Bool { (humans ?? 1) > 1 }
}

/// The app's autosaves (crates/native/src/saves.rs): the game screens keep one after each turn, so Continue opens the
/// game played last. The old web-view screens' autosaves are brought here once (`ClassicSavesImport`).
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

    /// Bring one autosave of the old web-view screens into the store (`AutosaveDraft` in
    /// app/src/platform/autosaveStore.ts: its text and what the title shows). Whether it is in the store now. Call
    /// on `queue`, a game's turns oldest first.
    static func importClassic(_ record: [String: Any]) -> Bool {
        guard let text = record["text"] as? String else { return false }
        var meta = record
        meta.removeValue(forKey: "text")
        meta.removeValue(forKey: "id")
        guard let metaData = try? JSONSerialization.data(withJSONObject: meta),
              let metaJSON = String(data: metaData, encoding: .utf8) else { return false }
        let bytes = Array(text.utf8)
        let kept = NativeSaves.folder.path.withCString { dir in
            metaJSON.withCString { meta in
                bytes.withUnsafeBufferPointer { legatum_saves_import(dir, meta, $0.baseAddress, $0.count) }
            }
        }
        return kept == 1
    }
}
