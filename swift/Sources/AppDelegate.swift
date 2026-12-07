import AppKit
import SwiftUI

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSPopoverDelegate {
    private var statusItem: NSStatusItem!
    private var popover: NSPopover!
    private var viewModel: DokiViewModel!
    private var lastStatusSymbol: String?
    private var lastStatusTitle: String?
    private var symbolImageCache: [String: NSImage] = [:]

    func applicationDidFinishLaunching(_ notification: Notification) {
        let vm = DokiViewModel()
        self.viewModel = vm

        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        self.statusItem = item

        if let button = item.button {
            button.target = self
            button.action = #selector(handleStatusClick(_:))
            button.sendAction(on: [.leftMouseUp, .rightMouseUp])
            button.font = NSFont.monospacedDigitSystemFont(ofSize: 12, weight: .medium)
        }

        let pop = NSPopover()
        pop.behavior = .transient
        pop.animates = true
        pop.delegate = self
        self.popover = pop

        vm.onStatusUpdate = { [weak self] symbolName, title in
            self?.updateStatusButton(symbolName: symbolName, title: title)
        }
        vm.pushStatusUpdate(force: true)
    }

    func applicationWillTerminate(_ notification: Notification) {
        viewModel?.flushStats()
    }

    private func updateStatusButton(symbolName: String, title: String) {
        guard let button = statusItem.button else { return }
        guard symbolName != lastStatusSymbol || title != lastStatusTitle else { return }

        if symbolName != lastStatusSymbol {
            let image: NSImage?
            if let cached = symbolImageCache[symbolName] {
                image = cached
            } else if let fresh = NSImage(systemSymbolName: symbolName, accessibilityDescription: "DokiDoki") {
                fresh.isTemplate = true
                symbolImageCache[symbolName] = fresh
                image = fresh
            } else {
                image = nil
            }
            button.image = image
            lastStatusSymbol = symbolName
        }

        if title != lastStatusTitle {
            button.imagePosition = title.isEmpty ? .imageOnly : .imageLeading
            button.title = title.isEmpty ? "" : " \(title)"
            lastStatusTitle = title
        }
    }

    @objc private func handleStatusClick(_ sender: NSStatusBarButton) {
        guard let event = NSApp.currentEvent else {
            togglePopover(sender)
            return
        }
        if event.type == .rightMouseUp || event.modifierFlags.contains(.control) {
            showContextMenu()
        } else {
            togglePopover(sender)
        }
    }

    private func togglePopover(_ sender: NSStatusBarButton) {
        if popover.isShown {
            popover.performClose(sender)
        } else {
            popover.contentViewController = NSHostingController(
                rootView: PopoverView(vm: viewModel, onQuit: {
                    NSApp.terminate(nil)
                })
            )
            NSApp.activate(ignoringOtherApps: true)
            popover.show(relativeTo: sender.bounds, of: sender, preferredEdge: .minY)
        }
    }

    func popoverDidClose(_ notification: Notification) {
        popover.contentViewController = nil
    }

    private func showContextMenu() {
        let menu = NSMenu()
        let snap = viewModel.snapshot

        if snap.phase == DOKI_PHASE_IDLE {
            menu.addItem(withTitle: "开始专注", action: #selector(menuStart), keyEquivalent: "")
        } else if snap.phase == DOKI_PHASE_PAUSED {
            menu.addItem(withTitle: "继续专注", action: #selector(menuResume), keyEquivalent: "")
            menu.addItem(withTitle: "结束本轮", action: #selector(menuStop), keyEquivalent: "")
        } else {
            menu.addItem(withTitle: "暂停", action: #selector(menuPause), keyEquivalent: "")
            menu.addItem(withTitle: "结束本轮", action: #selector(menuStop), keyEquivalent: "")
        }

        menu.addItem(.separator())
        menu.addItem(withTitle: "试听柔和提示音", action: #selector(menuTestSound), keyEquivalent: "")
        menu.addItem(withTitle: "立即体验微休息", action: #selector(menuTriggerMicroBreak), keyEquivalent: "")
        menu.addItem(withTitle: viewModel.config.muted ? "取消静音" : "静音", action: #selector(menuToggleMute), keyEquivalent: "")
        let showSecItem = NSMenuItem(title: "菜单栏显示秒数", action: #selector(menuToggleShowSeconds), keyEquivalent: "")
        showSecItem.state = viewModel.config.show_seconds_in_menubar ? .on : .off
        menu.addItem(showSecItem)
        menu.addItem(.separator())
        menu.addItem(withTitle: "退出 DokiDoki", action: #selector(menuQuit), keyEquivalent: "q")

        for item in menu.items {
            item.target = self
        }

        statusItem.menu = menu
        statusItem.button?.performClick(nil)
        statusItem.menu = nil
    }

    @objc private func menuStart() { viewModel.startFocus() }
    @objc private func menuPause() { viewModel.pause() }
    @objc private func menuResume() { viewModel.resume() }
    @objc private func menuStop() { viewModel.stop() }
    @objc private func menuTestSound() { viewModel.previewChime() }
    @objc private func menuTriggerMicroBreak() { viewModel.triggerMicroBreakNow() }
    @objc private func menuToggleMute() { viewModel.toggleMute() }
    @objc private func menuToggleShowSeconds() {
        viewModel.updateConfig { $0.show_seconds_in_menubar.toggle() }
    }
    @objc private func menuQuit() { NSApp.terminate(nil) }
}
