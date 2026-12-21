import SwiftUI
import UIKit

// The app that takes the native screens' screenshots (run.sh). It is compiled together with the LegatumEngine package's
// own Swift files, so it can open any page through `NativeGame` without a hook in the shipped app, which never
// contains this file.
//
// Launch arguments: `-page <name>`, and `-width <points> -height <points>` to lay the screens out in the top left
// corner of a bigger device. The app writes Documents/shown (or Documents/failed, with the reason) and run.sh takes the picture.

/// One page of the tour (Pages.swift).
struct TourPage {
    let name: String
    let save: String?
    let open: @MainActor (NativeGame) async -> Void
    let shown: @MainActor (NativeGame) -> Bool

    init(_ name: String, save: String? = "p892-alliance-loop-t20.current.legatum",
         open: @escaping @MainActor (NativeGame) async -> Void, shown: @escaping @MainActor (NativeGame) -> Bool) {
        self.name = name
        self.save = save
        self.open = open
        self.shown = shown
    }
}

/// What Pages.swift uses to reach a page.
@MainActor
extension NativeGame {
    var firstCity: UInt32 { snapshot?.cities.first?.id ?? 0 }

    /// End the turn and wait for the next one.
    func playTurn() async {
        guard let turn = snapshot?.turn else { return }
        endTurn()
        await wait { !self.busy && (self.snapshot?.turn ?? 0) > turn }
        // The new turn is kept in the autosaves after it is shown.
        try? await Task.sleep(nanoseconds: 1_000_000_000)
    }

    /// The first rival whose page opens, from the race page.
    func firstRival() async -> Int {
        openRivals()
        await wait { self.snapshot?.rivals != nil }
        return snapshot?.rivals?.rows.first { $0.opens == true }?.team ?? -1
    }

    /// Wait until `done`, or 60 seconds.
    @discardableResult
    func wait(_ done: () -> Bool) async -> Bool {
        for _ in 0..<600 {
            if done() { return true }
            try? await Task.sleep(nanoseconds: 100_000_000)
        }
        return done()
    }
}

@main
final class ScreenTourApp: UIResponder, UIApplicationDelegate {
    func application(_ application: UIApplication, configurationForConnecting session: UISceneSession,
                     options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        let configuration = UISceneConfiguration(name: nil, sessionRole: session.role)
        configuration.delegateClass = ScreenTourScene.self
        return configuration
    }
}

final class ScreenTourScene: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(_ scene: UIScene, willConnectTo session: UISceneSession, options: UIScene.ConnectionOptions) {
        guard let scene = scene as? UIWindowScene else { return }
        // Every page starts from a fresh install: no saves, no choices made on an earlier page.
        try? FileManager.default.removeItem(at: NativeSaves.folder)
        let defaults = UserDefaults.standard
        let page = defaults.string(forKey: "page") ?? ""
        let width = defaults.double(forKey: "width")
        let height = defaults.double(forKey: "height")
        if let id = Bundle.main.bundleIdentifier { defaults.removePersistentDomain(forName: id) }

        let game = NativeGame(onClassic: { reason in Self.finish(failed: reason ?? "It left for the classic screens.") })
        let window = UIWindow(windowScene: scene)
        let screens = UIHostingController(rootView: NativeGameRoot(game: game))
        window.rootViewController = width > 0 && height > 0
            ? CornerController(screens, size: CGSize(width: width, height: height)) : screens
        window.makeKeyAndVisible()
        self.window = window
        Task { @MainActor in await Self.show(page, in: game) }
    }

    @MainActor
    private static func show(_ name: String, in game: NativeGame) async {
        guard let page = tourPages.first(where: { $0.name == name }) else {
            return finish(failed: "Pages.swift has no page \"\(name)\".")
        }
        await game.wait { !game.refreshing && !game.factions.isEmpty }
        if let save = page.save {
            guard let url = Bundle.main.url(forResource: "saves", withExtension: nil)?.appendingPathComponent(save),
                  let data = try? Data(contentsOf: url) else {
                return finish(failed: "There is no save \(save).")
            }
            game.launch { $0.openFile(data) }
            guard await game.wait({ game.screen == .game || game.problem != nil }), game.screen == .game else {
                return finish(failed: "The save did not open: \(game.problem ?? "no answer").")
            }
        }
        await page.open(game)
        guard await game.wait({ !game.busy && page.shown(game) }) else {
            return finish(failed: "The page never opened. Notice: \(game.snapshot?.notice ?? game.problem ?? "none").")
        }
        // The page slides in, the turn's summary leaves after 4 seconds, and the map draws its paintings.
        await game.wait { game.summary.isEmpty }
        try? await Task.sleep(nanoseconds: 2_000_000_000)
        guard page.shown(game) else { return finish(failed: "The page closed again.") }
        finish(failed: nil)
    }

    private static var finished = false

    /// The first answer stands: a page that opened after the map failed is still a failure.
    private static func finish(failed reason: String?) {
        guard !finished else { return }
        finished = true
        let folder = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        let file = folder.appendingPathComponent(reason == nil ? "shown" : "failed")
        try? Data((reason ?? "").utf8).write(to: file, options: .atomic)
    }
}

/// Holds the screens in the top left corner of the device, at the size of a smaller one.
private final class CornerController: UIViewController {
    private let screens: UIViewController
    private let size: CGSize

    init(_ screens: UIViewController, size: CGSize) {
        self.screens = screens
        self.size = size
        super.init(nibName: nil, bundle: nil)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override func viewDidLoad() {
        super.viewDidLoad()
        addChild(screens)
        view.addSubview(screens.view)
        screens.didMove(toParent: self)
    }

    override func viewWillLayoutSubviews() {
        super.viewWillLayoutSubviews()
        screens.view.frame = CGRect(origin: .zero, size: size)
    }
}
