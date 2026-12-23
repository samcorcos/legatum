import Foundation
import UIKit
import WebKit

/// Brings the old web-view screens' autosaves into the app's saves, once, on the first launch after the native
/// screens became the only ones (docs/design/decisions/2026-12/22-native-screens-default.md), so nobody loses a game.
///
/// Those screens kept their autosaves in the web view's own storage, for the page at `capacitor://localhost`
/// (Capacitor's address for the app's files): the IndexedDB database `legatum-autosave-v1`
/// (app/src/platform/autosaveStore.ts) and, from older builds, the localStorage slot `legatum.autosave.v1`. Only a page
/// at that address can read them, so a hidden web view opens a page of a few lines there, served from here, that reads
/// both and posts each game's newest turns (`SLOTS` in crates/native/src/saves.rs) to `legatum_saves_import`, which
/// never lets an older game push out a newer one and leaves alone a game the app already carries further. The web
/// view is gone once the page answers. A phone that never ran those screens has no such storage and opens no web
/// view. The old storage is left as it is.
enum ClassicSavesImport {
    private static let doneKey = "classicSavesImported"
    private static let triesKey = "classicSavesImportTries"
    /// Launches that try before giving up, if the page cannot read the storage.
    private static let maxTries = 10
    /// The one import running, kept alive until it answers.
    private static var running: Importer?

    /// Run the import if it has not finished yet. `host` holds the hidden web view while it reads. Only when there is
    /// old storage to read, `started` is called, then `done` once the page answers or is given up on, with the number of
    /// saves brought across; the title's Continue waits in between. Main thread, and both are called on it.
    static func runOnce(in host: UIView, started: @escaping () -> Void, done: @escaping (Int) -> Void) {
        let defaults = UserDefaults.standard
        guard !defaults.bool(forKey: doneKey), running == nil else { return }
        let kinds: Set<String> = [WKWebsiteDataTypeIndexedDBDatabases, WKWebsiteDataTypeLocalStorage]
        WKWebsiteDataStore.default().fetchDataRecords(ofTypes: kinds) { records in
            // Nothing stored: a new install, or the old screens never ran here.
            guard !records.isEmpty else {
                defaults.set(true, forKey: doneKey)
                return
            }
            let tries = defaults.integer(forKey: triesKey) + 1
            defaults.set(tries, forKey: triesKey)
            let importer = Importer { read, imported in
                running = nil
                if read || tries >= maxTries { defaults.set(true, forKey: doneKey) }
                done(imported)
            }
            running = importer
            started()
            importer.start(in: host)
        }
    }

    /// The hidden web view and the page it opens.
    private final class Importer: NSObject, WKScriptMessageHandler, WKURLSchemeHandler {
        private static let handler = "legatumImport"
        /// The page's address: the one the old screens' storage belongs to.
        private static let address = URL(string: "capacitor://localhost/")!
        private var webView: WKWebView?
        private var imported = 0
        private var finished = false
        private let finish: (_ read: Bool, _ imported: Int) -> Void

        init(finish: @escaping (Bool, Int) -> Void) {
            self.finish = finish
        }

        func start(in host: UIView) {
            let configuration = WKWebViewConfiguration()
            configuration.websiteDataStore = .default()
            configuration.setURLSchemeHandler(self, forURLScheme: "capacitor")
            configuration.userContentController.add(self, name: Self.handler)
            let webView = WKWebView(frame: CGRect(x: 0, y: 0, width: 1, height: 1), configuration: configuration)
            webView.alpha = 0
            webView.isUserInteractionEnabled = false
            webView.accessibilityElementsHidden = true
            host.addSubview(webView)
            self.webView = webView
            webView.load(URLRequest(url: Self.address))
            // A page that never answers is given up on for this launch; the next launch tries again.
            DispatchQueue.main.asyncAfter(deadline: .now() + 30) { [weak self] in self?.end(read: false) }
        }

        func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
            guard !finished, message.frameInfo.isMainFrame, let body = message.body as? [String: Any] else { return }
            if body["kind"] as? String == "save", let record = body["record"] as? [String: Any] {
                NativeSaves.queue.async {
                    let kept = NativeSaves.importClassic(record)
                    DispatchQueue.main.async { [weak self] in if kept { self?.imported += 1 } }
                }
            } else if body["kind"] as? String == "done" {
                let read = body["ok"] as? Bool == true
                if !read { NSLog("Old autosaves not read: %@", body["why"] as? String ?? "") }
                // After the saves queued before it.
                NativeSaves.queue.async {
                    DispatchQueue.main.async { [weak self] in self?.end(read: read) }
                }
            }
        }

