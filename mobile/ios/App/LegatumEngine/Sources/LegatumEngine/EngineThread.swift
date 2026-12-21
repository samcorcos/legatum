import Foundation

/// The one thread the native game screens call the engine on (plans/native-client.md, Phase 2a).
///
/// The engine keeps its games in thread-local storage (`Game` is not `Send`), so every call that touches a game (the
/// session's `legatum_client_*`, the map's `legatum_map_*`) must come from the same thread, always. A serial
/// `DispatchQueue` does not promise one thread, so this is a `Thread` with its own run loop: work is queued on the
/// run loop in order, and the map's display link runs there too, so the map draws off the main thread and the
/// buttons stay responsive while a turn resolves.
final class EngineThread: NSObject {
    static let shared = EngineThread()

    private var runLoop: CFRunLoop?
    private let ready = DispatchSemaphore(value: 0)

    private override init() {
        super.init()
        let thread = Thread { [unowned self] in
            self.runLoop = CFRunLoopGetCurrent()
            // A port keeps the run loop waiting for work when it has nothing else to do.
            RunLoop.current.add(NSMachPort(), forMode: .default)
            self.ready.signal()
            while true {
                autoreleasepool {
                    _ = RunLoop.current.run(mode: .default, before: .distantFuture)
                }
            }
        }
        thread.name = "legatum-engine"
        thread.qualityOfService = .userInteractive
        // The engine used to run on the main thread (8 MB of stack); a secondary thread gets 512 KB by default.
        thread.stackSize = 16 << 20
        thread.start()
        ready.wait()
    }

    /// Run `work` on the engine thread, after everything queued before it.
    func async(_ work: @escaping () -> Void) {
        guard let runLoop else { return }
        CFRunLoopPerformBlock(runLoop, CFRunLoopMode.defaultMode.rawValue) {
            autoreleasepool { work() }
        }
        CFRunLoopWakeUp(runLoop)
    }
}
