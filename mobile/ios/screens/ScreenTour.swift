import Metal
import SwiftUI
import UIKit

// The app that takes the native screens' screenshots (run.sh). It is compiled together with the LegatumEngine package's
// own Swift files, so it can open any page through `NativeGame` without a hook in the shipped app, which never
// contains this file.
//
// Launch arguments: `-page <name>`, and `-width <points> -height <points>` to lay the screens out as on a smaller phone,
// in the top left corner of this one. The app writes Documents/shown (or Documents/failed, with the reason) and run.sh takes the picture.

/// One page of the tour (Pages.swift).
struct TourPage {
    let name: String
    let save: String?
    /// The map is in the picture: wait for its paintings, which load for several seconds behind flat colours.
    let map: Bool
    /// Starts from what the page before it left (its saves and choices), not from a fresh install.
    let keeps: Bool
    /// Taken at 390 points only; after the other pages. tour.py reads both from the page's line.
    let once: Bool
    let slow: Bool
    let open: @MainActor (NativeGame) async -> Void
    let shown: @MainActor (NativeGame) -> Bool

    init(_ name: String, save: String? = "p892-alliance-loop-t20.current.legatum", map: Bool = false, keeps: Bool = false,
         once: Bool = false, slow: Bool = false,
         open: @escaping @MainActor (NativeGame) async -> Void, shown: @escaping @MainActor (NativeGame) -> Bool) {
        self.name = name
        self.save = save
        self.map = map
        self.keeps = keeps
        self.once = once
        self.slow = slow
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
        await wait { !self.isSettling }
        endTurn()
        await wait { !self.busy && (self.snapshot?.turn ?? 0) > turn }
        // The new turn is kept in the autosaves after it is shown.
        try? await Task.sleep(nanoseconds: 1_000_000_000)
    }

    /// End turns, putting away the game moments, which cover every page.
    func playTurns(_ count: Int) async {
        for _ in 0..<count {
            await playTurn()
            while let moment = snapshot?.moment {
                send(["m": "dismiss_moment"])
                guard await wait({ self.snapshot?.moment?.id != moment.id }) else { return }
            }
        }
    }

    /// Bring the map twice as close, about a point a third of the way down the screen.
    func zoomIn() async {
        try? await Task.sleep(nanoseconds: 2_000_000_000) // the map is centred when it first shows
        let screen = UIScreen.main
        var (width, height) = (UserDefaults.standard.double(forKey: "width"), UserDefaults.standard.double(forKey: "height"))
        if width == 0 { (width, height) = (Double(screen.bounds.width), Double(screen.bounds.height)) }
        let scale = Double(screen.scale)
        zoom(factor: 2, x: Float(width * 0.5 * scale), y: Float(height * 0.35 * scale))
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
            if done(), !isSettling { return true }
            try? await Task.sleep(nanoseconds: 100_000_000)
        }
        return done()
    }
}