        private func end(read: Bool) {
            guard !finished else { return }
            finished = true
            if let webView {
                webView.configuration.userContentController.removeScriptMessageHandler(forName: Self.handler)
                webView.stopLoading()
                webView.removeFromSuperview()
            }
            webView = nil
            finish(read, imported)
        }

        // The page, served at the old screens' address.
        func webView(_ webView: WKWebView, start task: WKURLSchemeTask) {
            let page = Data(Self.page.utf8)
            let response = HTTPURLResponse(
                url: task.request.url ?? Self.address,
                statusCode: 200,
                httpVersion: "HTTP/1.1",
                headerFields: ["Content-Type": "text/html; charset=utf-8", "Content-Length": String(page.count)]
            )!
            task.didReceive(response)
            task.didReceive(page)
            task.didFinish()
        }

        func webView(_ webView: WKWebView, stop task: WKURLSchemeTask) {}

        /// Reads the old screens' autosaves (the store and record shapes of app/src/platform/autosaveStore.ts) and
        /// posts each game's newest 3 turns, oldest first, then `done`.
        private static let page = #"""
        <!DOCTYPE html><meta charset="utf-8"><script>
        (async () => {
          const post = (m) => window.webkit.messageHandlers.legatumImport.postMessage(m);
          try {
            const found = [];
            const usable = (r) => r && typeof r.campaign === 'string' && Number.isInteger(r.turn) &&
              typeof r.savedAt === 'string' && typeof r.label === 'string';
            if (typeof indexedDB === 'undefined') throw new Error('no IndexedDB');
            const db = await new Promise((resolve, reject) => {
              let missing = false;
              const request = indexedDB.open('legatum-autosave-v1');
              // No such database: opening it would make one, so stop.
              request.onupgradeneeded = () => { missing = true; request.transaction.abort(); };
              request.onsuccess = () => resolve(request.result);
              request.onerror = () => missing ? resolve(null) : reject(request.error);
            });
            if (db && db.objectStoreNames.contains('saves')) {
              const all = await new Promise((resolve, reject) => {
                const request = db.transaction(['saves'], 'readonly').objectStore('saves').getAll();
                request.onsuccess = () => resolve(request.result);
                request.onerror = () => reject(request.error);
              });
              for (const r of all) if (usable(r) && (typeof r.text === 'string' || r.gz instanceof ArrayBuffer)) found.push(r);
            }
            if (db) db.close();
            let skipped = [];
            try { skipped = JSON.parse(localStorage.getItem('legatum.autosave.skipped.v1') || '[]'); } catch (e) {}
            try {
              const text = localStorage.getItem('legatum.autosave.v1');
              const s = text ? JSON.parse(text) : null;
              if (s && Number.isInteger(s.turn) && typeof s.savedAt === 'string' && !found.some((r) => r.savedAt === s.savedAt)) {
                const names = Array.isArray(s.names) ? s.names.filter((n) => typeof n === 'string') : [];
                found.push({ campaign: 'legacy', turn: s.turn, savedAt: s.savedAt, label: names.join(' & '), text });
              }
            } catch (e) {}
            const games = new Map();
            for (const r of found) {
              if (Array.isArray(skipped) && skipped.includes(r.campaign + ':' + r.turn)) continue;
              games.set(r.campaign, [...(games.get(r.campaign) || []), r]);
            }
            for (const turns of games.values()) {
              turns.sort((a, b) => b.turn - a.turn);
              for (const r of turns.slice(0, 3).reverse()) {
                let text = r.text;
                if (typeof text !== 'string') {
                  if (typeof DecompressionStream === 'undefined') continue;
                  try {
                    text = await new Response(new Blob([r.gz]).stream().pipeThrough(new DecompressionStream('gzip'))).text();
                  } catch (e) { continue; }
                }
                const record = { campaign: r.campaign, turn: r.turn, savedAt: r.savedAt, label: r.label, text };
                if (typeof r.faction === 'string') record.faction = r.faction;
                post({ kind: 'save', record });
              }
            }
            post({ kind: 'done', ok: true });
          } catch (e) {
            post({ kind: 'done', ok: false, why: String(e) });
          }
        })();
        </script>
        """#
    }
}
