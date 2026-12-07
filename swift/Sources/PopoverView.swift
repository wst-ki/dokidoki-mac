import AppKit
import SwiftUI

struct PopoverView: View {
    @ObservedObject var vm: DokiViewModel
    let onQuit: () -> Void

    @State private var selectedTab: Int = 0

    var body: some View {
        VStack(spacing: 0) {
            headerBar
            Divider()
            if selectedTab == 0 {
                focusTab
            } else {
                settingsTab
            }
            Divider()
            footerBar
        }
        .frame(width: 336)
        .background(Color(nsColor: .windowBackgroundColor))
    }

    private var headerBar: some View {
        HStack(spacing: 10) {
            Picker("", selection: $selectedTab) {
                Text("专注").tag(0)
                Text("设置").tag(1)
            }
            .pickerStyle(.segmented)
            .labelsHidden()

            Button {
                vm.toggleMute()
            } label: {
                Image(systemName: vm.config.muted ? "speaker.slash.fill" : "speaker.wave.2.fill")
                    .font(.system(size: 13))
                    .foregroundStyle(vm.config.muted ? Color.orange : Color.secondary)
                    .frame(width: 28, height: 24)
            }
            .buttonStyle(.borderless)
            .help(vm.config.muted ? "取消静音" : "静音提示音")
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
    }

    private var focusTab: some View {
        VStack(spacing: 12) {
            timerRingCard
            primaryControlRow
            quickActionBar
            presetChips
            statsAndLogCard
        }
        .padding(14)
    }

    private var timerRingCard: some View {
        VStack(spacing: 8) {
            ZStack {
                Circle()
                    .stroke(Color.primary.opacity(0.08), lineWidth: 7)
                    .frame(width: 132, height: 132)

                Circle()
                    .trim(from: 0, to: CGFloat(vm.progressFraction()))
                    .stroke(
                        phaseColor,
                        style: StrokeStyle(lineWidth: 7, lineCap: .round)
                    )
                    .rotationEffect(.degrees(-90))
                    .frame(width: 132, height: 132)

                VStack(spacing: 3) {
                    Text(phaseBadge)
                        .font(.system(size: 10.5, weight: .semibold))
                        .foregroundStyle(phaseColor)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 2)
                        .background(phaseColor.opacity(0.12), in: Capsule())

                    Text(vm.formattedClock())
                        .font(.system(size: 30, weight: .semibold, design: .rounded))
                        .monospacedDigit()
                        .foregroundStyle(.primary)

                    Text("随机 \(DokiViewModel.formatFriendlySeconds(vm.config.min_interval_sec))–\(DokiViewModel.formatFriendlySeconds(vm.config.max_interval_sec))")
                        .font(.system(size: 10))
                        .foregroundStyle(.secondary)
                }
            }

            Text(phaseHint)
                .font(.system(size: 11.5))
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
        }
        .padding(.vertical, 4)
    }

