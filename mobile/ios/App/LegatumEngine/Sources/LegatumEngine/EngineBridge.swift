import Foundation
import LegatumEngineC
import WebKit

/// The game's engine, compiled from the Rust crate `crates/native`: one JSON request in, one JSON answer out.
public enum LegatumEngine {
    /// Answer one engine request from web view `owner`. Call on the main thread only (the engine keeps its games
    /// there). Each game answers only the web view that made it.
    public static func call(_ request: String, owner: UInt32 = 0) -> String {
        guard let answer = request.withCString({ legatum_engine_call(owner, $0) }) else {
            return #"{"ok":false,"e":"The game engine did not answer"}"#
        }
        defer { legatum_engine_free(answer) }
        return String(cString: answer)
    }

    /// The request format the engine speaks (`legatum_native::PROTOCOL`), or nil if it does not answer.
    static func protocolVersion() -> Int? {
        let answer = call(#"{"m":"protocol"}"#)
        guard let data = answer.data(using: .utf8),
              let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              object["ok"] as? Bool == true else { return nil }
        return object["v"] as? Int
    }
}

/// Lets the game's JavaScript call the native engine synchronously, as it calls WebAssembly on the website: the page
/// sends each request as `prompt("legatum-engine:" + json)` and this delegate answers it at once. Every other
/// delegate call goes on to the web view's own delegate (Capacitor's), unchanged.
/// The page learns the engine is here from `window.legatumNativeEngine`, set before its scripts run
/// (app/src/platform/nativeEngine.ts).
public final class EngineBridge: NSObject, WKUIDelegate {
    private static let prefix = "legatum-engine:"
    private static var nextOwner: UInt32 = 1
    private static var retainKey: UInt8 = 0
    private weak var inner: WKUIDelegate?
    /// This web view's games in the engine. A new page in it sends `open` first, which drops the games an earlier
    /// page left behind (after a reload, or when WebKit restarts a crashed page).
    private let owner: UInt32

    private init(inner: WKUIDelegate?) {
        self.inner = inner
        owner = Self.nextOwner
        Self.nextOwner &+= 1
    }

    // The web view keeps the bridge (below), so the bridge goes when the web view does, and its games with it.
    deinit {
        let owner = owner
        if Thread.isMainThread {
            legatum_engine_release(owner)
        } else {
            DispatchQueue.main.async { legatum_engine_release(owner) }
        }
    }

    /// The engine's name for `webView`'s games, if the bridge is installed on it.
    public static func owner(of webView: WKWebView) -> UInt32? {
        (objc_getAssociatedObject(webView, &retainKey) as? EngineBridge)?.owner
    }

    /// Put the bridge in front of the web view's delegate and mark its pages. Call before the first page loads.
    public static func install(on webView: WKWebView) {
        // The classic screens' autosaves are kept for the native screens' Continue (NativeSaves.swift).
        let content = webView.configuration.userContentController
        // Adding a name twice raises an exception: replace any earlier handler instead.
        content.removeScriptMessageHandler(forName: AutosaveMirror.name)
        content.add(AutosaveMirror(), name: AutosaveMirror.name)
        guard let version = LegatumEngine.protocolVersion() else { return }
        let bridge = EngineBridge(inner: webView.uiDelegate)
        // A web view holds its delegate weakly; this keeps the bridge exactly as long as the web view.
        objc_setAssociatedObject(webView, &retainKey, bridge, .OBJC_ASSOCIATION_RETAIN_NONATOMIC)
        webView.uiDelegate = bridge
        let mark = WKUserScript(
            source: "window.legatumNativeEngine = \(version);",
            injectionTime: .atDocumentStart,
            forMainFrameOnly: true
        )
        webView.configuration.userContentController.addUserScript(mark)
    }

    public func webView(
        _ webView: WKWebView,
        runJavaScriptTextInputPanelWithPrompt prompt: String,
        defaultText: String?,
        initiatedByFrame frame: WKFrameInfo,
        completionHandler: @escaping (String?) -> Void
    ) {
        if prompt.hasPrefix(Self.prefix), frame.isMainFrame {
            completionHandler(LegatumEngine.call(String(prompt.dropFirst(Self.prefix.count)), owner: owner))
            return
        }
        if let inner, inner.responds(to: #selector(WKUIDelegate.webView(_:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:))) {
            inner.webView?(webView, runJavaScriptTextInputPanelWithPrompt: prompt, defaultText: defaultText, initiatedByFrame: frame, completionHandler: completionHandler)
        } else {
            completionHandler(nil)
        }
    }

    // Everything else the web view asks its delegate goes to Capacitor's delegate.
    public override func responds(to aSelector: Selector!) -> Bool {
        super.responds(to: aSelector) || (inner?.responds(to: aSelector) ?? false)
    }

    public override func forwardingTarget(for aSelector: Selector!) -> Any? {
        inner
    }
}
