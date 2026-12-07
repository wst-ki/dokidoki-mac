import AppKit
import SwiftUI

private struct MicroBreakHUDView: View {
    let remainingSeconds: Int

    var body: some View {
        ZStack {
            HStack(spacing: 12) {
                Image(systemName: "eye.slash.fill")
                    .font(.system(size: 16, weight: .medium))
                    .foregroundStyle(.teal)
                VStack(alignment: .leading, spacing: 2) {
                    Text("闭眼片刻 · 轻呼吸")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(.primary)
                    Text("触发神经重放，让大脑巩固记忆")
                        .font(.system(size: 10.5))
                        .foregroundStyle(.secondary)
                }
                Spacer(minLength: 8)
                Text("\(max(0, remainingSeconds))s")
                    .font(.system(size: 17, weight: .semibold, design: .rounded))
                    .monospacedDigit()
                    .foregroundStyle(.teal)
                    .frame(minWidth: 34, alignment: .trailing)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 10)
            .frame(width: 308, height: 56)
            .background(
                VisualEffectBlur(material: .hudWindow, blendingMode: .behindWindow)
                    .clipShape(Capsule())
            )
            .overlay(
                Capsule()
                    .strokeBorder(Color.white.opacity(0.22), lineWidth: 0.8)
            )
            .shadow(color: Color.black.opacity(0.22), radius: 12, y: 5)
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 16)
        .frame(width: 344, height: 88)
    }
}

private struct VisualEffectBlur: NSViewRepresentable {
    let material: NSVisualEffectView.Material
    let blendingMode: NSVisualEffectView.BlendingMode

    func makeNSView(context: Context) -> NSVisualEffectView {
        let view = NSVisualEffectView()
        view.material = material
        view.blendingMode = blendingMode
        view.state = .active
        return view
    }

    func updateNSView(_ nsView: NSVisualEffectView, context: Context) {
        nsView.material = material
        nsView.blendingMode = blendingMode
    }
}

private final class NonActivatingPanel: NSPanel {
    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }
}

@MainActor
private final class HUDCloseButton: NSButton {
    private var trackingArea: NSTrackingArea?
    private var isHovering = false {
        didSet { updateAppearance() }
    }

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        configure()
    }

    required init?(coder: NSCoder) {
        super.init(coder: coder)
        configure()
    }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool {
        true
    }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let existing = trackingArea {
            removeTrackingArea(existing)
        }
        let area = NSTrackingArea(
            rect: bounds,
            options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect],
            owner: self,
            userInfo: nil
        )
        addTrackingArea(area)
        trackingArea = area
    }

    override func mouseEntered(with event: NSEvent) {
        isHovering = true
    }

    override func mouseExited(with event: NSEvent) {
        isHovering = false
    }

    private func configure() {
        isBordered = false
        bezelStyle = .regularSquare
        title = ""
        imagePosition = .imageOnly
        focusRingType = .none
        toolTip = "关闭本次浮层提示"

        let cfg = NSImage.SymbolConfiguration(pointSize: 9.5, weight: .bold)
        image = NSImage(systemSymbolName: "xmark", accessibilityDescription: "关闭")?
            .withSymbolConfiguration(cfg)

        wantsLayer = true
        layer?.cornerRadius = bounds.width / 2
        layer?.borderWidth = 0.8
        updateAppearance()
    }

    private func updateAppearance() {
        layer?.backgroundColor = NSColor.black.withAlphaComponent(isHovering ? 0.62 : 0.42).cgColor
        layer?.borderColor = NSColor.white.withAlphaComponent(isHovering ? 0.38 : 0.22).cgColor
        contentTintColor = NSColor.white.withAlphaComponent(isHovering ? 0.98 : 0.78)
    }
}

@MainActor
final class MicroBreakHUDController: NSObject {
    var onDismiss: (() -> Void)?

    private var panel: NonActivatingPanel?
    private var hostingView: NSHostingView<MicroBreakHUDView>?
    private var closeButton: HUDCloseButton?
    private var isVisible = false
    private var lastDisplayedSeconds: Int?
    nonisolated(unsafe) private var spaceObserver: NSObjectProtocol?

