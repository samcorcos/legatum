import AVFoundation
import Combine
import Foundation
import QuartzCore
import UIKit

// Sound on the native screens: the web's effects, battle and land sounds, and music (app/src/feel/sound.ts), from the same files and the same
// manifest (public/audio/manifest.json, bundled with the app), at the volumes Settings keeps
// (`NativeSettingsStore`). Feel calls `play` with the event name each haptic stands for, as the web's haptics.ts
// calls playSound. Main thread only.

/// One entry of the audio manifest: its file, the events it plays for, and for music when and for whom.
private struct SoundManifestEntry: Codable {
    let file: String
    let events: [String]
    let mood: String?
    let peoples: [String]?
    let eras: [Int]?
}

/// What the music is for (`MusicChoice` in crates/client/src/music.rs): the title, or a people at Peace or at War in
/// an era. The session's snapshot carries the game's.
struct MusicChoice: Codable, Equatable {
    let mood: String
    let people: String?
    let era: Int

    static let title = MusicChoice(mood: "title", people: nil, era: 1)
}

/// What plays now (`Playing` in crates/client/src/music.rs).
private struct MusicPlaying: Codable {
    let choice: MusicChoice
    let track: String?
}

/// One question to the engine's `music_call`: what plays when the screens ask for `choose`, or with none, now that the
/// track has run out.
private struct MusicCall: Encodable {
    let tracks: [SoundManifestEntry]
    let playing: MusicPlaying?
    let choose: MusicChoice?
    let random: Double
}

final class NativeSound {
    static let shared = NativeSound()

    private let root: URL?
    /// Event name to file, for the one-shots (`SOUND_FILES`).
    private let effectFiles: [String: String]
    private let music: [SoundManifestEntry]
    /// The one-shots playing, oldest first: at most `maxVoices`, and a new one takes the oldest one's place.
    private var voices: [(file: String, player: AVAudioPlayer)] = []
    /// Players that have finished, ready to play their file again.
    private var idle: [String: [AVAudioPlayer]] = [:]
    /// The turn's battle sounds, playing or still to come, each with its own level.
    private var battle: [(gain: Float, player: AVAudioPlayer)] = []
    /// Which fights `battle` is for: sounds made ready for older ones are dropped.
    private var battleTurn = 0
    private let battleQueue = DispatchQueue(label: "battle sounds", qos: .userInitiated)
    /// The land or sea loop the map asks for ("" for none), and the one playing.
    private var landWanted = ""
    private var land: (file: String, player: AVAudioPlayer)?
    /// A film has the sound: the music fades out under it.
    private var film = false
    private var effectsGain = NativeSettingsStore.shared.effectsGain
    /// The music the screens ask for; `playing` follows it, once two tracks have finished crossing.
    private var wanted: MusicChoice?
    private var playing: MusicPlaying?
    /// The player of `playing`'s track; nil in the silence after a track ran out.
    private var track: AVAudioPlayer?
    /// The track fading out under it (`crossed` ends the fade).
    private var leaving: (file: String, player: AVAudioPlayer)?
    private var crossing: DispatchWorkItem?
    /// Where each track was left, so it goes on from there when it is chosen again, as the web's do.
    private var places: [String: TimeInterval] = [:]
    private var gap: DispatchWorkItem?
    /// A call or an alarm has the sound: nothing starts until it ends, or the app comes back.
    private var interrupted = false
    private var musicGain = NativeSettingsStore.shared.musicGain
    private let delegate = SoundTrackEnd()
    private var settingsWatch: AnyCancellable?
    private var observers: [NSObjectProtocol] = []

    /// The web's fade between tracks and silence after one, in seconds (`MUSIC_FADE_S`, `MUSIC_GAP_MS`).
    private static let fade: TimeInterval = 3
    private static let silence: TimeInterval = 4
    /// `MAX_VOICES` and `STEAL_FADE_S`.
    private static let maxVoices = 4
    private static let stealFade: TimeInterval = 0.015
    /// `AMBIENCE_FADE_S` and `AMBIENCE_LEVEL`.
    private static let landFade: TimeInterval = 2
    private static let landLevel: Float = 0.5

    /// The player's own audio (a podcast, their music) is playing: the game's music yields to it.
    private var yields: Bool { AVAudioSession.sharedInstance().secondaryAudioShouldBeSilencedHint }

