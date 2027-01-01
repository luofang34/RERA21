import GameController
import ObjectiveC.runtime
import UIKit
import UIKit.UIGestureRecognizerSubclass

private let modShiftBit: UInt8 = 1
private let modCtrlBit: UInt8 = 2
private let modAltBit: UInt8 = 4
private let modSuperBit: UInt8 = 8

private func modifierBits(from flags: UIKeyModifierFlags) -> UInt8 {
    var bits: UInt8 = 0
    if flags.contains(.shift) { bits |= modShiftBit }
    if flags.contains(.control) { bits |= modCtrlBit }
    if flags.contains(.alternate) { bits |= modAltBit }
    if flags.contains(.command) { bits |= modSuperBit }
    return bits
}

private func modifierBits(from keyboardInput: GCKeyboardInput) -> UInt8 {
    var bits: UInt8 = 0
    if keyboardInput.button(forKeyCode: .leftShift)?.isPressed == true
        || keyboardInput.button(forKeyCode: .rightShift)?.isPressed == true
    {
        bits |= modShiftBit
    }
    if keyboardInput.button(forKeyCode: .leftControl)?.isPressed == true
        || keyboardInput.button(forKeyCode: .rightControl)?.isPressed == true
    {
        bits |= modCtrlBit
    }
    if keyboardInput.button(forKeyCode: .leftAlt)?.isPressed == true
        || keyboardInput.button(forKeyCode: .rightAlt)?.isPressed == true
    {
        bits |= modAltBit
    }
    if keyboardInput.button(forKeyCode: .leftGUI)?.isPressed == true
        || keyboardInput.button(forKeyCode: .rightGUI)?.isPressed == true
    {
        bits |= modSuperBit
    }
    return bits
}

private func physicalPoint(of location: CGPoint, in view: UIView) -> (Double, Double) {
    let scale = Double(view.contentScaleFactor)
    return (Double(location.x) * scale, Double(location.y) * scale)
}

/// Captures indirect pointer (trackpad / mouse) clicks and drags while ignoring
/// direct finger touches and Apple Pencil so `WinitView` continues driving touch controls.
private final class IndirectPointerGestureRecognizer: UIGestureRecognizer {
    private var activeTouch: UITouch?
    private(set) var activeButtons: UInt8 = 0
    var onSyncModifiers: ((UIKeyModifierFlags) -> Void)?

    override init(target: Any?, action: Selector?) {
        super.init(target: target, action: action)
        allowedTouchTypes = [NSNumber(value: UITouch.TouchType.indirectPointer.rawValue)]
        delaysTouchesBegan = true
        delaysTouchesEnded = true
        cancelsTouchesInView = true
    }

    private func buttonIndex(for event: UIEvent?) -> UInt8 {
        guard let mask = event?.buttonMask else { return 0 }
        if mask.contains(.secondary) {
            return 1
        }
        if mask.contains(.button(3)) {
            return 2
        }
        return 0
    }

    private func releaseAllButtons() {
        for button: UInt8 in [0, 1, 2] {
            let bit = UInt8(1 << button)
            if activeButtons & bit != 0 {
                activeButtons &= ~bit
                rera21_ios_mouse_button(button, false)
            }
        }
    }

    func forceRelease() {
        activeTouch = nil
        releaseAllButtons()
        if state == .began || state == .changed {
            state = .cancelled
        }
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        var matched: UITouch?
        for touch in touches {
            if touch.type != .indirectPointer {
                ignore(touch, for: event)
            } else if matched == nil && activeTouch == nil {
                matched = touch
            }
        }
        guard let touch = matched else {
            if activeTouch == nil {
                state = .failed
            }
            return
        }
        guard let view = self.view else {
            state = .failed
            return
        }
        activeTouch = touch
        onSyncModifiers?(event.modifierFlags)
        let (x, y) = physicalPoint(of: touch.location(in: view), in: view)
        rera21_ios_cursor_moved(x, y)
        let button = buttonIndex(for: event)
        activeButtons |= UInt8(1 << button)
        rera21_ios_mouse_button(button, true)
        state = .began
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent) {
        guard let active = activeTouch, touches.contains(active), let view = self.view else {
            return
        }
        onSyncModifiers?(event.modifierFlags)
        let (x, y) = physicalPoint(of: active.location(in: view), in: view)
        rera21_ios_cursor_moved(x, y)
        state = .changed
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) {
        guard let active = activeTouch, touches.contains(active) else {
            return
        }
        if let view = self.view {
            onSyncModifiers?(event.modifierFlags)
            let (x, y) = physicalPoint(of: active.location(in: view), in: view)
            rera21_ios_cursor_moved(x, y)
        }
        activeTouch = nil
        releaseAllButtons()
        state = .ended
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) {
        guard let active = activeTouch, touches.contains(active) else {
            return
        }
        activeTouch = nil
        releaseAllButtons()
        state = .cancelled
    }