    private var primaryControlRow: some View {
        HStack(spacing: 8) {
            switch vm.snapshot.phase {
            case DOKI_PHASE_IDLE:
                Button {
                    vm.startFocus()
                } label: {
                    Label("开始专注", systemImage: "play.fill")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .tint(.teal)
                .controlSize(.large)

            case DOKI_PHASE_PAUSED:
                Button {
                    vm.resume()
                } label: {
                    Label("继续", systemImage: "play.fill")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .tint(.teal)
                .controlSize(.large)

                Button {
                    vm.stop()
                } label: {
                    Text("结束")
                        .frame(width: 68)
                }
                .buttonStyle(.bordered)
                .controlSize(.large)

            case DOKI_PHASE_LONG_REST:
                Button {
                    vm.skipRest()
                } label: {
                    Label("跳过休息 · 继续专注", systemImage: "forward.fill")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .tint(.teal)
                .controlSize(.large)

                Button {
                    vm.stop()
                } label: {
                    Text("结束")
                        .frame(width: 68)
                }
                .buttonStyle(.bordered)
                .controlSize(.large)

            default:
                Button {
                    vm.pause()
                } label: {
                    Label("暂停", systemImage: "pause.fill")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .tint(.teal)
                .controlSize(.large)

                Button {
                    vm.stop()
                } label: {
                    Text("结束")
                        .frame(width: 68)
                }
                .buttonStyle(.bordered)
                .controlSize(.large)
            }
        }
    }

    private var quickActionBar: some View {
        HStack(spacing: 8) {
            Button {
                vm.previewChime()
            } label: {
                Label("试听柔和提示音", systemImage: "waveform")
                    .font(.system(size: 11.5))
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.bordered)
            .controlSize(.small)

            Button {
                vm.triggerMicroBreakNow()
            } label: {
                Label("立即体验微休息", systemImage: "eye.slash")
                    .font(.system(size: 11.5))
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.bordered)
            .controlSize(.small)
        }
    }

    private var presetChips: some View {
        let active = vm.activePresetMatch()
        return LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 6) {
            ForEach(QuickPreset.allCases) { preset in
                let isSelected = active == preset
                Button {
                    vm.applyQuickPreset(preset)
                } label: {
                    Text(preset.title)
                        .font(.system(size: 11, weight: isSelected ? .semibold : .regular))
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 5)
                        .background(
                            isSelected ? Color.teal.opacity(0.16) : Color.primary.opacity(0.05),
                            in: RoundedRectangle(cornerRadius: 7)
                        )
                        .overlay(
                            RoundedRectangle(cornerRadius: 7)
                                .strokeBorder(isSelected ? Color.teal.opacity(0.5) : Color.clear, lineWidth: 1)
                        )
                }
                .buttonStyle(.plain)
                .foregroundStyle(isSelected ? Color.teal : Color.primary)
            }
        }
    }

    private var statsAndLogCard: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text("今日专注 \(vm.snapshot.today_focus_sec / 60) 分钟 · 微休息 \(vm.snapshot.today_micro_count) 次")
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(.secondary)
                Spacer()
                if vm.snapshot.session_micro_count > 0 {
                    Text("本轮 \(vm.snapshot.session_micro_count) 次")
                        .font(.system(size: 10.5))
                        .foregroundStyle(.teal)
                }
            }

            if !vm.eventLogs.isEmpty {
                Divider()
                ForEach(vm.eventLogs.prefix(3)) { entry in
                    HStack(spacing: 6) {
                        Text(entry.timeText)
                            .font(.system(size: 10, design: .monospaced))
                            .foregroundStyle(.tertiary)
                        Text(entry.message)
                            .font(.system(size: 10.5))
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                        Spacer()
                    }
                }
            }
        }
        .padding(10)
        .background(Color.primary.opacity(0.04), in: RoundedRectangle(cornerRadius: 8))
    }

    private var settingsTab: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                VStack(alignment: .leading, spacing: 6) {
                    HStack {
                        Text("柔和音色")
                            .font(.system(size: 12, weight: .semibold))
                        Spacer()
                        Button("试听") {
                            vm.previewChime()
                        }
                        .buttonStyle(.bordered)
                        .controlSize(.mini)
                    }

                    Picker("", selection: Binding(
                        get: { vm.config.sound_preset },
                        set: { nextPreset in
                            vm.updateConfig { $0.sound_preset = nextPreset }
                            vm.previewChime()
                        }
                    )) {
                        Text("温润颂钵").tag(DOKI_PRESET_WARM_BOWL)
                        Text("空灵水滴").tag(DOKI_PRESET_WATER_DROP)
                        Text("柔和木琴").tag(DOKI_PRESET_SOFT_MARIMBA)
                    }
                    .pickerStyle(.segmented)
                    .labelsHidden()

                    HStack(spacing: 8) {
                        Image(systemName: "speaker.fill")
                            .font(.system(size: 10))
                            .foregroundStyle(.secondary)
                        Slider(
                            value: Binding(
                                get: { Double(vm.config.volume) },
                                set: { nextVal in
                                    vm.updateConfig { $0.volume = Float(nextVal) }
                                }
                            ),
                            in: 0.05...1.0
                        )
                        Text("\(Int((vm.config.volume * 100).rounded()))%")
                            .font(.system(size: 11, design: .monospaced))
                            .foregroundStyle(.secondary)
                            .frame(width: 36, alignment: .trailing)
                    }
                }

                Divider()

                VStack(alignment: .leading, spacing: 6) {
                    Text("随机算法")
                        .font(.system(size: 12, weight: .semibold))
                    Picker("", selection: Binding(
                        get: { vm.config.algorithm },
                        set: { nextAlgo in
                            vm.updateConfig { $0.algorithm = nextAlgo }
                        }
                    )) {
                        Text("流节奏（防扎堆）").tag(DOKI_ALGO_FLOW_RHYTHM)
                        Text("真随机（均匀分布）").tag(DOKI_ALGO_TRUE_RANDOM)
                    }
                    .pickerStyle(.segmented)
                    .labelsHidden()
                }

                Divider()

                VStack(spacing: 8) {
                    StepperRow(
                        title: "专注时长",
                        valueText: vm.config.focus_minutes == 0 ? "无限" : "\(vm.config.focus_minutes) 分钟",
                        onMinus: {
                            vm.updateConfig {
                                $0.focus_minutes = $0.focus_minutes >= 5 ? $0.focus_minutes - 5 : 0
                            }
                        },
                        onPlus: {
                            vm.updateConfig {
                                $0.focus_minutes = min(600, $0.focus_minutes + 5)
                            }
                        }
                    )

                    StepperRow(
                        title: "大休息时长",
                        valueText: "\(vm.config.rest_minutes) 分钟",
                        onMinus: {
                            vm.updateConfig {
                                $0.rest_minutes = max(1, $0.rest_minutes > 5 ? $0.rest_minutes - 5 : 1)
                            }
                        },
                        onPlus: {
                            vm.updateConfig {
                                $0.rest_minutes = min(180, $0.rest_minutes + 5)
                            }
                        }
                    )

                    StepperRow(
                        title: "最小间隔",
                        valueText: DokiViewModel.formatFriendlySeconds(vm.config.min_interval_sec),
                        onMinus: {
                            vm.updateConfig {
                                let step: UInt32 = $0.min_interval_sec > 60 ? 30 : 5
                                $0.min_interval_sec = max(5, $0.min_interval_sec > step ? $0.min_interval_sec - step : 5)
                            }
                        },
                        onPlus: {
                            vm.updateConfig {
                                let step: UInt32 = $0.min_interval_sec >= 60 ? 30 : 5
                                $0.min_interval_sec = min(3600, $0.min_interval_sec + step)
                            }
                        }
                    )

                    StepperRow(
                        title: "最大间隔",
                        valueText: DokiViewModel.formatFriendlySeconds(vm.config.max_interval_sec),
                        onMinus: {
                            vm.updateConfig {
                                let step: UInt32 = $0.max_interval_sec > 60 ? 30 : 5
                                $0.max_interval_sec = max($0.min_interval_sec, $0.max_interval_sec > step ? $0.max_interval_sec - step : 5)
                            }
                        },
                        onPlus: {
                            vm.updateConfig {
                                let step: UInt32 = $0.max_interval_sec >= 60 ? 30 : 5
                                $0.max_interval_sec = min(3600, $0.max_interval_sec + step)
                            }
                        }
                    )

                    StepperRow(
                        title: "微休息时长",
                        valueText: "\(vm.config.micro_break_sec) 秒",
                        onMinus: {
                            vm.updateConfig {
                                $0.micro_break_sec = max(3, $0.micro_break_sec - 1)
                            }
                        },
                        onPlus: {
                            vm.updateConfig {
                                $0.micro_break_sec = min(120, $0.micro_break_sec + 1)
                            }
                        }
                    )
                }

                Divider()

                VStack(alignment: .leading, spacing: 6) {
                    Toggle("微休息屏幕浮层提示", isOn: Binding(
                        get: { vm.config.show_hud },
                        set: { val in vm.updateConfig { $0.show_hud = val } }
                    ))
                    .font(.system(size: 12))

                    Toggle("专注结束自动进入大休息", isOn: Binding(
                        get: { vm.config.auto_rest },
                        set: { val in vm.updateConfig { $0.auto_rest = val } }
                    ))
                    .font(.system(size: 12))

                    Toggle("菜单栏显示秒数（默认显示分钟，更省电）", isOn: Binding(
                        get: { vm.config.show_seconds_in_menubar },
                        set: { val in vm.updateConfig { $0.show_seconds_in_menubar = val } }
                    ))
                    .font(.system(size: 12))
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(14)
        }
        .frame(maxHeight: 380)
    }

    private var footerBar: some View {
        HStack {
            Text("DokiDoki · Swift + Rust")
                .font(.system(size: 10.5))
                .foregroundStyle(.tertiary)
            Spacer()
            Button("退出") {
                onQuit()
            }
            .buttonStyle(.plain)
            .font(.system(size: 11))
            .foregroundStyle(.secondary)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
    }

    private var phaseBadge: String {
        switch vm.snapshot.phase {
        case DOKI_PHASE_FOCUSING: return "专注中"
        case DOKI_PHASE_MICRO_BREAK: return "微休息"
        case DOKI_PHASE_LONG_REST: return "大休息"
        case DOKI_PHASE_PAUSED: return "已暂停"
        default: return "准备就绪"
        }
    }

    private var phaseHint: String {
        switch vm.snapshot.phase {
        case DOKI_PHASE_FOCUSING:
            return "等待下一声柔和提示… 听到后闭眼 \(vm.config.micro_break_sec) 秒"
        case DOKI_PHASE_MICRO_BREAK:
            return "请闭眼静息，大脑正在重放与巩固刚才所学"
        case DOKI_PHASE_LONG_REST:
            return "离开屏幕放松一下，让神经系统恢复节律"
        case DOKI_PHASE_PAUSED:
            return "计时已暂停，随时可以继续"
        default:
            return "基于间隙效应与变比率强化 · 90/20 超昼夜节律"
        }
    }

    private var phaseColor: Color {
        switch vm.snapshot.phase {
        case DOKI_PHASE_FOCUSING: return .teal
        case DOKI_PHASE_MICRO_BREAK: return .indigo
        case DOKI_PHASE_LONG_REST: return .green
        case DOKI_PHASE_PAUSED: return .orange
        default: return .secondary
        }
    }
}

private struct StepperRow: View {
    let title: String
    let valueText: String
    let onMinus: () -> Void
    let onPlus: () -> Void

    var body: some View {
        HStack {
            Text(title)
                .font(.system(size: 12))
            Spacer()
            Text(valueText)
                .font(.system(size: 11.5, design: .monospaced))
                .foregroundStyle(.secondary)
                .frame(minWidth: 56, alignment: .trailing)
            HStack(spacing: 4) {
                Button(action: onMinus) {
                    Image(systemName: "minus")
                        .frame(width: 20, height: 18)
                }
                .buttonStyle(.bordered)
                .controlSize(.mini)

                Button(action: onPlus) {
                    Image(systemName: "plus")
                        .frame(width: 20, height: 18)
                }
                .buttonStyle(.bordered)
                .controlSize(.mini)
            }
        }
    }
}
