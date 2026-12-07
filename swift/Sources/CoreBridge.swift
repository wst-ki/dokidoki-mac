import Foundation
import SwiftUI

struct EventLogEntry: Identifiable, Equatable {
    let id = UUID()
    let timeText: String
    let message: String
}

enum QuickPreset: String, CaseIterable, Identifiable {
    case standard90
    case light45
    case infinite
    case quickDemo

    var id: String { rawValue }

    var title: String {
        switch self {
        case .standard90: return "90/20 标准"
        case .light45: return "45/10 轻量"
        case .infinite: return "无限专注"
        case .quickDemo: return "快速体验 15-30s"
        }
    }
}

@MainActor
final class DokiViewModel: ObservableObject {
    @Published private(set) var snapshot: DokiSnapshot
    @Published private(set) var config: DokiConfig
    @Published private(set) var eventLogs: [EventLogEntry] = []

    var onStatusUpdate: ((String, String) -> Void)?

    private var engine: OpaquePointer?
    private let audio = AudioPlayerService()
    private let hud = MicroBreakHUDController()
    private var timer: DispatchSourceTimer?
    private var napActivity: NSObjectProtocol?
    private var lastPushedSymbol: String?
    private var lastPushedLabel: String?
    private var hudDismissedForCurrentBreak = false

    private static let timeFormatter: DateFormatter = {
        let df = DateFormatter()
        df.dateFormat = "HH:mm:ss"
        return df
    }()

    init() {
        let cfgPath = Self.defaultConfigPath()
        let eng = cfgPath.withCString { doki_engine_new($0) }
        self.engine = eng
        let initialConfig = doki_get_config(eng)
        self.config = initialConfig
        self.snapshot = doki_snapshot(eng)

        audio.preload(preset: initialConfig.sound_preset)
        hud.onDismiss = { [weak self] in
            self?.hudDismissedForCurrentBreak = true
        }
        pushStatusUpdate(force: true)
    }

    deinit {
        timer?.cancel()
        if let eng = engine {
            doki_engine_free(eng)
        }
        if let token = napActivity {
            ProcessInfo.processInfo.endActivity(token)
        }
    }

    private static func defaultConfigPath() -> String {
        let fm = FileManager.default
        let base = fm.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? fm.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support")
        let dir = base.appendingPathComponent("dev.wstki.DokiDoki", isDirectory: true)
        try? fm.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir.appendingPathComponent("config.json").path
    }

    private func syncTimerState(for phase: UInt32) {
        let shouldRun = (phase == DOKI_PHASE_FOCUSING || phase == DOKI_PHASE_MICRO_BREAK || phase == DOKI_PHASE_LONG_REST)
        if shouldRun {
            if timer == nil {
                let source = DispatchSource.makeTimerSource(queue: .main)
                source.schedule(deadline: .now() + 0.5, repeating: 0.5, leeway: .milliseconds(50))
                source.setEventHandler { [weak self] in
                    MainActor.assumeIsolated {
                        self?.tick()
                    }
                }
                source.resume()
                self.timer = source
            }
        } else if let existing = timer {
            existing.cancel()
            timer = nil
        }
    }

    private static func snapshotsVisuallyEqual(_ a: DokiSnapshot, _ b: DokiSnapshot) -> Bool {
        a.phase == b.phase
            && a.paused_from_phase == b.paused_from_phase
            && a.session_elapsed_sec == b.session_elapsed_sec
            && a.session_remaining_sec == b.session_remaining_sec
            && a.micro_remaining_sec == b.micro_remaining_sec
            && a.micro_total_sec == b.micro_total_sec
            && a.session_micro_count == b.session_micro_count
            && a.today_micro_count == b.today_micro_count
            && a.today_focus_sec == b.today_focus_sec
            && a.is_infinite == b.is_infinite
    }

