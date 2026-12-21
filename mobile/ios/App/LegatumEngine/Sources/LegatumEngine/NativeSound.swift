import AVFoundation
import Combine
import Foundation
import UIKit

// Sound on the native screens: the web's effects and music (app/src/feel/sound.ts), from the same files and the same
// manifest (public/audio/manifest.json, bundled with the app), at the volumes Settings keeps
// (`NativeSettingsStore`). Feel calls `play` with the event name each haptic stands for, as the web's haptics.ts
// calls playSound. Main thread only.

/// One entry of the audio manifest: its file, the events it plays for, and for music when and for whom.
private struct SoundManifestEntry: Decodable {
    let file: String
    let events: [String]
    let mood: String?
    let peoples: [String]?
    let eras: [Int]?
}

final class NativeSound {
    static let shared = NativeSound()

    private let root: URL?
    /// Event name to file, for the one-shots (`SOUND_FILES`).
    private let effectFiles: [String: String]
    private let music: [SoundManifestEntry]
    /// Players for each effect file; a busy one is never cut off, a second voice is made (at most four).
    private var voices: [String: [AVAudioPlayer]] = [:]
    private var track: AVAudioPlayer?
    private var trackFile: String?
    private var pool: [String] = []
    private var gap: DispatchWorkItem?
    private let delegate = SoundTrackEnd()
    private var settingsWatch: AnyCancellable?
    private var observers: [NSObjectProtocol] = []

    /// The player's own audio (a podcast, their music) is playing: the game's music yields to it.
    private var yields: Bool { AVAudioSession.sharedInstance().secondaryAudioShouldBeSilencedHint }

    private init() {
        root = Bundle.main.url(forResource: "public", withExtension: nil)?.appendingPathComponent("audio")
        var entries: [SoundManifestEntry] = []
        if let root, let data = try? Data(contentsOf: root.appendingPathComponent("manifest.json")) {
            entries = (try? JSONDecoder().decode([SoundManifestEntry].self, from: data)) ?? []
        }
        var effects: [String: String] = [:]
        for entry in entries {
            for event in entry.events where !event.contains(":") {
                effects[event] = entry.file
            }
        }
        effectFiles = effects
        music = entries.filter { $0.mood != nil }
        // Play alongside other apps' audio, and stay silent with the ringer switch off, as a game should.
        try? AVAudioSession.sharedInstance().setCategory(.ambient)
        delegate.onEnd = { [weak self] in self?.trackEnded() }
        settingsWatch = NativeSettingsStore.shared.objectWillChange.sink { [weak self] _ in
            // The store publishes before it changes: read it on the next pass.
            DispatchQueue.main.async { self?.volumeChanged() }
        }
        let center = NotificationCenter.default
        let session = AVAudioSession.sharedInstance()
        observers.append(center.addObserver(forName: AVAudioSession.silenceSecondaryAudioHintNotification,
                                            object: session, queue: .main) { [weak self] note in
            let raw = note.userInfo?[AVAudioSessionSilenceSecondaryAudioHintTypeKey] as? UInt
            switch raw.flatMap(AVAudioSession.SilenceSecondaryAudioHintType.init(rawValue:)) {
            case .begin?: self?.track?.pause()
            case .end?: self?.resumeMusic()
            default: break
            }
        })
        observers.append(center.addObserver(forName: AVAudioSession.interruptionNotification,
                                            object: session, queue: .main) { [weak self] note in
            let raw = note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt
            if raw.flatMap(AVAudioSession.InterruptionType.init(rawValue:)) == .ended { self?.resumeMusic() }
        })
        observers.append(center.addObserver(forName: UIApplication.didBecomeActiveNotification,
                                            object: nil, queue: .main) { [weak self] _ in
            self?.resumeMusic()
        })
    }

