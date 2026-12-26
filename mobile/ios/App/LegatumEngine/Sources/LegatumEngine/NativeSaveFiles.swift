import LegatumEngineC
import SwiftUI
import UIKit
import UniformTypeIdentifiers

// Load an earlier turn, Save to file and Open a saved file on the native screens (plans/native-client.md, Phase 2b).
// The rules are in Rust (crates/native/src/session.rs `earlier_turns`, `load_earlier`, `open_file`;
// crates/client/src/savefile.rs for the words): a saved file is the web's `legatum-save` envelope, so a game moves
// between the website and the phone either way.

/// A page the native screens open over the title or the map that is not part of the game's state.
enum NativeSidePage: Equatable {
    case settings
    case earlierTurns(EarlierTurnsList)
}

/// The "Load an earlier turn" page (`EarlierTurns` in session.rs).
struct EarlierTurnsList: Decodable, Equatable {
    /// The turn being left, and where choosing one leads.
    let leaving: String
    /// The kept turns before it, newest first.
    let turns: [EarlierTurnRow]
    /// What the page says when there are none.
    let empty: String
}

struct EarlierTurnRow: Decodable, Equatable {
    let turn: Int
    /// "3690 BC · 12 min ago".
    let detail: String
    /// Which turns are played again.
    let forecast: String
}

extension NativeGame {
    func openSettings() {
        Feel.select()
        if snapshot != nil {
            // The Account page says which orders opening a synced game loses, read from the autosaves: keep this turn's.
            let engine = self.engine
            EngineThread.shared.async { _ = engine.autosave() }
        }
        sidePage = .settings
    }

    func closeSidePage() {
        guard !busy else { return }
        sidePage = nil
        sideProblem = nil
    }

    /// Open "Load an earlier turn" with this game's kept turns.
    func openEarlierTurns() {
        guard !busy, snapshot != nil else { return }
        let engine = self.engine
        EngineThread.shared.async {
            let list = engine.earlierTurns()
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                guard let list else {
                    self.problem = "The saved turns could not be read."
                    Feel.invalid()
                    return
                }
                Feel.select()
                self.earliestKeptTurn = list.turns.map(\.turn).min() ?? 0
                self.sideProblem = nil
                self.sidePage = .earlierTurns(list)
            }
        }
    }

    /// Go back to the start of an earlier kept turn; the turns after it are dropped with the next autosave.
    func goBack(to turn: Int) {
        sideProblem = nil
        launch(then: { [weak self] error in
            if let error {
                self?.sideProblem = error.message
            } else {
                self?.sidePage = nil
            }
        }) { $0.loadEarlier(turn: turn) }
    }

    /// Save this moment, this turn's orders included, to a file the player sends anywhere (the share sheet).
    func saveToFile() {
        guard !busy, let turn = snapshot?.turn else { return }
        let engine = self.engine
        EngineThread.shared.async {
            let text = engine.saveText()
            DispatchQueue.main.async { [weak self] in
                guard let text, let url = SaveFileSharing.write(text, turn: turn) else {
                    self?.problem = "This game could not be saved to a file."
                    Feel.invalid()
                    return
                }
                Feel.select()
                SaveFileSharing.share(url)
            }
        }
    }

    /// Choose a save file (the web's or the phone's) and open it: from the title, or in place of this game. A game
    /// with other human players is hosted online instead (Multiplayer opens with it chosen), as on the web.
    func openSavedFile() {
        guard !busy else { return }
        Feel.select()
        SaveFileSharing.pick { [weak self] data in
            guard let self else { return }
            self.sidePage = nil
            if SaveFileSharing.humans(in: data) > 1 {
                self.hostSavedFile(data)
            } else {
                self.launch { $0.openFile(data) }
            }
        }
    }

    /// The host's Save to file: the hosted game as the web's online save, so it can be hosted again later.
    func saveHostedGameToFile() {
        guard !busy, let turn = snapshot?.turn else { return }
        let side = online.side
        EngineThread.shared.async {
            let saved = side.hostedSave()
            DispatchQueue.main.async { [weak self] in
                guard case .success(let text) = saved, let url = SaveFileSharing.write(text, turn: turn) else {
                    // Whatever the engine's reason, the player's line is one (it is logged).
                    if case .failure(let error) = saved { NSLog("Save to file: %@", error.message) }
                    self?.problem = "This game could not be saved to a file. Your game goes on; try again."
                    Feel.invalid()
                    return
                }
                Feel.select()
                SaveFileSharing.share(url)
            }
        }
    }
}

/// Writing a save to a file for the share sheet, and choosing one with the document picker.
enum SaveFileSharing {
    /// The most a save file may hold (`MAX_SAVE_BYTES`); one byte more is read, so Rust refuses a bigger file.
    static let maxBytes = 64 << 20

    /// The human seats in a save file (0 when it is not one): more than one is hosted online, not opened.
    static func humans(in data: Data) -> Int {
        Int(data.withUnsafeBytes { raw in
            legatum_save_humans(raw.bindMemory(to: UInt8.self).baseAddress, raw.count)
        })
    }

