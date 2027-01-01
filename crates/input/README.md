# rera21-input

Zero-dependency, `#![forbid(unsafe_code)]` input core designed to be shared across platforms (`desktop`, `iOS`, `Android`, `HarmonyOS`, `Web`) and reusable by other canvas/RTS games.

## 4-Layer Architecture

1. **L1 — Host Capture** (`apps/ios`, `apps/desktop`, `apps/web`, `apps/android`)
   - Captures OS/DOM events (UIKit, `GCKeyboard`, `GCMouse`, `winit`, DOM `PointerEvent`/`KeyboardEvent`).
   - Translates them into normalized [`HostInputEvent`] values and executes host callbacks (pointer lock, system cursor visibility, IME, hardware-input presence).
2. **L2 — Shared Input Core** (`crates/input`, this crate)
   - [`key`]: OS-independent `PhysicalKey`, `Modifiers`, USB HID Usage Page `0x07` and W3C `KeyboardEvent.code` mappers, and IME passthrough rules.
   - [`event`]: `MouseButton`, `InputSource` (`Pointer` vs `Touch`), and `HostInputEvent`.
   - [`pointer`]: HiDPI letterboxed relative motion clamping (`clamp_advance`), shared `PointerLockPolicy`, and continuous trackpad `ScrollAccumulator`.
   - [`touch`]: HUD-independent `CanvasTouch` multi-touch gesture router driven solely by monotonic millisecond timestamps (`u64`) and host-supplied hit-test closures.
3. **L3 — Game Intent Layer** (`crates/engine-core`)
   - Maps L2 outputs to game commands (`Chord`, camera pan/zoom, sidebar scroll, pointer actions).
4. **L4 — Visual HUD Chrome** (decoupled from `InputSource`)
   - Whether a device renders the classic desktop HUD or an optional mobile touch overlay depends on **device form factor, attached hardware peripherals, or explicit user preference** — never merely because a finger briefly touched the screen.
   - For example, on an iPad Pro with a Magic Keyboard or mouse attached, the game launches and stays in classic desktop HUD mode while still honoring direct finger gestures via `CanvasTouch`.

## Cross-Game Reuse

Because `rera21-input` has zero external dependencies and depends on neither `rera21-sim` nor `rera21-engine-core`, its modules can be extracted or consumed directly by any other 2D/3D canvas game, strategy viewer, or Wasm client.