    func tick() {
        guard let engine else { return }
        let snap = doki_tick(engine)
        if !Self.snapshotsVisuallyEqual(self.snapshot, snap) || snap.last_event != DOKI_EVENT_NONE {
            self.snapshot = snap
        }

        switch snap.last_event {
        case DOKI_EVENT_MICRO_BREAK_START:
            hudDismissedForCurrentBreak = false
            audio.play(
                cue: DOKI_CUE_MICRO_START,
                preset: config.sound_preset,
                volume: config.volume,
                muted: config.muted
            )
            if config.show_hud {
                hud.show(remainingSeconds: Int(snap.micro_remaining_sec))
            }
            appendLog("闭眼微休息 (\(snap.micro_total_sec)s)")
        case DOKI_EVENT_MICRO_BREAK_END:
            hudDismissedForCurrentBreak = false
            audio.play(
                cue: DOKI_CUE_MICRO_END,
                preset: config.sound_preset,
                volume: config.volume,
                muted: config.muted
            )
            hud.hide()
            appendLog("微休息结束 · 继续专注")
        case DOKI_EVENT_FOCUS_END:
            hudDismissedForCurrentBreak = false
            audio.play(
                cue: DOKI_CUE_SESSION_DONE,
                preset: config.sound_preset,
                volume: config.volume,
                muted: config.muted
            )
            hud.hide()
            appendLog("专注周期完成")
            updateNapAssertion(for: snap.phase)
        case DOKI_EVENT_REST_END:
            hudDismissedForCurrentBreak = false
            audio.play(
                cue: DOKI_CUE_SESSION_DONE,
                preset: config.sound_preset,
                volume: config.volume,
                muted: config.muted
            )
            hud.hide()
            appendLog("大休息结束")
            updateNapAssertion(for: snap.phase)
        default:
            break
        }

        if snap.phase == DOKI_PHASE_MICRO_BREAK {
            if config.show_hud && !hudDismissedForCurrentBreak {
                hud.show(remainingSeconds: Int(snap.micro_remaining_sec))
            } else {
                hud.hide()
            }
        } else {
            hudDismissedForCurrentBreak = false
            hud.hide()
        }

        syncTimerState(for: snap.phase)
        pushStatusUpdate()
    }

    func startFocus() {
        guard let engine else { return }
        doki_start_focus(engine)
        snapshot = doki_snapshot(engine)
        syncTimerState(for: snapshot.phase)
        updateNapAssertion(for: snapshot.phase)
        appendLog(config.focus_minutes == 0 ? "开始无限专注" : "开始专注 (\(config.focus_minutes)m)")
        pushStatusUpdate()
    }

    func pause() {
        guard let engine else { return }
        doki_pause(engine)
        snapshot = doki_snapshot(engine)
        syncTimerState(for: snapshot.phase)
        hudDismissedForCurrentBreak = false
        hud.hide()
        updateNapAssertion(for: snapshot.phase)
        appendLog("已暂停")
        pushStatusUpdate()
    }

    func resume() {
        guard let engine else { return }
        doki_resume(engine)
        snapshot = doki_snapshot(engine)
        syncTimerState(for: snapshot.phase)
        updateNapAssertion(for: snapshot.phase)
        appendLog("恢复计时")
        pushStatusUpdate()
    }

    func stop() {
        guard let engine else { return }
        doki_stop(engine)
        snapshot = doki_snapshot(engine)
        syncTimerState(for: snapshot.phase)
        hudDismissedForCurrentBreak = false
        hud.hide()
        updateNapAssertion(for: snapshot.phase)
        appendLog("结束本轮")
        pushStatusUpdate()
    }

    func flushStats() {
        if let engine {
            doki_flush_stats(engine)
        }
    }

    func skipRest() {
        guard let engine else { return }
        doki_skip_rest(engine)
        snapshot = doki_snapshot(engine)
        syncTimerState(for: snapshot.phase)
        updateNapAssertion(for: snapshot.phase)
        appendLog("跳过休息 · 开始专注")
        pushStatusUpdate()
    }

    func triggerMicroBreakNow() {
        guard let engine else { return }
        doki_trigger_micro_break_now(engine)
        syncTimerState(for: DOKI_PHASE_MICRO_BREAK)
        updateNapAssertion(for: DOKI_PHASE_MICRO_BREAK)
        tick()
    }