    override func reset() {
        super.reset()
        activeTouch = nil
        releaseAllButtons()
    }
}

/// Bridges iPadOS hardware keyboard (`GCKeyboard` + `UIPress` fallback),
/// trackpad/mouse pointer (`UIHoverGestureRecognizer` + `IndirectPointerGestureRecognizer`),
/// two-finger scroll / mouse wheel (`UIPanGestureRecognizer.allowedScrollTypesMask`),
/// trackpad pinch zoom, and system pointer hiding (`UIPointerInteraction`).
final class IPadInputController: NSObject, UIGestureRecognizerDelegate, UIPointerInteractionDelegate {
    static let shared = IPadInputController()

    private weak var attachedView: UIView?
    private weak var attachedViewController: UIViewController?
    private weak var attachedWindowScene: UIWindowScene?
    private var pointerRecognizer: IndirectPointerGestureRecognizer?
    private var pointerInteraction: UIPointerInteraction?
    private var cursorHidden = false
    private var pointerLockRequested = false
    private var isPointerLocked = false
    private var lockedButtons: UInt8 = 0
    private var isMonitoringKeyboard = false
    private var isMonitoringMouse = false
    private var isAppActive = true
    private var lastContinuousScroll = CGPoint.zero
    private var lastDiscreteScroll = CGPoint.zero
    private var lastPinchScale: CGFloat = 1.0
    private var lastModifiers: UInt8 = 0
    private var observers: [NSObjectProtocol] = []
    private var pointerLockInstalled = false
    private var observedIndirectPointer = false
    private var reportedHardwareInput: Bool?

    private var effectivePrefersPointerLocked: Bool {
        pointerLockRequested && isAppActive && !hasModalPresented && !GCMouse.mice().isEmpty
    }

    private var hasModalPresented: Bool {
        guard let root = SceneDelegate.shared?.window?.rootViewController else {
            return false
        }
        return root.presentedViewController != nil
    }

    /// Probe attached hardware keyboard / mouse before Rust creates `Game` so
    /// iPad Pro with Magic Keyboard starts straight in classic desktop HUD mode.
    func detectInitialHardwareInput() {
        updateHardwareInputPresence(force: true)
    }

    private func updateHardwareInputPresence(force: Bool = false) {
        let present =
            GCKeyboard.coalesced != nil
            || !GCMouse.mice().isEmpty
            || observedIndirectPointer
        if force || reportedHardwareInput != present {
            reportedHardwareInput = present
            rera21_ios_set_hardware_input_present(present)
        }
    }

    private func markIndirectPointerObserved() {
        if !observedIndirectPointer {
            observedIndirectPointer = true
            updateHardwareInputPresence()
        }
    }

    private func emitModifiersIfChanged(_ bits: UInt8) {
        if bits != lastModifiers {
            lastModifiers = bits
            rera21_ios_modifiers(bits)
        }
    }

    private func syncFallbackModifiers(_ flags: UIKeyModifierFlags) {
        if GCKeyboard.coalesced == nil {
            emitModifiersIfChanged(modifierBits(from: flags))
        }
    }

    func setAppActive(_ active: Bool) {
        isAppActive = active
        updatePointerLockPreference()
    }