    deinit {
        if let observer = spaceObserver {
            NSWorkspace.shared.notificationCenter.removeObserver(observer)
        }
    }

    func show(remainingSeconds: Int) {
        if isVisible && lastDisplayedSeconds == remainingSeconds {
            return
        }
        if panel == nil {
            createPanel(initialSeconds: remainingSeconds)
        } else if lastDisplayedSeconds != remainingSeconds {
            hostingView?.rootView = MicroBreakHUDView(remainingSeconds: remainingSeconds)
        }
        lastDisplayedSeconds = remainingSeconds
        guard let panel else { return }

        if !isVisible {
            positionTopCenter(panel)
            installSpaceObserver()
            isVisible = true
            panel.alphaValue = 0.0
            panel.orderFrontRegardless()
            NSAnimationContext.runAnimationGroup { ctx in
                ctx.duration = 0.22
                panel.animator().alphaValue = 1.0
            }
        }
    }

    func update(remainingSeconds: Int) {
        guard isVisible, lastDisplayedSeconds != remainingSeconds else { return }
        lastDisplayedSeconds = remainingSeconds
        hostingView?.rootView = MicroBreakHUDView(remainingSeconds: remainingSeconds)
    }

    func hide() {
        lastDisplayedSeconds = nil
        removeSpaceObserver()
        guard isVisible, let panel else { return }
        isVisible = false
        NSAnimationContext.runAnimationGroup({ ctx in
            ctx.duration = 0.25
            panel.animator().alphaValue = 0.0
        }, completionHandler: {
            Task { @MainActor [weak self] in
                if self?.isVisible == false {
                    self?.panel?.orderOut(nil)
                    self?.panel?.contentView = nil
                    self?.closeButton = nil
                    self?.hostingView = nil
                    self?.panel = nil
                }
            }
        })
    }

    private func createPanel(initialSeconds: Int) {
        let size = NSSize(width: 344, height: 88)
        let panel = NonActivatingPanel(
            contentRect: NSRect(origin: .zero, size: size),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        panel.hidesOnDeactivate = false
        panel.level = .statusBar
        panel.ignoresMouseEvents = false
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        panel.isReleasedWhenClosed = false

        let container = NSView(frame: NSRect(origin: .zero, size: size))

        let host = NSHostingView(rootView: MicroBreakHUDView(remainingSeconds: initialSeconds))
        host.frame = NSRect(origin: .zero, size: size)
        container.addSubview(host)

        let button = HUDCloseButton(frame: NSRect(x: 306, y: 58, width: 20, height: 20))
        button.target = self
        button.action = #selector(handleCloseClicked)
        container.addSubview(button)

        panel.contentView = container

        self.panel = panel
        self.hostingView = host
        self.closeButton = button
    }

    @objc private func handleCloseClicked() {
        onDismiss?()
        hide()
    }

    private func installSpaceObserver() {
        removeSpaceObserver()
        spaceObserver = NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.activeSpaceDidChangeNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                guard let self, self.isVisible, let panel = self.panel else { return }
                self.positionTopCenter(panel)
                panel.orderFrontRegardless()
            }
        }
    }

    private func removeSpaceObserver() {
        if let observer = spaceObserver {
            NSWorkspace.shared.notificationCenter.removeObserver(observer)
            spaceObserver = nil
        }
    }

    private func positionTopCenter(_ panel: NSPanel) {
        let mouseLoc = NSEvent.mouseLocation
        let screen = NSScreen.screens.first(where: { NSMouseInRect(mouseLoc, $0.frame, false) })
            ?? NSScreen.main
            ?? NSScreen.screens.first
        guard let screen else { return }
        let safeTop = screen.frame.maxY - screen.safeAreaInsets.top
        let topEdge = min(screen.visibleFrame.maxY, safeTop)
        let x = screen.frame.midX - panel.frame.width / 2
        let y = topEdge - panel.frame.height + 2
        panel.setFrameOrigin(NSPoint(x: x, y: y))
    }
}
