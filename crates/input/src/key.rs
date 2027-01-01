//! Platform-neutral physical key codes and modifier bitmask.

/// Modifier flags packed into a single byte (`Shift | Ctrl | Alt | Super`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers(u8);

impl Modifiers {
    pub const SHIFT: u8 = 1 << 0;
    pub const CTRL: u8 = 1 << 1;
    pub const ALT: u8 = 1 << 2;
    pub const SUPER: u8 = 1 << 3;

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn from_bits(bits: u8) -> Self {
        Self(bits & (Self::SHIFT | Self::CTRL | Self::ALT | Self::SUPER))
    }

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn shift(self) -> bool {
        self.0 & Self::SHIFT != 0
    }

    pub const fn ctrl(self) -> bool {
        self.0 & Self::CTRL != 0
    }

    pub const fn alt(self) -> bool {
        self.0 & Self::ALT != 0
    }

    pub const fn super_key(self) -> bool {
        self.0 & Self::SUPER != 0
    }
}

/// US-ANSI physical key identity, independent of windowing crate or OS layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PhysicalKey {
    KeyA,
    KeyB,
    KeyC,
    KeyD,
    KeyE,
    KeyF,
    KeyG,
    KeyH,
    KeyI,
    KeyJ,
    KeyK,
    KeyL,
    KeyM,
    KeyN,
    KeyO,
    KeyP,
    KeyQ,
    KeyR,
    KeyS,
    KeyT,
    KeyU,
    KeyV,
    KeyW,
    KeyX,
    KeyY,
    KeyZ,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    Enter,
    Escape,
    Backspace,
    Tab,
    Space,
    Minus,
    Equal,
    BracketLeft,
    BracketRight,
    Backslash,
    Semicolon,
    Quote,
    Backquote,
    Comma,
    Period,
    Slash,
    CapsLock,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    F13,
    F14,
    F15,
    F16,
    F17,
    F18,
    F19,
    F20,
    PrintScreen,
    ScrollLock,
    Pause,
    Insert,
    Home,
    PageUp,
    Delete,
    End,
    PageDown,
    ArrowRight,
    ArrowLeft,
    ArrowDown,
    ArrowUp,
    NumLock,
    NumpadDivide,
    NumpadMultiply,
    NumpadSubtract,
    NumpadAdd,
    NumpadEnter,
    Numpad0,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad7,
    Numpad8,
    Numpad9,
    NumpadDecimal,
    NumpadEqual,
}

impl PhysicalKey {
    /// Map USB HID Usage Page 0x07 (Keyboard/Keypad) codes.
    ///
    /// Modifier usages (`0xE0..=0xE7`) return `None` because modifiers are
    /// tracked separately via [`Modifiers`].
    pub fn from_hid_usage(usage: u32) -> Option<Self> {
        Some(match usage {
            0x04 => Self::KeyA,
            0x05 => Self::KeyB,
            0x06 => Self::KeyC,
            0x07 => Self::KeyD,
            0x08 => Self::KeyE,
            0x09 => Self::KeyF,
            0x0A => Self::KeyG,
            0x0B => Self::KeyH,
            0x0C => Self::KeyI,
            0x0D => Self::KeyJ,
            0x0E => Self::KeyK,
            0x0F => Self::KeyL,
            0x10 => Self::KeyM,
            0x11 => Self::KeyN,
            0x12 => Self::KeyO,
            0x13 => Self::KeyP,
            0x14 => Self::KeyQ,
            0x15 => Self::KeyR,
            0x16 => Self::KeyS,
            0x17 => Self::KeyT,
            0x18 => Self::KeyU,
            0x19 => Self::KeyV,
            0x1A => Self::KeyW,
            0x1B => Self::KeyX,
            0x1C => Self::KeyY,
            0x1D => Self::KeyZ,
            0x1E => Self::Digit1,
            0x1F => Self::Digit2,
            0x20 => Self::Digit3,
            0x21 => Self::Digit4,
            0x22 => Self::Digit5,
            0x23 => Self::Digit6,
            0x24 => Self::Digit7,
            0x25 => Self::Digit8,
            0x26 => Self::Digit9,
            0x27 => Self::Digit0,
            0x28 => Self::Enter,
            0x29 => Self::Escape,
            0x2A => Self::Backspace,
            0x2B => Self::Tab,
            0x2C => Self::Space,
            0x2D => Self::Minus,
            0x2E => Self::Equal,
            0x2F => Self::BracketLeft,
            0x30 => Self::BracketRight,
            0x31 => Self::Backslash,
            0x33 => Self::Semicolon,
            0x34 => Self::Quote,
            0x35 => Self::Backquote,
            0x36 => Self::Comma,
            0x37 => Self::Period,
            0x38 => Self::Slash,
            0x39 => Self::CapsLock,
            0x3A => Self::F1,
            0x3B => Self::F2,
            0x3C => Self::F3,
            0x3D => Self::F4,
            0x3E => Self::F5,
            0x3F => Self::F6,
            0x40 => Self::F7,
            0x41 => Self::F8,
            0x42 => Self::F9,
            0x43 => Self::F10,
            0x44 => Self::F11,
            0x45 => Self::F12,
            0x46 => Self::PrintScreen,
            0x47 => Self::ScrollLock,
            0x48 => Self::Pause,
            0x49 => Self::Insert,
            0x4A => Self::Home,
            0x4B => Self::PageUp,
            0x4C => Self::Delete,
            0x4D => Self::End,
            0x4E => Self::PageDown,
            0x4F => Self::ArrowRight,
            0x50 => Self::ArrowLeft,
            0x51 => Self::ArrowDown,
            0x52 => Self::ArrowUp,
            0x53 => Self::NumLock,
            0x54 => Self::NumpadDivide,
            0x55 => Self::NumpadMultiply,
            0x56 => Self::NumpadSubtract,
            0x57 => Self::NumpadAdd,
            0x58 => Self::NumpadEnter,
            0x59 => Self::Numpad1,
            0x5A => Self::Numpad2,
            0x5B => Self::Numpad3,
            0x5C => Self::Numpad4,
            0x5D => Self::Numpad5,
            0x5E => Self::Numpad6,
            0x5F => Self::Numpad7,
            0x60 => Self::Numpad8,
            0x61 => Self::Numpad9,
            0x62 => Self::Numpad0,
            0x63 => Self::NumpadDecimal,
            0x67 => Self::NumpadEqual,
            0x68 => Self::F13,
            0x69 => Self::F14,
            0x6A => Self::F15,
            0x6B => Self::F16,
            0x6C => Self::F17,
            0x6D => Self::F18,
            0x6E => Self::F19,
            0x6F => Self::F20,
            _ => return None,
        })
    }