    func install(
        on view: UIView,
        viewController: UIViewController?,
        windowScene: UIWindowScene?
    ) {
        if let windowScene {
            attachedWindowScene = windowScene
        }
        if let viewController {
            attachedViewController = viewController
            if !pointerLockInstalled {
                installPointerLockOverride(on: viewController)
                pointerLockInstalled = true
            }
        }
        if attachedView === view {
            return
        }
        attachedView = view

        let hover = UIHoverGestureRecognizer(target: self, action: #selector(handleHover(_:)))
        hover.delegate = self
        view.addGestureRecognizer(hover)

        let pointer = IndirectPointerGestureRecognizer(target: nil, action: nil)
        pointer.delegate = self
        pointer.onSyncModifiers = { [weak self] flags in
            self?.markIndirectPointerObserved()
            self?.syncFallbackModifiers(flags)
        }
        view.addGestureRecognizer(pointer)
        pointerRecognizer = pointer

        let continuousScroll = UIPanGestureRecognizer(
            target: self,
            action: #selector(handleContinuousScroll(_:))
        )
        continuousScroll.allowedScrollTypesMask = .continuous
        continuousScroll.allowedTouchTypes = []
        continuousScroll.delaysTouchesBegan = false
        continuousScroll.cancelsTouchesInView = false
        continuousScroll.delegate = self
        view.addGestureRecognizer(continuousScroll)

        let discreteScroll = UIPanGestureRecognizer(
            target: self,
            action: #selector(handleDiscreteScroll(_:))
        )
        discreteScroll.allowedScrollTypesMask = .discrete
        discreteScroll.allowedTouchTypes = []
        discreteScroll.delaysTouchesBegan = false
        discreteScroll.cancelsTouchesInView = false
        discreteScroll.delegate = self
        view.addGestureRecognizer(discreteScroll)

        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(handleTrackpadPinch(_:)))
        pinch.allowedTouchTypes = [
            NSNumber(value: UITouch.TouchType.indirect.rawValue),
            NSNumber(value: UITouch.TouchType.indirectPointer.rawValue),
        ]
        pinch.delaysTouchesBegan = false
        pinch.cancelsTouchesInView = false
        pinch.delegate = self
        view.addGestureRecognizer(pinch)

        let interaction = UIPointerInteraction(delegate: self)
        view.addInteraction(interaction)
        pointerInteraction = interaction
    }

    private func installPointerLockOverride(on viewController: UIViewController) {
        guard let cls = object_getClass(viewController) else { return }
        let selector = #selector(getter: UIViewController.prefersPointerLocked)
        let block: @convention(block) (AnyObject) -> Bool = { [weak self] _ in
            self?.effectivePrefersPointerLocked ?? false
        }
        let imp = imp_implementationWithBlock(block)
        if !class_addMethod(cls, selector, imp, "B@:"),
           let existing = class_getInstanceMethod(cls, selector)
        {
            method_setImplementation(existing, imp)
        }
    }

    func updatePointerLockPreference() {
        let apply: () -> Void = { [weak self] in
            self?.attachedViewController?.setNeedsUpdateOfPrefersPointerLocked()
        }
        if Thread.isMainThread {
            apply()
        } else {
            DispatchQueue.main.async(execute: apply)
        }
    }

    fileprivate func setPointerLockRequested(_ requested: Bool) {
        guard pointerLockRequested != requested else { return }
        pointerLockRequested = requested
        updatePointerLockPreference()
    }

    private func releaseLockedButtons() {
        for button: UInt8 in [0, 1, 2] {
            let bit = UInt8(1 << button)
            if lockedButtons & bit != 0 {
                lockedButtons &= ~bit
                rera21_ios_mouse_button(button, false)
            }
        }
    }