    /// The save in a file named as the web names it (`legatum-turn-12.legatum.json`), in a folder of its own under
    /// the app's temporary files.
    static func write(_ text: String, turn: Int) -> URL? {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("Save to file", isDirectory: true)
        try? FileManager.default.removeItem(at: folder)
        guard (try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)) != nil else {
            return nil
        }
        let url = folder.appendingPathComponent("legatum-turn-\(max(1, turn)).legatum.json")
        return (try? Data(text.utf8).write(to: url, options: .atomic)) != nil ? url : nil
    }

    /// The share sheet for a saved file: Save to Files, AirDrop, Messages, Mail.
    static func share(_ url: URL) {
        let sheet = UIActivityViewController(activityItems: [url], applicationActivities: nil)
        present(sheet)
    }

    /// The document picker; `onPick` gets the chosen file's bytes (at most `maxBytes` + 1) on the main thread.
    static func pick(_ onPick: @escaping (Data) -> Void) {
        var types: [UTType] = [.json]
        if let legatum = UTType(filenameExtension: "legatum") { types.append(legatum) }
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: types, asCopy: true)
        picker.allowsMultipleSelection = false
        let delegate = SaveFilePickerDelegate(onPick: onPick)
        picker.delegate = delegate
        SaveFilePickerDelegate.current = delegate
        present(picker)
    }

    static func read(_ url: URL) -> Data? {
        guard let handle = try? FileHandle(forReadingFrom: url) else { return nil }
        defer { try? handle.close() }
        return try? handle.read(upToCount: maxBytes + 1) ?? Data()
    }

    /// Present over whatever is on screen, anchored mid-screen where a popover is needed (iPad).
    private static func present(_ controller: UIViewController) {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let window = scenes.flatMap(\.windows).first { $0.isKeyWindow } ?? scenes.first?.windows.first
        guard var top = window?.rootViewController else { return }
        while let shown = top.presentedViewController { top = shown }
        if let popover = controller.popoverPresentationController {
            popover.sourceView = top.view
            popover.sourceRect = CGRect(x: top.view.bounds.midX, y: top.view.bounds.midY, width: 0, height: 0)
            popover.permittedArrowDirections = []
        }
        top.present(controller, animated: true)
    }
}

/// The document picker's delegate, kept while the picker is open.
private final class SaveFilePickerDelegate: NSObject, UIDocumentPickerDelegate {
    static var current: SaveFilePickerDelegate?
    let onPick: (Data) -> Void

    init(onPick: @escaping (Data) -> Void) {
        self.onPick = onPick
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        Self.current = nil
        guard let url = urls.first else { return }
        // A copy in the app's inbox (`asCopy`): read off the main thread, it may be large.
        let onPick = self.onPick
        NativeSaves.queue.async {
            let data = SaveFileSharing.read(url) ?? Data()
            try? FileManager.default.removeItem(at: url)
            DispatchQueue.main.async { onPick(data) }
        }
    }

    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        Self.current = nil
    }
}

/// Load an earlier turn: the kept turns, newest first, the chosen one marked with an accent checkmark; the dock says
/// which turns are played again and what is lost, over the one filled button that goes back
/// (app/src/mobile/pages/EarlierTurnPage.tsx). With none kept, the dock's button goes back to the map.
struct EarlierTurnsPage: View {
    let list: EarlierTurnsList
    @ObservedObject var game: NativeGame
    @State private var chosen: Int?

    private var pick: EarlierTurnRow? {
        list.turns.first { $0.turn == (chosen ?? list.turns.first?.turn) }
    }

    var body: some View {
        PageFrame(title: "Load an earlier turn", dismiss: .close, onBack: { game.closeSidePage() }) {
            if list.turns.isEmpty {
                Text(list.empty)
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            } else {
                Text(list.leaving)
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
                VStack(spacing: 0) {
                    ForEach(Array(list.turns.enumerated()), id: \.offset) { index, row in
                        if index > 0 { RowSeparator() }
                        turnRow(row)
                    }
                }
                .rowGroup()
            }
        } dock: {
            if let pick {
                VStack(alignment: .trailing, spacing: 8) {
                    Text(pick.forecast)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.ink)
                        .fixedSize(horizontal: false, vertical: true)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    if let problem = game.sideProblem {
                        Text(problem)
                            .font(Atlas.body(14))
                            .foregroundColor(Atlas.bad)
                            .fixedSize(horizontal: false, vertical: true)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    Button {
                        game.goBack(to: pick.turn)
                    } label: {
                        Text(game.busy ? "Opening…" : "Go back to turn \(pick.turn)").frame(minWidth: 132)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                    .disabled(game.busy)
                }
            } else {
                // Nothing to go back to: the way forward is back to the map.
                Button {
                    Feel.select()
                    game.closeSidePage()
                } label: {
                    Text("Back to the map").frame(minWidth: 132)
                }
                .buttonStyle(AtlasButtonStyle(filled: true))
            }
        }
    }

    private func turnRow(_ row: EarlierTurnRow) -> some View {
        let on = row.turn == pick?.turn
        return Button {
            Feel.select()
            chosen = row.turn
            game.sideProblem = nil
        } label: {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Turn \(row.turn)")
                        .font(Atlas.strong(17))
                        .foregroundColor(Atlas.ink)
                    Text(row.detail)
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                }
                Spacer(minLength: 8)
                if on {
                    Image(systemName: "checkmark")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundColor(Atlas.accent)
                        .accessibilityHidden(true)
                }
            }
            .padding(.vertical, 10)
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .disabled(game.busy)
        .accessibilityAddTraits(on ? [.isSelected] : [])
    }
}