    /// Carry on with the music after an interruption, the app's return, or the player's own audio stopping: only
    /// when music is wanted and nothing of the player's is playing.
    private func resumeMusic() {
        guard let track, !track.isPlaying, NativeSettingsStore.shared.musicGain > 0, !yields else { return }
        track.volume = NativeSettingsStore.shared.musicGain
        track.play()
    }

    // MARK: Effects

    /// Play the effect for a feel event ("select", "commit", "turnResolved"...), if sound is on.
    func play(_ event: String) {
        let gain = NativeSettingsStore.shared.effectsGain
        guard gain > 0, let file = effectFiles[event], let url = root?.appendingPathComponent(file) else { return }
        var players = voices[file] ?? []
        let player: AVAudioPlayer
        if let idle = players.first(where: { !$0.isPlaying }) {
            player = idle
        } else if players.count < 4, let made = try? AVAudioPlayer(contentsOf: url) {
            made.prepareToPlay()
            players.append(made)
            voices[file] = players
            player = made
        } else {
            return
        }
        player.volume = gain
        player.currentTime = 0
        player.play()
    }

    // MARK: Music

    /// The tracks for the title, or for a people at peace (TS `musicPool`, the first era; war music is still to
    /// come on these screens): the people's own first, then the pieces every people shares.
    private func musicPool(people: String?) -> [String] {
        guard let people else {
            return music.first { $0.events.contains("music:atlas") }.map { [$0.file] } ?? []
        }
        let now = { (e: SoundManifestEntry) in e.eras.map { $0.count == 2 && 1 >= $0[0] && 1 <= $0[1] } ?? true }
        let peace = music.filter { $0.mood == "peace" }
        let own = peace
            .filter { $0.peoples?.contains(people) == true }
            .sorted { ($0.peoples?.firstIndex(of: people) ?? 0) < ($1.peoples?.firstIndex(of: people) ?? 0) }
        let ownFiles = own.enumerated().filter { $0.offset == 0 || now($0.element) }.map { $0.element.file }
        let shared = peace.filter { ($0.peoples ?? []).isEmpty && now($0) }.map { $0.file }
        return ownFiles + shared
    }

    /// Play the title's music (`people` nil) or a people's; carries on if that music is already playing.
    func playMusic(people: String?) {
        let next = musicPool(people: people)
        guard next != pool || track == nil else { return }
        pool = next
        startTrack(after: nil)
    }

    func stopMusic() {
        gap?.cancel()
        track?.stop()
        track = nil
        trackFile = nil
        pool = []
    }

    private func startTrack(after last: String?) {
        gap?.cancel()
        track?.stop()
        track = nil
        let rest = pool.count > 1 ? pool.filter { $0 != last } : pool
        guard let file = rest.randomElement(), let url = root?.appendingPathComponent(file),
              let player = try? AVAudioPlayer(contentsOf: url) else { return }
        player.delegate = delegate
        player.volume = NativeSettingsStore.shared.musicGain
        trackFile = file
        track = player
        if player.volume > 0, !yields { player.play() }
    }

    /// A track ended: another from the pool after a short silence (`MUSIC_GAP_MS`).
    private func trackEnded() {
        let last = trackFile
        track = nil
        let work = DispatchWorkItem { [weak self] in self?.startTrack(after: last) }
        gap = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 4, execute: work)
    }

    private func volumeChanged() {
        guard let track else { return }
        let gain = NativeSettingsStore.shared.musicGain
        track.volume = gain
        if gain > 0, !track.isPlaying, !yields { track.play() }
        if gain == 0, track.isPlaying { track.pause() }
    }
}

/// Tells `NativeSound` a music track ended (AVAudioPlayer's delegate must be an NSObject).
private final class SoundTrackEnd: NSObject, AVAudioPlayerDelegate {
    var onEnd: (() -> Void)?

    func audioPlayerDidFinishPlaying(_ player: AVAudioPlayer, successfully flag: Bool) {
        DispatchQueue.main.async { self.onEnd?() }
    }
}