    func startMouseMonitoring() {
        if isMonitoringMouse {
            for mouse in GCMouse.mice() {
                bind(mouse: mouse)
            }
            return
        }
        isMonitoringMouse = true
        let center = NotificationCenter.default
        let connect = center.addObserver(
            forName: .GCMouseDidConnect,
            object: nil,
            queue: .main
        ) { [weak self] note in
            if let mouse = note.object as? GCMouse {
                self?.bind(mouse: mouse)
            }
            self?.updateHardwareInputPresence()
            self?.updatePointerLockPreference()
        }
        let disconnect = center.addObserver(
            forName: .GCMouseDidDisconnect,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            guard let self else { return }
            self.releaseLockedButtons()
            self.updateHardwareInputPresence()
            self.updatePointerLockPreference()
        }
        let lockChanged = center.addObserver(
            forName: UIPointerLockState.didChangeNotification,
            object: nil,
            queue: .main
        ) { [weak self] note in
            guard let self else { return }
            if let scene = note.userInfo?[UIPointerLockState.sceneUserInfoKey] as? UIWindowScene {
                if let attached = self.attachedWindowScene, scene !== attached {
                    return
                }
                self.setPointerLocked(scene.pointerLockState?.isLocked ?? false)
            } else {
                self.setPointerLocked(self.attachedWindowScene?.pointerLockState?.isLocked ?? false)
            }
        }
        observers.append(contentsOf: [connect, disconnect, lockChanged])
        for mouse in GCMouse.mice() {
            bind(mouse: mouse)
        }
        if let locked = attachedWindowScene?.pointerLockState?.isLocked {
            setPointerLocked(locked)
        }
    }

    private func setPointerLocked(_ locked: Bool) {
        guard isPointerLocked != locked else { return }
        isPointerLocked = locked
        if !locked {
            releaseLockedButtons()
        }
        rera21_ios_pointer_lock_changed(locked)
    }

    private func bind(mouse: GCMouse) {
        mouse.handlerQueue = .main
        guard let mouseInput = mouse.mouseInput else { return }
        mouseInput.mouseMovedHandler = { [weak self] _, deltaX, deltaY in
            guard let self, self.isPointerLocked, self.isAppActive, !self.hasModalPresented else {
                return
            }
            // GCMouse reports Y-up; UIKit and the canvas use Y-down.
            rera21_ios_pointer_delta(Double(deltaX), Double(-deltaY))
        }
        let bindButton: (GCDeviceButtonInput?, UInt8) -> Void = { [weak self] button, index in
            button?.pressedChangedHandler = { [weak self] _, _, pressed in
                guard let self, self.isPointerLocked, self.isAppActive, !self.hasModalPresented else {
                    return
                }
                let bit = UInt8(1 << index)
                let wasPressed = (self.lockedButtons & bit) != 0
                guard wasPressed != pressed else { return }
                if pressed {
                    self.lockedButtons |= bit
                } else {
                    self.lockedButtons &= ~bit
                }
                rera21_ios_mouse_button(index, pressed)
            }
        }
        bindButton(mouseInput.leftButton, 0)
        bindButton(mouseInput.rightButton, 1)
        bindButton(mouseInput.middleButton, 2)
        mouseInput.scroll.valueChangedHandler = { [weak self] _, xValue, yValue in
            guard let self, self.isPointerLocked, self.isAppActive, !self.hasModalPresented else {
                return
            }
            let dx = Double(xValue) * 12.0
            let dy = Double(yValue) * 12.0
            if dx != 0 || dy != 0 {
                rera21_ios_scroll(dx, dy, true)
            }
        }
    }

    func startKeyboardMonitoring() {
        if isMonitoringKeyboard {
            if let keyboard = GCKeyboard.coalesced {
                bind(keyboard: keyboard)
            }
            return
        }
        isMonitoringKeyboard = true
        let center = NotificationCenter.default
        let connect = center.addObserver(
            forName: .GCKeyboardDidConnect,
            object: nil,
            queue: .main
        ) { [weak self] note in
            if let keyboard = note.object as? GCKeyboard {
                self?.bind(keyboard: keyboard)
            }
            self?.updateHardwareInputPresence()
        }
        let disconnect = center.addObserver(
            forName: .GCKeyboardDidDisconnect,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            self?.emitModifiersIfChanged(0)
            self?.updateHardwareInputPresence()
        }
        observers.append(contentsOf: [connect, disconnect])
        if let keyboard = GCKeyboard.coalesced {
            bind(keyboard: keyboard)
        }
        updateHardwareInputPresence()
    }

    private func bind(keyboard: GCKeyboard) {
        keyboard.handlerQueue = .main
        keyboard.keyboardInput?.keyChangedHandler = { [weak self] keyboardInput, _, keyCode, pressed in
            guard let self else { return }
            let mods = modifierBits(from: keyboardInput)
            self.emitModifiersIfChanged(mods)
            let usage = UInt32(keyCode.rawValue)
            if (0xE0...0xE7).contains(usage) {
                return
            }
            if pressed && (!self.isAppActive || self.hasModalPresented) {
                return
            }
            rera21_ios_key(usage, pressed)
        }
    }