    private init() {
        let root = Bundle.main.url(forResource: "public", withExtension: nil)?.appendingPathComponent("audio")
        self.root = root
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
        // A track the app has no file for is never chosen.
        music = entries.filter { entry in
            guard entry.mood != nil, let root else { return false }
            return FileManager.default.fileExists(atPath: root.appendingPathComponent(entry.file).path)
        }
        takeSession()
        delegate.onEnd = { [weak self] in self?.trackEnded($0) }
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
            case .begin?: self?.pauseMusic()
            case .end?: self?.resumeMusic()
            default: break
            }
            self?.followLand()
        })
        observers.append(center.addObserver(forName: AVAudioSession.interruptionNotification,
                                            object: session, queue: .main) { [weak self] note in
            let raw = note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt
            switch raw.flatMap(AVAudioSession.InterruptionType.init(rawValue:)) {
            case .began?:
                // iOS 15 also reports, once the app is back, that it was suspended: no end follows, and the music has
                // already come back.
                let reason = note.userInfo?[AVAudioSessionInterruptionReasonKey] as? UInt
                guard reason != AVAudioSession.InterruptionReason.appWasSuspended.rawValue else { return }
                self?.interrupted = true
                self?.pauseMusic()
                self?.hush()
            case .ended?:
                self?.interrupted = false
                self?.resumeMusic()
                self?.followLand()
            default: break
            }
        })
        observers.append(center.addObserver(forName: UIApplication.didEnterBackgroundNotification,
                                            object: nil, queue: .main) { [weak self] _ in
            self?.pauseMusic()
            self?.hush()
        })
        observers.append(center.addObserver(forName: UIApplication.didBecomeActiveNotification,
                                            object: nil, queue: .main) { [weak self] _ in
            self?.appReturned()
        })
    }

    /// Play alongside other apps' audio, and stay silent with the ringer switch off, as a game should. Live game
    /// feedback, which needs the microphone, gives the session back here.
    func takeSession() {
        try? AVAudioSession.sharedInstance().setCategory(.ambient)
        resumeMusic()
        followLand()
    }

    // MARK: Effects

    /// Play the effect for a feel event ("select", "commit", "sting.major"...), if sound is on.
    func play(_ event: String) {
        // Read afresh: Settings plays one as its slider is let go, before `volumeChanged` has run.
        let gain = NativeSettingsStore.shared.effectsGain
        guard gain > 0, let file = effectFiles[event], let url = root?.appendingPathComponent(file) else { return }
        for voice in voices where !voice.player.isPlaying { idle[voice.file, default: []].append(voice.player) }
        voices.removeAll { !$0.player.isPlaying }
        guard let player = idle[file]?.popLast() ?? (try? AVAudioPlayer(contentsOf: url)) else { return }
        while voices.count >= Self.maxVoices {
            // A short fade, not a click.
            let oldest = voices.removeFirst().player
            oldest.setVolume(0, fadeDuration: Self.stealFade)
            DispatchQueue.main.asyncAfter(deadline: .now() + 2 * Self.stealFade) { oldest.stop() }
        }
        voices.append((file, player))
        player.volume = gain
        player.currentTime = 0
        player.play()
    }

    // MARK: The map

    // Which sounds, and when, is the engine's choice (crates/native/src/sound.rs); this only plays them.

    /// What the map asks to hear, asked at time `asked`.
    func hear(_ sounds: MapSounds, asked: CFTimeInterval) {
        if let battle = sounds.battle { playBattle(battle, asked: asked) }
        if let land = sounds.land {
            landWanted = land
            followLand()
        }
    }

    /// The game on the map was let go: its fights and its land fall silent.
    func stopMap() {
        stopBattle()
        landWanted = ""
        followLand()
    }

    /// Schedule the fights' sounds. The players are made off the main thread: a turn has up to ten.
    private func playBattle(_ sounds: [BattleSound], asked: CFTimeInterval) {
        stopBattle()
        guard effectsGain > 0, !interrupted, !sounds.isEmpty, let root,
              UIApplication.shared.applicationState != .background else { return }
        let turn = battleTurn
        battleQueue.async {
            let made = sounds.compactMap { sound -> (BattleSound, AVAudioPlayer)? in
                guard let player = try? AVAudioPlayer(contentsOf: root.appendingPathComponent(sound.file)) else { return nil }
                if sound.rate != 1 {
                    player.enableRate = true
                    player.rate = Float(sound.rate)
                }
                player.prepareToPlay()
                return (sound, player)
            }
            DispatchQueue.main.async { [weak self] in
                guard let self, self.battleTurn == turn else { return }
                let late = CACurrentMediaTime() - asked
                for (sound, player) in made {
                    let gain = Float(sound.gain)
                    player.volume = min(1, gain * self.effectsGain)
                    let wait = sound.delay - late
                    if wait > 0 { player.play(atTime: player.deviceCurrentTime + wait) } else { player.play() }
                    self.battle.append((gain, player))
                }
            }
        }
    }

    private func stopBattle() {
        battleTurn += 1
        for sound in battle { sound.player.stop() }
        battle = []
    }

    /// Off screen or interrupted: the fights are not picked up again, the land is.
    private func hush() {
        stopBattle()
        followLand()
    }

    /// The land loop follows what the map asks for, one crossing into the next. Like the music, it yields to the
    /// player's own audio.
    private func followLand() {
        let heard = effectsGain > 0 && !interrupted && !yields && UIApplication.shared.applicationState != .background
        let want = heard ? landWanted : ""
        guard want != land?.file ?? "" else { return }
        if let old = land?.player {
            land = nil
            old.setVolume(0, fadeDuration: Self.landFade)
            DispatchQueue.main.asyncAfter(deadline: .now() + Self.landFade) { old.stop() }
        }
        guard !want.isEmpty, let url = root?.appendingPathComponent(want),
              let player = try? AVAudioPlayer(contentsOf: url) else { return }
        player.numberOfLoops = -1
        player.volume = 0
        player.play()
        player.setVolume(effectsGain * Self.landLevel, fadeDuration: Self.landFade)
        land = (want, player)
    }

    // MARK: Music

    // Which track plays is the engine's choice (crates/client/src/music.rs); this only plays it.

    /// Play the music for `choice` (nil: no game on screen yet, so nothing changes). The same mood and people carry on
    /// with their track. While two tracks cross, a new choice waits: the last one asked for is taken when they have,
    /// so quick turns of War and Peace never pile up tracks.
    func playMusic(_ choice: MusicChoice?) {
        guard let choice else { return }
        wanted = choice
        followWanted()
    }

    /// Off the native screens: silence, and nothing left to resume.
    func stopMusic() {
        gap?.cancel()
        gap = nil
        crossing?.cancel()
        crossing = nil
        leaving?.player.stop()
        leaving = nil
        track?.stop()
        track = nil
        places = [:]
        wanted = nil
        playing = nil
    }

    /// A film owns the sound: the music fades out while it plays, and back in after. Asking twice changes nothing.
    func filmPlaying(_ on: Bool) {
        guard film != on else { return }
        film = on
        guard on else {
            if let track, track.isPlaying {
                track.setVolume(musicGain, fadeDuration: Self.fade) // Skipped before it had faded out.
            } else {
                resumeMusic()
            }
            return
        }
        track?.setVolume(0, fadeDuration: 0.5)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [weak self] in
            guard let self, self.film else { return }
            self.pauseMusic()
        }
    }

    private func followWanted() {
        guard crossing == nil, let wanted, wanted != playing?.choice, let next = ask(wanted) else { return }
        let last = playing?.track
        playing = next
        if next.track != last { start(next.track, instead: last, fadingIn: true) }
    }

    /// What plays for `choice`, or with none after the track that ran out. Nil if the engine did not answer: what plays
    /// now goes on.
    private func ask(_ choice: MusicChoice?) -> MusicPlaying? {
        let call = MusicCall(tracks: music, playing: playing, choose: choice, random: Double.random(in: 0..<1))
        guard let text = try? JSONEncoder().encode(call),
              let request = try? JSONSerialization.data(
                withJSONObject: ["m": "music_call", "a": [String(decoding: text, as: UTF8.self)]]) else { return nil }
        let answer = LegatumEngine.call(String(decoding: request, as: UTF8.self))
        guard let object = try? JSONSerialization.jsonObject(with: Data(answer.utf8)) as? [String: Any],
              let value = object["v"] as? String else { return nil }
        return try? JSONDecoder().decode(MusicPlaying.self, from: Data(value.utf8))
    }

    /// Music may be heard: it is turned up, the app is on screen and nothing else has the sound.
    private var audible: Bool {
        musicGain > 0 && !film && !interrupted && !yields && UIApplication.shared.applicationState != .background
    }

    /// Put `file` on, crossing over from the track `last` if one plays.
    private func start(_ file: String?, instead last: String?, fadingIn: Bool) {
        gap?.cancel()
        gap = nil
        let old = track
        track = nil
        if let file, let url = root?.appendingPathComponent(file), let player = try? AVAudioPlayer(contentsOf: url) {
            player.delegate = delegate
            player.currentTime = places[file] ?? 0
            track = player
        }
        if let old, let last {
            if old.isPlaying {
                old.setVolume(0, fadeDuration: Self.fade)
                leaving = (last, old)
                let work = DispatchWorkItem { [weak self] in self?.crossed() }
                crossing = work
                DispatchQueue.main.asyncAfter(deadline: .now() + Self.fade, execute: work)
            } else {
                places[last] = old.currentTime
            }
        }
        if file != nil, track == nil {
            nextAfterSilence() // The file does not play: on to another.
        } else if audible {
            sound(fadingIn: fadingIn)
        }
    }

    /// The old track has faded out: stop it where it is, and take the choice that waited.
    private func crossed() {
        crossing?.cancel()
        crossing = nil
        if let leaving {
            places[leaving.file] = leaving.player.currentTime
            leaving.player.stop()
        }
        leaving = nil
        followWanted()
    }

    private func sound(fadingIn: Bool) {
        guard let track else { return }
        track.volume = fadingIn ? 0 : musicGain
        track.play()
        if fadingIn { track.setVolume(musicGain, fadeDuration: Self.fade) }
    }

    /// Quiet at once, keeping the place: an interruption, the player's own audio, the app off screen, or music off.
    private func pauseMusic() {
        track?.pause()
        crossed()
    }

    /// Carry on after an interruption, the app's return, or the player's own audio stopping: only when music is wanted
    /// and nothing of the player's is playing.
    private func resumeMusic() {
        guard let track, !track.isPlaying, audible else { return }
        sound(fadingIn: true)
    }

    /// The track ran out.
    private func trackEnded(_ player: AVAudioPlayer) {
        guard player === track, let file = playing?.track else { return }
        places[file] = nil
        track = nil
        nextAfterSilence()
    }

    private func nextAfterSilence() {
        let work = DispatchWorkItem { [weak self] in
            guard let self, let next = self.ask(nil) else { return }
            self.playing = next
            self.start(next.track, instead: nil, fadingIn: false)
        }
        gap = work
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.silence, execute: work)
    }

    /// Not every interruption reports its end, so the app's return ends one too, unless a call still has the sound: then
    /// the session cannot start, and the music waits for the call's end or the next return.
    private func appReturned() {
        if interrupted {
            guard (try? AVAudioSession.sharedInstance().setActive(true)) != nil else { return }
            interrupted = false
        }
        resumeMusic()
        followLand()
    }

    private func volumeChanged() {
        let effects = NativeSettingsStore.shared.effectsGain
        if effects != effectsGain {
            effectsGain = effects
            if effects == 0 {
                for voice in voices { voice.player.stop() }
                stopBattle()
            }
            for sound in battle { sound.player.volume = min(1, sound.gain * effects) }
            if effects > 0 { land?.player.setVolume(effects * Self.landLevel, fadeDuration: 0.05) }
            followLand()
        }
        let gain = NativeSettingsStore.shared.musicGain
        guard gain != musicGain else { return }
        musicGain = gain
        if gain == 0 {
            pauseMusic()
        } else if let track, track.isPlaying {
            track.setVolume(gain, fadeDuration: 0.05) // No crackle under a dragged slider.
        } else if audible {
            sound(fadingIn: true)
        }
    }
}

/// Tells `NativeSound` a music track ended (AVAudioPlayer's delegate must be an NSObject).
private final class SoundTrackEnd: NSObject, AVAudioPlayerDelegate {
    var onEnd: ((AVAudioPlayer) -> Void)?

    func audioPlayerDidFinishPlaying(_ player: AVAudioPlayer, successfully flag: Bool) {
        DispatchQueue.main.async { self.onEnd?(player) }
    }
}