    /// Map a W3C `KeyboardEvent.code` string to a [`PhysicalKey`].
    pub fn from_dom_code(code: &str) -> Option<Self> {
        Some(match code {
            "KeyA" => Self::KeyA,
            "KeyB" => Self::KeyB,
            "KeyC" => Self::KeyC,
            "KeyD" => Self::KeyD,
            "KeyE" => Self::KeyE,
            "KeyF" => Self::KeyF,
            "KeyG" => Self::KeyG,
            "KeyH" => Self::KeyH,
            "KeyI" => Self::KeyI,
            "KeyJ" => Self::KeyJ,
            "KeyK" => Self::KeyK,
            "KeyL" => Self::KeyL,
            "KeyM" => Self::KeyM,
            "KeyN" => Self::KeyN,
            "KeyO" => Self::KeyO,
            "KeyP" => Self::KeyP,
            "KeyQ" => Self::KeyQ,
            "KeyR" => Self::KeyR,
            "KeyS" => Self::KeyS,
            "KeyT" => Self::KeyT,
            "KeyU" => Self::KeyU,
            "KeyV" => Self::KeyV,
            "KeyW" => Self::KeyW,
            "KeyX" => Self::KeyX,
            "KeyY" => Self::KeyY,
            "KeyZ" => Self::KeyZ,
            "Digit0" => Self::Digit0,
            "Digit1" => Self::Digit1,
            "Digit2" => Self::Digit2,
            "Digit3" => Self::Digit3,
            "Digit4" => Self::Digit4,
            "Digit5" => Self::Digit5,
            "Digit6" => Self::Digit6,
            "Digit7" => Self::Digit7,
            "Digit8" => Self::Digit8,
            "Digit9" => Self::Digit9,
            "Enter" => Self::Enter,
            "Escape" => Self::Escape,
            "Backspace" => Self::Backspace,
            "Tab" => Self::Tab,
            "Space" => Self::Space,
            "Minus" => Self::Minus,
            "Equal" => Self::Equal,
            "BracketLeft" => Self::BracketLeft,
            "BracketRight" => Self::BracketRight,
            "Backslash" => Self::Backslash,
            "Semicolon" => Self::Semicolon,
            "Quote" => Self::Quote,
            "Backquote" => Self::Backquote,
            "Comma" => Self::Comma,
            "Period" => Self::Period,
            "Slash" => Self::Slash,
            "CapsLock" => Self::CapsLock,
            "F1" => Self::F1,
            "F2" => Self::F2,
            "F3" => Self::F3,
            "F4" => Self::F4,
            "F5" => Self::F5,
            "F6" => Self::F6,
            "F7" => Self::F7,
            "F8" => Self::F8,
            "F9" => Self::F9,
            "F10" => Self::F10,
            "F11" => Self::F11,
            "F12" => Self::F12,
            "F13" => Self::F13,
            "F14" => Self::F14,
            "F15" => Self::F15,
            "F16" => Self::F16,
            "F17" => Self::F17,
            "F18" => Self::F18,
            "F19" => Self::F19,
            "F20" => Self::F20,
            "PrintScreen" => Self::PrintScreen,
            "ScrollLock" => Self::ScrollLock,
            "Pause" => Self::Pause,
            "Insert" => Self::Insert,
            "Home" => Self::Home,
            "PageUp" => Self::PageUp,
            "Delete" => Self::Delete,
            "End" => Self::End,
            "PageDown" => Self::PageDown,
            "ArrowRight" => Self::ArrowRight,
            "ArrowLeft" => Self::ArrowLeft,
            "ArrowDown" => Self::ArrowDown,
            "ArrowUp" => Self::ArrowUp,
            "NumLock" => Self::NumLock,
            "NumpadDivide" => Self::NumpadDivide,
            "NumpadMultiply" => Self::NumpadMultiply,
            "NumpadSubtract" => Self::NumpadSubtract,
            "NumpadAdd" => Self::NumpadAdd,
            "NumpadEnter" => Self::NumpadEnter,
            "Numpad0" => Self::Numpad0,
            "Numpad1" => Self::Numpad1,
            "Numpad2" => Self::Numpad2,
            "Numpad3" => Self::Numpad3,
            "Numpad4" => Self::Numpad4,
            "Numpad5" => Self::Numpad5,
            "Numpad6" => Self::Numpad6,
            "Numpad7" => Self::Numpad7,
            "Numpad8" => Self::Numpad8,
            "Numpad9" => Self::Numpad9,
            "NumpadDecimal" => Self::NumpadDecimal,
            "NumpadEqual" => Self::NumpadEqual,
            _ => return None,
        })
    }