    func handlePressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) -> Bool {
        let isEditing = attachedView?.isFirstResponder == true
        let modal = hasModalPresented
        let modFlags = event?.modifierFlags ?? []
        if isEditing || modal {
            if !modal && GCKeyboard.coalesced == nil {
                emitModifiersIfChanged(modifierBits(from: modFlags))
                for press in presses {
                    if let key = press.key {
                        let usage = UInt32(key.keyCode.rawValue)
                        if !(0xE0...0xE7).contains(usage) {
                            rera21_ios_key(usage, true)
                        }
                    }
                }
            }
            return false
        }
        if presses.contains(where: { ($0.key?.modifierFlags ?? modFlags).contains(.command) }) {
            let isCmdG = presses.allSatisfy { press in
                guard let key = press.key else { return false }
                return key.keyCode.rawValue == 0x0A && key.modifierFlags.contains(.command)
            }
            if !isCmdG {
                return false
            }
        }
        if GCKeyboard.coalesced == nil {
            emitModifiersIfChanged(modifierBits(from: modFlags))
            for press in presses {
                if let key = press.key {
                    let usage = UInt32(key.keyCode.rawValue)
                    if !(0xE0...0xE7).contains(usage) {
                        rera21_ios_key(usage, true)
                    }
                }
            }
        }
        return true
    }

    func handlePressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) -> Bool {
        let isEditing = attachedView?.isFirstResponder == true
        let modal = hasModalPresented
        let modFlags = event?.modifierFlags ?? []
        if isEditing || modal {
            if !modal && GCKeyboard.coalesced == nil {
                emitModifiersIfChanged(modifierBits(from: modFlags))
                for press in presses {
                    if let key = press.key {
                        let usage = UInt32(key.keyCode.rawValue)
                        if !(0xE0...0xE7).contains(usage) {
                            rera21_ios_key(usage, false)
                        }
                    }
                }
            }
            return false
        }
        if presses.contains(where: { ($0.key?.modifierFlags ?? modFlags).contains(.command) }) {
            let isCmdG = presses.allSatisfy { press in
                guard let key = press.key else { return false }
                return key.keyCode.rawValue == 0x0A && key.modifierFlags.contains(.command)
            }
            if !isCmdG {
                return false
            }
        }
        if GCKeyboard.coalesced == nil {
            emitModifiersIfChanged(modifierBits(from: modFlags))
            for press in presses {
                if let key = press.key {
                    let usage = UInt32(key.keyCode.rawValue)
                    if !(0xE0...0xE7).contains(usage) {
                        rera21_ios_key(usage, false)
                    }
                }
            }
        }
        return true
    }

    func handlePressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) -> Bool {
        handlePressesEnded(presses, with: event)
    }

    func resetTransientState() {
        pointerRecognizer?.forceRelease()
        releaseLockedButtons()
        if isPointerLocked {
            setPointerLocked(false)
        } else {
            rera21_ios_cursor_left()
        }
        updatePointerLockPreference()
        emitModifiersIfChanged(0)
        lastContinuousScroll = .zero
        lastDiscreteScroll = .zero
        lastPinchScale = 1.0
    }

    fileprivate func setCursorHidden(_ hidden: Bool) {
        guard cursorHidden != hidden else { return }
        cursorHidden = hidden
        pointerInteraction?.invalidate()
    }

    @objc private func handleHover(_ recognizer: UIHoverGestureRecognizer) {
        if isPointerLocked {
            return
        }
        guard let view = attachedView else { return }
        let location = recognizer.location(in: view)
        switch recognizer.state {
        case .began, .changed:
            markIndirectPointerObserved()
            syncFallbackModifiers(recognizer.modifierFlags)
            let (x, y) = physicalPoint(of: location, in: view)
            rera21_ios_cursor_moved(x, y)
        case .ended, .cancelled:
            let hasActiveButton = (pointerRecognizer?.activeButtons ?? 0) != 0
            guard !hasActiveButton else { return }
            if isAppActive && !hasModalPresented {
                if !view.bounds.insetBy(dx: 8, dy: 8).contains(location) {
                    let clampedX = min(max(location.x, 0), max(view.bounds.width - 0.5, 0))
                    let clampedY = min(max(location.y, 0), max(view.bounds.height - 0.5, 0))
                    let (x, y) = physicalPoint(of: CGPoint(x: clampedX, y: clampedY), in: view)
                    rera21_ios_cursor_moved(x, y)
                }
            } else {
                rera21_ios_cursor_left()
            }
        default:
            break
        }
    }

    @objc private func handleContinuousScroll(_ recognizer: UIPanGestureRecognizer) {
        guard let view = attachedView else { return }
        let translation = recognizer.translation(in: view)
        switch recognizer.state {
        case .began:
            markIndirectPointerObserved()
            syncFallbackModifiers(recognizer.modifierFlags)
            let (x, y) = physicalPoint(of: recognizer.location(in: view), in: view)
            rera21_ios_cursor_moved(x, y)
            lastContinuousScroll = translation
        case .changed:
            let dx = Double(translation.x - lastContinuousScroll.x)
            let dy = Double(translation.y - lastContinuousScroll.y)
            lastContinuousScroll = translation
            if dx != 0 || dy != 0 {
                rera21_ios_scroll(dx, dy, true)
            }
        case .ended, .cancelled, .failed:
            lastContinuousScroll = .zero
        default:
            break
        }
    }

    @objc private func handleDiscreteScroll(_ recognizer: UIPanGestureRecognizer) {
        guard let view = attachedView else { return }
        let translation = recognizer.translation(in: view)
        switch recognizer.state {
        case .began:
            syncFallbackModifiers(recognizer.modifierFlags)
            let (x, y) = physicalPoint(of: recognizer.location(in: view), in: view)
            rera21_ios_cursor_moved(x, y)
            lastDiscreteScroll = translation
        case .changed:
            let dx = Double(translation.x - lastDiscreteScroll.x)
            let dy = Double(translation.y - lastDiscreteScroll.y)
            lastDiscreteScroll = translation
            if dx != 0 || dy != 0 {
                rera21_ios_scroll(dx, dy, false)
            }
        case .ended, .cancelled, .failed:
            lastDiscreteScroll = .zero
        default:
            break
        }
    }

    @objc private func handleTrackpadPinch(_ recognizer: UIPinchGestureRecognizer) {
        guard let view = attachedView else { return }
        switch recognizer.state {
        case .began:
            syncFallbackModifiers(recognizer.modifierFlags)
            lastPinchScale = recognizer.scale
        case .changed:
            let current = recognizer.scale
            let previous = lastPinchScale
            lastPinchScale = current
            if previous > 0 && current > 0 {
                let ratio = Double(current / previous)
                let (x, y) = physicalPoint(of: recognizer.location(in: view), in: view)
                rera21_ios_pinch_zoom(ratio, x, y)
            }
        case .ended, .cancelled, .failed:
            lastPinchScale = 1.0
        default:
            break
        }
    }

    func gestureRecognizer(
        _ gestureRecognizer: UIGestureRecognizer,
        shouldRecognizeSimultaneouslyWith otherGestureRecognizer: UIGestureRecognizer
    ) -> Bool {
        true
    }

    func pointerInteraction(
        _ interaction: UIPointerInteraction,
        styleFor region: UIPointerRegion
    ) -> UIPointerStyle? {
        cursorHidden ? UIPointerStyle.hidden() : nil
    }
}

@_cdecl("rera21_ios_set_cursor_hidden")
public func rera21_ios_set_cursor_hidden(_ hidden: Bool) {
    let apply = {
        IPadInputController.shared.setCursorHidden(hidden)
    }
    if Thread.isMainThread {
        apply()
    } else {
        DispatchQueue.main.async(execute: apply)
    }
}

@_cdecl("rera21_ios_set_pointer_lock")
public func rera21_ios_set_pointer_lock(_ locked: Bool) {
    let apply = {
        IPadInputController.shared.setPointerLockRequested(locked)
    }
    if Thread.isMainThread {
        apply()
    } else {
        DispatchQueue.main.async(execute: apply)
    }
}