    func previewChime(cue: UInt32 = DOKI_CUE_MICRO_START) {
        audio.play(
            cue: cue,
            preset: config.sound_preset,
            volume: max(config.volume, 0.20),
            muted: config.muted,
            ignoreMute: true
        )
    }

    func toggleMute() {
        updateConfig { cfg in
            cfg.muted.toggle()
        }
    }

    func applyQuickPreset(_ preset: QuickPreset) {
        updateConfig { cfg in
            switch preset {
            case .standard90:
                cfg.focus_minutes = 90
                cfg.rest_minutes = 20
                cfg.min_interval_sec = 180
                cfg.max_interval_sec = 300
                cfg.micro_break_sec = 10
            case .light45:
                cfg.focus_minutes = 45
                cfg.rest_minutes = 10
                cfg.min_interval_sec = 120
                cfg.max_interval_sec = 240
                cfg.micro_break_sec = 10
            case .infinite:
                cfg.focus_minutes = 0
                cfg.rest_minutes = 20
                cfg.min_interval_sec = 180
                cfg.max_interval_sec = 300
                cfg.micro_break_sec = 10
            case .quickDemo:
                cfg.focus_minutes = 5
                cfg.rest_minutes = 1
                cfg.min_interval_sec = 15
                cfg.max_interval_sec = 30
                cfg.micro_break_sec = 5
            }
        }
        appendLog("已切换预设：\(preset.title)")
    }

    func updateConfig(_ mutate: (inout DokiConfig) -> Void) {
        guard let engine else { return }
        var next = config
        mutate(&next)
        doki_set_config(engine, next)
        let sanitized = doki_get_config(engine)
        self.config = sanitized
        self.snapshot = doki_snapshot(engine)
        audio.preload(preset: sanitized.sound_preset)
        if !sanitized.show_hud {
            hud.hide()
        }
        pushStatusUpdate()
    }

    func activePresetMatch() -> QuickPreset? {
        if config.focus_minutes == 90 && config.rest_minutes == 20 && config.min_interval_sec == 180 && config.max_interval_sec == 300 && config.micro_break_sec == 10 {
            return .standard90
        }
        if config.focus_minutes == 45 && config.rest_minutes == 10 && config.min_interval_sec == 120 && config.max_interval_sec == 240 && config.micro_break_sec == 10 {
            return .light45
        }
        if config.focus_minutes == 0 && config.min_interval_sec == 180 && config.max_interval_sec == 300 && config.micro_break_sec == 10 {
            return .infinite
        }
        if config.focus_minutes == 5 && config.rest_minutes == 1 && config.min_interval_sec == 15 && config.max_interval_sec == 30 && config.micro_break_sec == 5 {
            return .quickDemo
        }
        return nil
    }

    private func updateNapAssertion(for phase: UInt32) {
        let shouldKeepAwakeForTimer = (phase == DOKI_PHASE_FOCUSING || phase == DOKI_PHASE_MICRO_BREAK || phase == DOKI_PHASE_LONG_REST)
        if shouldKeepAwakeForTimer && napActivity == nil {
            napActivity = ProcessInfo.processInfo.beginActivity(
                options: [.userInitiatedAllowingIdleSystemSleep],
                reason: "DokiDoki focus and random chime timer"
            )
        } else if !shouldKeepAwakeForTimer, let token = napActivity {
            ProcessInfo.processInfo.endActivity(token)
            napActivity = nil
        }
    }

    private func appendLog(_ message: String) {
        let entry = EventLogEntry(
            timeText: Self.timeFormatter.string(from: Date()),
            message: message
        )
        eventLogs.insert(entry, at: 0)
        if eventLogs.count > 12 {
            eventLogs.removeLast(eventLogs.count - 12)
        }
    }

