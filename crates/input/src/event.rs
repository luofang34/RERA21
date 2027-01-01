//! Normalized input events and input-source tracking.

/// Pointer button index shared across native shells and Web adapters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

impl MouseButton {
    /// Decode a zero-based button index (`0 = left`, `1 = right`, `2 = middle`).
    pub fn from_index(index: u8) -> Option<Self> {
        match index {
            0 => Some(Self::Left),
            1 => Some(Self::Right),
            2 => Some(Self::Middle),
            _ => None,
        }
    }
}

/// Active pointing modality used by the last input event.
///
/// This controls pointer-only behaviors such as drawing a software cursor or
/// enabling edge scrolling. It intentionally does **not** dictate which HUD
/// layout or touch overlay is displayed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InputSource {
    Pointer,
    #[default]
    Touch,
}

/// Host-originated input event delivered by a thin platform adapter when the
/// underlying windowing crate does not expose it directly (e.g. iPadOS indirect
/// pointer, `GCMouse`, `GCKeyboard`, or custom browser bridges).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HostInputEvent {
    CursorMoved { x: f64, y: f64 },
    CursorLeft,
    MouseButton { button: u8, pressed: bool },
    Scroll { dx: f64, dy: f64, continuous: bool },
    PinchZoom { ratio: f64, x: f64, y: f64 },
    Modifiers { flags: u8 },
    Key { hid_usage: u32, pressed: bool },
    PointerDelta { dx: f64, dy: f64 },
    PointerLockChanged { locked: bool },
}
