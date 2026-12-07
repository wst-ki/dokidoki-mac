import AppKit
import AVFoundation
import Foundation

@MainActor
final class AudioPlayerService: NSObject, AVAudioPlayerDelegate {
    private var cachedPreset: UInt32?
    private var cachedCues: [UInt32: Data] = [:]
    private var activePlayers: [AVAudioPlayer] = []
    private var activeFallbackSounds: [NSSound] = []

    func preload(preset: UInt32) {
        if cachedPreset == preset && cachedCues.count == 3 {
            return
        }
        var nextCache: [UInt32: Data] = [:]
        for cue in [DOKI_CUE_MICRO_START, DOKI_CUE_MICRO_END, DOKI_CUE_SESSION_DONE] {
            let buf = doki_synth_cue_wav(preset, cue)
            defer { doki_free_buffer(buf) }
            if let ptr = buf.data, buf.len > 0 {
                nextCache[cue] = Data(bytes: ptr, count: buf.len)
            }
        }
        cachedPreset = preset
        cachedCues = nextCache
    }

    func play(cue: UInt32, preset: UInt32, volume: Float, muted: Bool, ignoreMute: Bool = false) {
        if (!ignoreMute && muted) || volume <= 0.001 {
            return
        }
        preload(preset: preset)
        guard let wavData = cachedCues[cue] else { return }
        let clampedVolume = max(0.0, min(1.0, volume))

        // Instantiate a fresh AVAudioPlayer per chime so macOS routes cleanly to the active output
        // (speakers, AirPods, USB DAC) without holding Bluetooth HFP/A2DP open between reminders
        // and without being suppressed by Focus / Alert Volume settings.
        do {
            let player = try AVAudioPlayer(data: wavData, fileTypeHint: AVFileType.wav.rawValue)
            player.delegate = self
            player.volume = clampedVolume
            player.prepareToPlay()
            activePlayers.append(player)
            if !player.play() {
                activePlayers.removeAll { $0 === player }
                playFallbackNSSound(data: wavData, volume: clampedVolume)
            }
        } catch {
            playFallbackNSSound(data: wavData, volume: clampedVolume)
        }
    }

    private func playFallbackNSSound(data: Data, volume: Float) {
        guard let sound = NSSound(data: data) else { return }
        sound.volume = volume
        sound.delegate = self
        activeFallbackSounds.append(sound)
        if !sound.play() {
            activeFallbackSounds.removeAll { $0 === sound }
        }
    }

    nonisolated func audioPlayerDidFinishPlaying(_ player: AVAudioPlayer, successfully flag: Bool) {
        Task { @MainActor [weak self] in
            self?.activePlayers.removeAll { $0 === player }
        }
    }

    nonisolated func audioPlayerDecodeErrorDidOccur(_ player: AVAudioPlayer, error: Error?) {
        Task { @MainActor [weak self] in
            self?.activePlayers.removeAll { $0 === player }
        }
    }
}

extension AudioPlayerService: NSSoundDelegate {
    nonisolated func sound(_ sound: NSSound, didFinishPlaying aBool: Bool) {
        Task { @MainActor [weak self] in
            self?.activeFallbackSounds.removeAll { $0 === sound }
        }
    }
}