    func formattedClock() -> String {
        switch snapshot.phase {
        case DOKI_PHASE_MICRO_BREAK:
            return String(format: "00:%02d", snapshot.micro_remaining_sec)
        case DOKI_PHASE_FOCUSING:
            if snapshot.is_infinite {
                return Self.formatDuration(snapshot.session_elapsed_sec)
            }
            return Self.formatDuration(snapshot.session_remaining_sec)
        case DOKI_PHASE_LONG_REST:
            return Self.formatDuration(snapshot.session_remaining_sec)
        case DOKI_PHASE_PAUSED:
            if snapshot.paused_from_phase == DOKI_PHASE_MICRO_BREAK {
                return String(format: "00:%02d", snapshot.micro_remaining_sec)
            }
            if snapshot.is_infinite && snapshot.paused_from_phase == DOKI_PHASE_FOCUSING {
                return Self.formatDuration(snapshot.session_elapsed_sec)
            }
            return Self.formatDuration(snapshot.session_remaining_sec)
        default:
            if config.focus_minutes == 0 {
                return "∞"
            }
            return Self.formatDuration(UInt64(config.focus_minutes) * 60)
        }
    }

    func progressFraction() -> Double {
        switch snapshot.phase {
        case DOKI_PHASE_MICRO_BREAK:
            let total = Double(max(snapshot.micro_total_sec, 1))
            return 1.0 - (Double(snapshot.micro_remaining_sec) / total)
        case DOKI_PHASE_FOCUSING:
            if snapshot.is_infinite {
                return Double(snapshot.session_elapsed_sec % 60) / 60.0
            }
            let total = Double(max(config.focus_minutes, 1) * 60)
            return min(1.0, max(0.0, Double(snapshot.session_elapsed_sec) / total))
        case DOKI_PHASE_LONG_REST:
            let total = Double(max(config.rest_minutes, 1) * 60)
            return min(1.0, max(0.0, 1.0 - Double(snapshot.session_remaining_sec) / total))
        default:
            return 0.0
        }
    }

    static func formatDuration(_ totalSec: UInt64) -> String {
        let hrs = totalSec / 3600
        let mins = (totalSec % 3600) / 60
        let secs = totalSec % 60
        if hrs > 0 {
            return String(format: "%d:%02d:%02d", hrs, mins, secs)
        }
        return String(format: "%02d:%02d", mins, secs)
    }

    static func formatFriendlySeconds(_ sec: UInt32) -> String {
        if sec < 60 {
            return "\(sec)秒"
        }
        let m = sec / 60
        let s = sec % 60
        return s == 0 ? "\(m)分钟" : "\(m)分\(s)秒"
    }

    static func formatMenuBarDuration(_ totalSec: UInt64, showSeconds: Bool, isCountdown: Bool) -> String {
        if showSeconds {
            return Self.formatDuration(totalSec)
        }
        if isCountdown {
            if totalSec == 0 {
                return "0m"
            }
            if totalSec < 60 {
                return "<1m"
            }
            let mins = (totalSec + 59) / 60
            return "\(mins)m"
        }
        return "\(totalSec / 60)m"
    }

    func pushStatusUpdate(force: Bool = false) {
        let symbol: String
        let label: String
        let showSec = config.show_seconds_in_menubar
        switch snapshot.phase {
        case DOKI_PHASE_FOCUSING:
            symbol = config.muted ? "bell.slash" : "waveform.circle.fill"
            label = snapshot.is_infinite
                ? Self.formatMenuBarDuration(snapshot.session_elapsed_sec, showSeconds: showSec, isCountdown: false)
                : Self.formatMenuBarDuration(snapshot.session_remaining_sec, showSeconds: showSec, isCountdown: true)
        case DOKI_PHASE_MICRO_BREAK:
            symbol = "eye.slash.fill"
            label = "闭眼 \(snapshot.micro_remaining_sec)s"
        case DOKI_PHASE_LONG_REST:
            symbol = "cup.and.saucer.fill"
            label = "休 \(Self.formatMenuBarDuration(snapshot.session_remaining_sec, showSeconds: showSec, isCountdown: true))"
        case DOKI_PHASE_PAUSED:
            symbol = "pause.circle"
            label = "暂停"
        default:
            symbol = config.muted ? "bell.slash" : "waveform.circle"
            label = ""
        }
        guard force || symbol != lastPushedSymbol || label != lastPushedLabel else {
            return
        }
        lastPushedSymbol = symbol
        lastPushedLabel = label
        onStatusUpdate?(symbol, label)
    }
}
