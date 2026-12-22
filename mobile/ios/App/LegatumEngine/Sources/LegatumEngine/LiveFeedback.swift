import AVFoundation
import Foundation
import Speech
import SwiftUI
import UIKit

/// Live game feedback (#1888, the web's `app/src/liveFeedback.ts`) on the native game screens: while it is on, the
/// phone turns what the player says into text, and each finished line goes to the game (`legatum_client_add_note`),
/// which keeps it in its saves and sends it with its uploaded record. Only text is kept: no audio is stored or sent
/// by the game. Speech is recognized on the phone where it can be (`supportsOnDeviceRecognition`), else by Apple.
///
/// The player turns it on per game from the game menu; the first time, the menu asks once (`LiveFeedback.consent`).
/// Main thread only.
final class LiveFeedback: ObservableObject {
    enum Status: Equatable {
        case off
        /// Asking for the microphone, or starting it.
        case starting
        case listening
        /// The app left the screen: it starts again when the app comes back.
        case paused
        /// It stopped and needs the player (permission refused, no microphone): what to do, in plain words.
        case problem(String)
    }

    /// The player's consent line, shown the first time they turn it on (the web's `LIVE_FEEDBACK_CONSENT_TEXT`).
    static let consent = "While you play, what you say is turned into text, on your phone or on Apple's servers. "
        + "Legatum keeps only the text and sends it with your game, to help us improve Legatum. "
        + "Nearby voices can be picked up."
    /// The reason shown when the player has not allowed the microphone or speech recognition: the menu then offers
    /// Open Settings instead of Try again.
    static let refused = "Allow Microphone and Speech Recognition for Legatum in Settings."
    /// The one line the game shows when listening stops by itself.
    static let stoppedNotice = "Listening stopped. Open the menu to try again."

    /// The game's notice for why listening is off: a refused permission never "stopped", it never started.
    static func notice(for why: String) -> String {
        why == refused ? refused : stoppedNotice
    }
    private static let consentKey = "legatum.liveFeedbackConsented"

    /// On for this game (saved with it).
    @Published private(set) var on = false
    @Published private(set) var status: Status = .off
    /// Notes this game has kept, for Delete my last note.
    @Published private(set) var notes = 0
    /// The last note's text, shown above Delete my last note.
    @Published private(set) var lastNote: String?
    /// Goes up each time a note is kept, so the microphone can pulse once (never on Continue or a delete).
    @Published private(set) var kept = 0
    /// The consent question is showing.
    @Published var asking = false

    /// Wired by the game: tell the game the switch changed, keep one line, take back the last.
    var persist: ((Bool) -> Void)?
    var keep: ((String) -> Void)?
    var dropLast: (() -> Void)?
    /// Listening stopped by itself: the game says so once.
    var onStopped: ((String) -> Void)?
    /// Listening started (again), so a notice about it stopping is out of date.
    var onListening: (() -> Void)?

    private var listener: SpeechListener?

    var consented: Bool { UserDefaults.standard.bool(forKey: Self.consentKey) }

    /// The menu's switch. Turning it on asks once before the first time.
    func toggle() {
        if on {
            turnOff()
        } else if consented {
            turnOn()
        } else {
            asking = true
        }
    }

    /// The player said no to the consent line.
    func decline() {
        asking = false
    }

    /// The player agreed to the consent line.
    func agree() {
        UserDefaults.standard.set(true, forKey: Self.consentKey)
        asking = false
        turnOn()
    }

    func turnOn() {
        guard !on else { return }
        on = true
        persist?(true)
        start()
    }

    func turnOff() {
        on = false
        persist?(false)
        stop()
    }

    /// A game opened: its own switch and notes (Continue brings back a game that had it on).
    func opened(on wasOn: Bool, notes: Int, last: String?) {
        stop()
        self.notes = notes
        lastNote = last
        on = false
        guard wasOn else { return }
        if consented {
            on = true
            start()
        } else {
            // A game saved with it on elsewhere: this phone asks first.
            persist?(false)
            asking = true
        }
    }

    /// The game closed: stop listening, keep nothing for the next game.
    func closed() {
        stop()
        on = false
        notes = 0
        lastNote = nil
    }

    /// The game's count of notes and the last one's text, after a note was kept or deleted.
    func counted(_ notes: Int, last: String?) {
        if notes > self.notes {
            kept += 1
            Feel.select()
        }
        self.notes = notes
        lastNote = last
    }

    /// Open the phone's Settings for Legatum (after the microphone or speech recognition was refused).
    func openSettings() {
        guard let url = URL(string: UIApplication.openSettingsURLString) else { return }
        UIApplication.shared.open(url)
    }

    /// The app left the screen or came back: iOS stops the microphone in the background.
    func setPaused(_ paused: Bool) {
        guard on else { return }
        if paused {
            if case .problem = status { return }
            listener?.stop()
            listener = nil
            status = .paused
        } else if status == .paused {
            start()
        }
    }