@main
final class ScreenTourApp: UIResponder, UIApplicationDelegate {
    /// First thing: what the app, the engine, a panic or an exception says goes to the page's log.
    override init() {
        super.init()
        let documents = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        freopen(documents.appendingPathComponent("log").path, "a", stderr)
        setvbuf(stderr, nil, _IONBF, 0)
        NSSetUncaughtExceptionHandler { e in
            fputs("\(e.name.rawValue): \(e.reason ?? "no reason")\n\(e.callStackSymbols.joined(separator: "\n"))\n", stderr)
        }
        ScreenTourScene.log("started")
    }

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
        let page = UserDefaults.standard.string(forKey: "page") ?? ""
        let files = FileManager.default
        if allTourPages.first(where: { $0.name == page })?.keeps != true {
            // A fresh install: no saves, no choices made on an earlier page.
            try? files.removeItem(at: files.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0])
            if let id = Bundle.main.bundleIdentifier { UserDefaults.standard.removePersistentDomain(forName: id) }
        }
        Self.log("cleared")
        Self.refuseCommandBuffers()
        Self.log("launched")
        let game = NativeGame(onClassic: { reason in Self.finish(failed: reason ?? "It left for the classic screens.") })
        window = UIWindow(windowScene: scene)
        put(NativeGameRoot(game: game))
        window?.makeKeyAndVisible()
        Self.current = self
        Task { @MainActor in await Self.show(page, in: game) }
    }

    private static weak var current: ScreenTourScene?

    /// Put `screen` in place of the game's screens, for a page that only a tap inside another page opens.
    static func show<Screen: View>(_ screen: Screen) { current?.put(screen) }

    private func put<Screen: View>(_ screen: Screen) {
        let width = UserDefaults.standard.double(forKey: "width")
        let height = UserDefaults.standard.double(forKey: "height")
        window?.rootViewController = width > 0 && height > 0
            ? UIHostingController(rootView: SmallPhone(screen: screen, width: width, height: height))
            : UIHostingController(rootView: screen)
    }

    /// wgpu tries out Metal's indirect command buffers when it opens a device, and takes nil for "this device has none".
    /// The Simulator's Metal ends the app at that call instead, so here it answers nil.
    private static func refuseCommandBuffers() {
        guard let device = MTLCreateSystemDefaultDevice(), let type = object_getClass(device),
              let method = class_getInstanceMethod(
                  type, NSSelectorFromString("newIndirectCommandBufferWithDescriptor:maxCommandCount:options:")) else { return }
        let none: @convention(block) (AnyObject, AnyObject, UInt, UInt) -> AnyObject? = { _, _, _, _ in nil }
        method_setImplementation(method, imp_implementationWithBlock(none))
    }

    /// A line in the page's log (run.sh), with the seconds since the app started.
    static func log(_ line: String) {
        fputs(String(format: "%6.1f s  %@\n", ProcessInfo.processInfo.systemUptime - started, line), stderr)
    }

    private static let started = ProcessInfo.processInfo.systemUptime

    @MainActor
    private static func show(_ name: String, in game: NativeGame) async {
        guard let page = allTourPages.first(where: { $0.name == name }) else {
            return finish(failed: "There is no page \"\(name)\".")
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
        // The game settles as its screen appears, and ignores orders until then.
        try? await Task.sleep(nanoseconds: 200_000_000)
        await game.wait { true }
        log("ready")
        await page.open(game)
        log("opened")
        guard await game.wait({ !game.busy && page.shown(game) }) else {
            return finish(failed: "The page never opened. Notice: \(game.snapshot?.notice ?? game.problem ?? "none").")
        }
        // The turn's summary leaves after 4 seconds, but not while a game moment covers it.
        await game.wait { game.summary.isEmpty || game.snapshot?.moment != nil }
        try? await Task.sleep(nanoseconds: (page.map ? 15 : 2) * 1_000_000_000) // the page slides in
        guard page.shown(game) else { return finish(failed: "The page closed again.") }
        guard GameFonts.missing.isEmpty else {
            return finish(failed: "Fonts did not load: \(GameFonts.missing.joined(separator: ", ")).")
        }
        finish(failed: nil)
    }

    private static var finished = false

    /// The first answer stands: a page that opened after the map failed is still a failure.
    private static func finish(failed reason: String?) {
        guard !finished else { return }
        finished = true
        log(reason ?? "shown")
        let folder = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        let file = folder.appendingPathComponent(reason == nil ? "shown" : "failed")
        try? Data((reason ?? "").utf8).write(to: file, options: .atomic)
    }
}

/// The map's paintings, which load for several seconds behind flat colours. The map does not say when they are in, but it
/// paints on threads of its own, and those then go quiet.
@MainActor
enum Paintings {
    /// Wait until those threads have been quiet for 2 seconds: `least` seconds at least, `most` at most.
    static func arrive(atLeast least: Double, atMost most: Double) async {
        let uptime = { ProcessInfo.processInfo.systemUptime }
        let start = uptime()
        var at = start
        var used = await painting()
        var quiet = 0
        var shares: [String] = []
        while uptime() - start < most, quiet < 4 || uptime() - start < least {
            try? await Task.sleep(nanoseconds: 500_000_000)
            let now = uptime()
            let total = await painting()
            let share = (total - used) / max(now - at, 0.001)
            at = now
            used = total
            quiet = share < 0.15 ? quiet + 1 : 0
            shares.append(String(Int(share * 100)))
        }
        ScreenTourScene.log("paintings \(quiet >= 4 ? "in" : "still coming"); % of a core each half second: "
            + shares.joined(separator: " "))
    }

    /// Seconds of work so far on every thread but the main one and the engine's, which draws the map.
    private static func painting() async -> Double {
        let engine: UInt64 = await withCheckedContinuation { done in
            EngineThread.shared.async { done.resume(returning: clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)) }
        }
        let main = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
        let all = clock_gettime_nsec_np(CLOCK_PROCESS_CPUTIME_ID)
        return (Double(all) - Double(engine) - Double(main)) / 1_000_000_000
    }
}

/// The screens at the size of a smaller phone, in the top left corner of this one.
private struct SmallPhone<Screen: View>: View {
    let screen: Screen
    let width: CGFloat
    let height: CGFloat

    var body: some View {
        GeometryReader { geo in
            // Less what the status bar and the keyboard take, so the page has the room the smaller phone would give it. The
            // keyboard itself stays at the bottom of the bigger phone: a gap above it is not the page's.
            screen.frame(width: width, height: height - (UIScreen.main.bounds.height - geo.size.height))
        }
    }
}