    /// True for non-printable navigation/confirmation keys that should still
    /// reach game dialogs when an OS IME (`insertText:` / `deleteBackward`)
    /// owns text entry.
    pub const fn is_text_editing_passthrough(self) -> bool {
        matches!(
            self,
            Self::Enter
                | Self::NumpadEnter
                | Self::Escape
                | Self::Tab
                | Self::Delete
                | Self::ArrowLeft
                | Self::ArrowRight
                | Self::ArrowUp
                | Self::ArrowDown
                | Self::Home
                | Self::End
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hid_and_dom_codes_map_consistently() {
        assert_eq!(PhysicalKey::from_hid_usage(0x04), Some(PhysicalKey::KeyA));
        assert_eq!(PhysicalKey::from_dom_code("KeyA"), Some(PhysicalKey::KeyA));
        assert_eq!(PhysicalKey::from_hid_usage(0x1D), Some(PhysicalKey::KeyZ));
        assert_eq!(PhysicalKey::from_dom_code("KeyZ"), Some(PhysicalKey::KeyZ));
        assert_eq!(PhysicalKey::from_hid_usage(0x1E), Some(PhysicalKey::Digit1));
        assert_eq!(
            PhysicalKey::from_dom_code("Digit1"),
            Some(PhysicalKey::Digit1)
        );
        assert_eq!(PhysicalKey::from_hid_usage(0x27), Some(PhysicalKey::Digit0));
        assert_eq!(PhysicalKey::from_hid_usage(0x29), Some(PhysicalKey::Escape));
        assert_eq!(
            PhysicalKey::from_hid_usage(0x4F),
            Some(PhysicalKey::ArrowRight)
        );
        assert_eq!(
            PhysicalKey::from_dom_code("ArrowRight"),
            Some(PhysicalKey::ArrowRight)
        );
        assert_eq!(
            PhysicalKey::from_hid_usage(0x58),
            Some(PhysicalKey::NumpadEnter)
        );
        assert_eq!(PhysicalKey::from_hid_usage(0x6F), Some(PhysicalKey::F20));
        for usage in 0xE0..=0xE7 {
            assert_eq!(PhysicalKey::from_hid_usage(usage), None);
        }
        assert_eq!(PhysicalKey::from_hid_usage(0x00), None);
        assert_eq!(PhysicalKey::from_dom_code("Unknown"), None);
    }

    #[test]
    fn modifiers_and_text_passthrough() {
        assert_eq!(Modifiers::from_bits(0), Modifiers::empty());
        let all = Modifiers::from_bits(0b1111_1111);
        assert!(all.shift());
        assert!(all.ctrl());
        assert!(all.alt());
        assert!(all.super_key());
        assert_eq!(all.bits(), 0b1111);

        assert!(PhysicalKey::Enter.is_text_editing_passthrough());
        assert!(PhysicalKey::Escape.is_text_editing_passthrough());
        assert!(PhysicalKey::ArrowLeft.is_text_editing_passthrough());
        assert!(PhysicalKey::Delete.is_text_editing_passthrough());
        assert!(!PhysicalKey::KeyA.is_text_editing_passthrough());
        assert!(!PhysicalKey::Backspace.is_text_editing_passthrough());
    }
}