    /// Try again after a problem (the menu's switch also does).
    func retry() {
        guard on else { return }
        start()
    }

    private func start() {
        listener?.stop()
        status = .starting
        let listener = SpeechListener()
        listener.onStatus = { [weak self, weak listener] status in
            guard let self, let listener, self.listener === listener, self.status != status else { return }
            self.status = status
            if case .problem(let why) = status { self.onStopped?(why) }
            if status == .listening { self.onListening?() }
        }
        listener.onLine = { [weak self] line in self?.keep?(line) }
        self.listener = listener
        listener.start()
    }

    private func stop() {
        listener?.stop()
        listener = nil
        status = .off
    }
}

// MARK: Views

/// The top bar's small sign that the game is listening: a red microphone only while it hears, grey while it starts
/// or waits, and a grey crossed-out one when it stopped (a tap tries again; the game menu says why). It pulses once
/// when a note is kept. Nothing while it is off.
struct FeedbackIndicator: View {
    @ObservedObject var feedback: LiveFeedback
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var pulse = false

    private var stopped: String? {
        if case .problem(let why) = feedback.status { return why }
        return nil
    }

    private var look: (symbol: String, colour: Color, label: String) {
        switch feedback.status {
        case .listening: return ("mic.fill", Atlas.bad, "Listening for your feedback")
        case .problem(let why): return ("mic.slash", Atlas.muted, LiveFeedback.notice(for: why))
        case .paused: return ("mic", Atlas.muted, "Live game feedback is paused")
        default: return ("mic", Atlas.muted, "Live game feedback is starting")
        }
    }

    var body: some View {
        if feedback.on {
            Button {
                guard let why = stopped else { return }
                if why == LiveFeedback.refused {
                    feedback.openSettings()
                } else {
                    feedback.retry()
                }
            } label: {
                Image(systemName: look.symbol)
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundColor(look.colour)
                    .scaleEffect(pulse ? 1.25 : 1)
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .allowsHitTesting(stopped != nil)
            .accessibilityLabel(look.label)
            .onChange(of: feedback.kept) { _ in
                guard !reduceMotion else { return }
                withAnimation(.easeOut(duration: 0.15)) { pulse = true }
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) {
                    withAnimation(.easeIn(duration: 0.15)) { pulse = false }
                }
            }
        }
    }
}

/// The game menu's Live game feedback items: the switch, Delete my last note, and why it stopped.
struct FeedbackMenuItems: View {
    @ObservedObject var feedback: LiveFeedback

    /// The menu's rows, for a Section the menu gives them (beside Settings).
    var body: some View {
        Group {
            Toggle("Live game feedback", isOn: Binding(get: { feedback.on }, set: { _ in feedback.toggle() }))
            if feedback.on, feedback.notes > 0 {
                if let last = feedback.lastNote {
                    Text("“\(Self.clipped(last))”")
                        .foregroundColor(Atlas.muted)
                }
                Button("Delete my last note", role: .destructive) { feedback.dropLast?() }
            }
            if feedback.on, case .problem(let why) = feedback.status {
                Text(why)
                if why == LiveFeedback.refused {
                    Button("Open Settings") { feedback.openSettings() }
                } else {
                    Button("Try again") { feedback.retry() }
                }
            }
        }
    }
}

extension FeedbackMenuItems {
    /// The last note as the menu shows it: about 40 characters, then "…".
    static func clipped(_ text: String) -> String {
        text.count <= 40 ? text : String(text.prefix(39)).trimmingCharacters(in: .whitespaces) + "…"
    }
}

/// The consent line, asked the first time the player turns live game feedback on.
struct FeedbackConsent: ViewModifier {
    @ObservedObject var feedback: LiveFeedback

    func body(content: Content) -> some View {
        content.alert("Live game feedback", isPresented: $feedback.asking) {
            Button("Start listening") { feedback.agree() }
            Button("Cancel", role: .cancel) { feedback.decline() }
        } message: {
            Text(LiveFeedback.consent)
        }
    }
}

/// Continuous dictation: the microphone feeds one recognition at a time, and a line is finished when the player
/// pauses (`pause` seconds with no new words) or the recognizer ends its own. Then the next recognition starts at
/// once, with the microphone still running. Callbacks come on the main thread.
private final class SpeechListener {
    var onStatus: ((LiveFeedback.Status) -> Void)?
    var onLine: ((String) -> Void)?

    private let recognizer = SFSpeechRecognizer(locale: Locale(identifier: "en-US"))
    private let audio = AVAudioEngine()
    private var request: SFSpeechAudioBufferRecognitionRequest?
    private var task: SFSpeechRecognitionTask?
    /// The words heard in the current line so far.
    private var heard = ""
    private var finishLine: DispatchWorkItem?
    private var stopped = false
    /// Recognitions that failed at once, in a row; after a few the listener gives up and says so. A recognition
    /// that ends after a long silence is not a failure.
    private var failures = 0
    private var lineStarted = Date()
    /// What `stop` has to undo.
    private var tapped = false
    private var activated = false
    private let pause: TimeInterval = 1.6

    func start() {
        SFSpeechRecognizer.requestAuthorization { [weak self] speech in
            AVAudioSession.sharedInstance().requestRecordPermission { mic in
                DispatchQueue.main.async {
                    guard let self, !self.stopped else { return }
                    guard speech == .authorized, mic else {
                        self.onStatus?(.problem(LiveFeedback.refused))
                        return
                    }
                    self.startAudio()
                }
            }
        }
    }

    func stop() {
        stopped = true
        finishLine?.cancel()
        finishLine = nil
        task?.cancel()
        task = nil
        request = nil
        if audio.isRunning {
            audio.stop()
        }
        releaseSession()
    }

    /// Give the microphone and the audio session back, also when listening could not start.
    private func releaseSession() {
        if tapped {
            audio.inputNode.removeTap(onBus: 0)
            tapped = false
        }
        if activated {
            // Not deactivated: that would stop the game's music, which shares the session.
            NativeSound.shared.takeSession()
            activated = false
        }
    }

    private func startAudio() {
        guard let recognizer, recognizer.isAvailable else {
            onStatus?(.problem("Speech recognition is not available right now."))
            return
        }
        do {
            let session = AVAudioSession.sharedInstance()
            try session.setCategory(.playAndRecord, mode: .default, options: [.mixWithOthers, .defaultToSpeaker, .allowBluetooth])
            activated = true
            try session.setActive(true, options: .notifyOthersOnDeactivation)
            let input = audio.inputNode
            let format = input.outputFormat(forBus: 0)
            guard format.channelCount > 0, format.sampleRate > 0 else {
                releaseSession()
                onStatus?(.problem("No microphone was found."))
                return
            }
            input.removeTap(onBus: 0)
            // The tap runs on an audio thread; `request` is swapped on the main thread between lines, and a buffer
            // that reaches the old one is simply not heard.
            input.installTap(onBus: 0, bufferSize: 1024, format: format) { [weak self] buffer, _ in
                self?.current?.append(buffer)
            }
            tapped = true
            audio.prepare()
            try audio.start()
        } catch {
            releaseSession()
            onStatus?(.problem("The microphone could not start."))
            return
        }
        beginLine()
    }

    /// The request buffers go to, read on the audio thread.
    private var current: SFSpeechAudioBufferRecognitionRequest? {
        lock.lock()
        defer { lock.unlock() }
        return shared
    }
    private let lock = NSLock()
    private var shared: SFSpeechAudioBufferRecognitionRequest?

    private func setCurrent(_ request: SFSpeechAudioBufferRecognitionRequest?) {
        lock.lock()
        shared = request
        lock.unlock()
        self.request = request
    }

    private func beginLine() {
        guard !stopped, let recognizer else { return }
        heard = ""
        lineStarted = Date()
        let request = SFSpeechAudioBufferRecognitionRequest()
        request.shouldReportPartialResults = true
        if recognizer.supportsOnDeviceRecognition {
            request.requiresOnDeviceRecognition = true
        }
        if #available(iOS 16.0, *) {
            request.addsPunctuation = true
        }
        setCurrent(request)
        task = recognizer.recognitionTask(with: request) { [weak self] result, error in
            DispatchQueue.main.async {
                guard let self, !self.stopped, self.request === request else { return }
                if let result {
                    self.failures = 0
                    self.heard = result.bestTranscription.formattedString
                    self.onStatus?(.listening)
                    if result.isFinal {
                        self.endLine()
                        return
                    }
                    self.waitForPause()
                }
                if error != nil, result?.isFinal != true {
                    // Silence ends a recognition with an error too; anything heard is still a line.
                    let atOnce = self.heard.isEmpty && Date().timeIntervalSince(self.lineStarted) < 2
                    self.failures = atOnce ? self.failures + 1 : 0
                    if self.failures >= 5 {
                        self.onStatus?(.problem("Listening stopped."))
                        self.stop()
                        return
                    }
                    self.endLine()
                }
            }
        }
        onStatus?(.listening)
    }

    /// Finish the line once the player has paused.
    private func waitForPause() {
        finishLine?.cancel()
        let finish = DispatchWorkItem { [weak self] in self?.request?.endAudio() }
        finishLine = finish
        DispatchQueue.main.asyncAfter(deadline: .now() + pause, execute: finish)
    }

    /// Hand over what was heard and listen for the next line.
    private func endLine() {
        finishLine?.cancel()
        finishLine = nil
        let line = heard.trimmingCharacters(in: .whitespacesAndNewlines)
        heard = ""
        task?.cancel()
        task = nil
        setCurrent(nil)
        if !line.isEmpty { onLine?(line) }
        // After a run of failures, wait a moment rather than spin.
        let delay: TimeInterval = failures > 0 ? 1 : 0
        DispatchQueue.main.asyncAfter(deadline: .now() + delay) { [weak self] in self?.beginLine() }
    }
}
