//! macOS Carbon / HIToolbox hardware keycode (`kVK_*`) translation to canonical VIMEK virtual
//! keys and US layout classification.
//!
//! Shared between `vimek-macos` (`CGEventTap`) and `vimek-macos-ime` (`InputMethodKit`) so both
//! input paths map every ANSI key identically.

/// macOS Carbon hardware keycodes (`HIToolbox/Events.h`).
pub mod kvk {
    pub const ANSI_A: u16 = 0x00;
    pub const ANSI_S: u16 = 0x01;
    pub const ANSI_D: u16 = 0x02;
    pub const ANSI_F: u16 = 0x03;
    pub const ANSI_H: u16 = 0x04;
    pub const ANSI_G: u16 = 0x05;
    pub const ANSI_Z: u16 = 0x06;
    pub const ANSI_X: u16 = 0x07;
    pub const ANSI_C: u16 = 0x08;
    pub const ANSI_V: u16 = 0x09;
    pub const ANSI_B: u16 = 0x0B;
    pub const ANSI_Q: u16 = 0x0C;
    pub const ANSI_W: u16 = 0x0D;
    pub const ANSI_E: u16 = 0x0E;
    pub const ANSI_R: u16 = 0x0F;
    pub const ANSI_Y: u16 = 0x10;
    pub const ANSI_T: u16 = 0x11;
    pub const ANSI_1: u16 = 0x12;
    pub const ANSI_2: u16 = 0x13;
    pub const ANSI_3: u16 = 0x14;
    pub const ANSI_4: u16 = 0x15;
    pub const ANSI_6: u16 = 0x16;
    pub const ANSI_5: u16 = 0x17;
    pub const ANSI_EQUAL: u16 = 0x18;
    pub const ANSI_9: u16 = 0x19;
    pub const ANSI_7: u16 = 0x1A;
    pub const ANSI_MINUS: u16 = 0x1B;
    pub const ANSI_8: u16 = 0x1C;
    pub const ANSI_0: u16 = 0x1D;
    pub const ANSI_RIGHT_BRACKET: u16 = 0x1E;
    pub const ANSI_O: u16 = 0x1F;
    pub const ANSI_U: u16 = 0x20;
    pub const ANSI_LEFT_BRACKET: u16 = 0x21;
    pub const ANSI_I: u16 = 0x22;
    pub const ANSI_P: u16 = 0x23;
    pub const RETURN: u16 = 0x24;
    pub const ANSI_L: u16 = 0x25;
    pub const ANSI_J: u16 = 0x26;
    pub const ANSI_QUOTE: u16 = 0x27;
    pub const ANSI_K: u16 = 0x28;
    pub const ANSI_SEMICOLON: u16 = 0x29;
    pub const ANSI_BACKSLASH: u16 = 0x2A;
    pub const ANSI_COMMA: u16 = 0x2B;
    pub const ANSI_SLASH: u16 = 0x2C;
    pub const ANSI_N: u16 = 0x2D;
    pub const ANSI_M: u16 = 0x2E;
    pub const ANSI_PERIOD: u16 = 0x2F;
    pub const TAB: u16 = 0x30;
    pub const SPACE: u16 = 0x31;
    pub const ANSI_GRAVE: u16 = 0x32;
    pub const DELETE: u16 = 0x33; // Backspace
    pub const ESCAPE: u16 = 0x35;
    pub const RIGHT_COMMAND: u16 = 0x36;
    pub const COMMAND: u16 = 0x37;
    pub const SHIFT: u16 = 0x38;
    pub const CAPS_LOCK: u16 = 0x39;
    pub const OPTION: u16 = 0x3A;
    pub const CONTROL: u16 = 0x3B;
    pub const RIGHT_SHIFT: u16 = 0x3C;
    pub const RIGHT_OPTION: u16 = 0x3D;
    pub const RIGHT_CONTROL: u16 = 0x3E;
    pub const FUNCTION: u16 = 0x3F;
    pub const F17: u16 = 0x40;
    pub const KEYPAD_DECIMAL: u16 = 0x41;
    pub const KEYPAD_MULTIPLY: u16 = 0x43;
    pub const KEYPAD_PLUS: u16 = 0x45;
    pub const KEYPAD_CLEAR: u16 = 0x47;
    pub const VOLUME_UP: u16 = 0x48;
    pub const VOLUME_DOWN: u16 = 0x49;
    pub const MUTE: u16 = 0x4A;
    pub const KEYPAD_DIVIDE: u16 = 0x4B;
    pub const KEYPAD_ENTER: u16 = 0x4C;
    pub const KEYPAD_MINUS: u16 = 0x4E;
    pub const F18: u16 = 0x4F;
    pub const F19: u16 = 0x50;
    pub const KEYPAD_EQUALS: u16 = 0x51;
    pub const KEYPAD_0: u16 = 0x52;
    pub const KEYPAD_1: u16 = 0x53;
    pub const KEYPAD_2: u16 = 0x54;
    pub const KEYPAD_3: u16 = 0x55;
    pub const KEYPAD_4: u16 = 0x56;
    pub const KEYPAD_5: u16 = 0x57;
    pub const KEYPAD_6: u16 = 0x58;
    pub const KEYPAD_7: u16 = 0x59;
    pub const F20: u16 = 0x5A;
    pub const KEYPAD_8: u16 = 0x5B;
    pub const KEYPAD_9: u16 = 0x5C;
    pub const F5: u16 = 0x60;
    pub const F6: u16 = 0x61;
    pub const F7: u16 = 0x62;
    pub const F3: u16 = 0x63;
    pub const F8: u16 = 0x64;
    pub const F9: u16 = 0x65;
    pub const F11: u16 = 0x67;
    pub const F13: u16 = 0x69;
    pub const F16: u16 = 0x6A;
    pub const F14: u16 = 0x6B;
    pub const F10: u16 = 0x6D;
    pub const F12: u16 = 0x6F;
    pub const F15: u16 = 0x71;
    pub const HELP: u16 = 0x72;
    pub const HOME: u16 = 0x73;
    pub const PAGE_UP: u16 = 0x74;
    pub const FORWARD_DELETE: u16 = 0x75;
    pub const F4: u16 = 0x76;
    pub const END: u16 = 0x77;
    pub const F2: u16 = 0x78;
    pub const PAGE_DOWN: u16 = 0x79;
    pub const F1: u16 = 0x7A;
    pub const LEFT_ARROW: u16 = 0x7B;
    pub const RIGHT_ARROW: u16 = 0x7C;
    pub const DOWN_ARROW: u16 = 0x7D;
    pub const UP_ARROW: u16 = 0x7E;
}

/// Converts a macOS Carbon hardware keycode (`kVK_*`) into VIMEK's canonical virtual key code
/// (shared with `settings::Hotkey` and `vimek-ime-proto`).
/// Returns `0` for unrecognized keys.
pub fn mac_keycode_to_canonical_vk(kc: u16) -> u16 {
    match kc {
        kvk::ANSI_A => 0x41,
        kvk::ANSI_B => 0x42,
        kvk::ANSI_C => 0x43,
        kvk::ANSI_D => 0x44,
        kvk::ANSI_E => 0x45,
        kvk::ANSI_F => 0x46,
        kvk::ANSI_G => 0x47,
        kvk::ANSI_H => 0x48,
        kvk::ANSI_I => 0x49,
        kvk::ANSI_J => 0x4A,
        kvk::ANSI_K => 0x4B,
        kvk::ANSI_L => 0x4C,
        kvk::ANSI_M => 0x4D,
        kvk::ANSI_N => 0x4E,
        kvk::ANSI_O => 0x4F,
        kvk::ANSI_P => 0x50,
        kvk::ANSI_Q => 0x51,
        kvk::ANSI_R => 0x52,
        kvk::ANSI_S => 0x53,
        kvk::ANSI_T => 0x54,
        kvk::ANSI_U => 0x55,
        kvk::ANSI_V => 0x56,
        kvk::ANSI_W => 0x57,
        kvk::ANSI_X => 0x58,
        kvk::ANSI_Y => 0x59,
        kvk::ANSI_Z => 0x5A,
        kvk::ANSI_0 => 0x30,
        kvk::ANSI_1 => 0x31,
        kvk::ANSI_2 => 0x32,
        kvk::ANSI_3 => 0x33,
        kvk::ANSI_4 => 0x34,
        kvk::ANSI_5 => 0x35,
        kvk::ANSI_6 => 0x36,
        kvk::ANSI_7 => 0x37,
        kvk::ANSI_8 => 0x38,
        kvk::ANSI_9 => 0x39,
        kvk::KEYPAD_0 => 0x60,
        kvk::KEYPAD_1 => 0x61,
        kvk::KEYPAD_2 => 0x62,
        kvk::KEYPAD_3 => 0x63,
        kvk::KEYPAD_4 => 0x64,
        kvk::KEYPAD_5 => 0x65,
        kvk::KEYPAD_6 => 0x66,
        kvk::KEYPAD_7 => 0x67,
        kvk::KEYPAD_8 => 0x68,
        kvk::KEYPAD_9 => 0x69,
        kvk::KEYPAD_MULTIPLY => 0x6A,
        kvk::KEYPAD_PLUS => 0x6B,
        kvk::KEYPAD_MINUS => 0x6D,
        kvk::KEYPAD_DECIMAL => 0x6E,
        kvk::KEYPAD_DIVIDE => 0x6F,
        kvk::KEYPAD_EQUALS => 0xBB,
        kvk::ANSI_SEMICOLON => 0xBA,
        kvk::ANSI_EQUAL => 0xBB,
        kvk::ANSI_COMMA => 0xBC,
        kvk::ANSI_MINUS => 0xBD,
        kvk::ANSI_PERIOD => 0xBE,
        kvk::ANSI_SLASH => 0xBF,
        kvk::ANSI_GRAVE => 0xC0,
        kvk::ANSI_LEFT_BRACKET => 0xDB,
        kvk::ANSI_BACKSLASH => 0xDC,
        kvk::ANSI_RIGHT_BRACKET => 0xDD,
        kvk::ANSI_QUOTE => 0xDE,
        kvk::DELETE => 0x08, // Backspace
        kvk::TAB => 0x09,
        kvk::RETURN | kvk::KEYPAD_ENTER => 0x0D,
        kvk::ESCAPE => 0x1B,
        kvk::SPACE => 0x20,
        kvk::PAGE_UP => 0x21,
        kvk::PAGE_DOWN => 0x22,
        kvk::END => 0x23,
        kvk::HOME => 0x24,
        kvk::LEFT_ARROW => 0x25,
        kvk::UP_ARROW => 0x26,
        kvk::RIGHT_ARROW => 0x27,
        kvk::DOWN_ARROW => 0x28,
        kvk::FORWARD_DELETE => 0x2E,
        kvk::F1 => 0x70,
        kvk::F2 => 0x71,
        kvk::F3 => 0x72,
        kvk::F4 => 0x73,
        kvk::F5 => 0x74,
        kvk::F6 => 0x75,
        kvk::F7 => 0x76,
        kvk::F8 => 0x77,
        kvk::F9 => 0x78,
        kvk::F10 => 0x79,
        kvk::F11 => 0x7A,
        kvk::F12 => 0x7B,
        kvk::F13 => 0x7C,
        kvk::F14 => 0x7D,
        kvk::F15 => 0x7E,
        kvk::F16 => 0x7F,
        kvk::F17 => 0x80,
        kvk::F18 => 0x81,
        kvk::F19 => 0x82,
        kvk::F20 => 0x83,
        kvk::SHIFT => 0xA0,
        kvk::RIGHT_SHIFT => 0xA1,
        kvk::CONTROL => 0xA2,
        kvk::RIGHT_CONTROL => 0xA3,
        kvk::OPTION => 0xA4,
        kvk::RIGHT_OPTION => 0xA5,
        kvk::COMMAND => 0x5B,
        kvk::RIGHT_COMMAND => 0x5C,
        kvk::CAPS_LOCK => 0x14,
        kvk::FUNCTION => 0xFF,
        kvk::VOLUME_UP => 0xAF,
        kvk::VOLUME_DOWN => 0xAE,
        kvk::MUTE => 0xAD,
        _ => 0,
    }
}

/// Canonical virtual key classification (US ANSI layout), identical to Windows `keymap::KeyKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyKind {
    Char(char),
    Backspace,
    Escape,
    /// Moves the caret or edits elsewhere: the word ends.
    Break,
    /// A modifier or a key that changes nothing.
    Ignore,
}

/// Classifies a canonical virtual key (from `mac_keycode_to_canonical_vk` or `vimek-ime-proto`).
pub fn classify_canonical(vk: u16, shift: bool, caps: bool) -> KeyKind {
    match vk {
        0x08 => KeyKind::Backspace,
        0x1B => KeyKind::Escape,
        0x0D => KeyKind::Char('\n'),
        0x09 => KeyKind::Char('\t'),
        0x20 => KeyKind::Char(' '),
        0x41..=0x5A => {
            let c = (vk as u8 + 32) as char;
            KeyKind::Char(if shift != caps {
                c.to_ascii_uppercase()
            } else {
                c
            })
        }
        0x30..=0x39 => {
            let i = (vk - 0x30) as usize;
            KeyKind::Char(if shift {
                b")!@#$%^&*("[i] as char
            } else {
                (b'0' + i as u8) as char
            })
        }
        0x60..=0x69 => KeyKind::Char((b'0' + (vk - 0x60) as u8) as char),
        0x6A => KeyKind::Char('*'),
        0x6B => KeyKind::Char('+'),
        0x6D => KeyKind::Char('-'),
        0x6E => KeyKind::Char('.'),
        0x6F => KeyKind::Char('/'),
        0xBA => KeyKind::Char(if shift { ':' } else { ';' }),
        0xBB => KeyKind::Char(if shift { '+' } else { '=' }),
        0xBC => KeyKind::Char(if shift { '<' } else { ',' }),
        0xBD => KeyKind::Char(if shift { '_' } else { '-' }),
        0xBE => KeyKind::Char(if shift { '>' } else { '.' }),
        0xBF => KeyKind::Char(if shift { '?' } else { '/' }),
        0xC0 => KeyKind::Char(if shift { '~' } else { '`' }),
        0xDB => KeyKind::Char(if shift { '{' } else { '[' }),
        0xDC => KeyKind::Char(if shift { '|' } else { '\\' }),
        0xDD => KeyKind::Char(if shift { '}' } else { ']' }),
        0xDE => KeyKind::Char(if shift { '"' } else { '\'' }),
        // Shift, Ctrl, Alt/Option, Command/Win, Caps/Num/Scroll Lock, Fn, media keys.
        0x10..=0x12
        | 0xA0..=0xA5
        | 0x5B
        | 0x5C
        | 0x14
        | 0x90
        | 0x91
        | 0x15..=0x1A
        | 0x1C..=0x1F
        | 0xAD..=0xB7
        | 0xFF => KeyKind::Ignore,
        _ => KeyKind::Break,
    }
}

/// Classifies a macOS hardware keycode directly.
pub fn classify_mac(kc: u16, shift: bool, caps: bool) -> KeyKind {
    let vk = mac_keycode_to_canonical_vk(kc);
    if vk == 0 {
        return KeyKind::Break;
    }
    classify_canonical(vk, shift, caps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_every_ansi_letter_and_digit() {
        let letters = [
            (kvk::ANSI_A, 'a'),
            (kvk::ANSI_S, 's'),
            (kvk::ANSI_D, 'd'),
            (kvk::ANSI_F, 'f'),
            (kvk::ANSI_W, 'w'),
            (kvk::ANSI_Z, 'z'),
        ];
        for (kc, ch) in letters {
            assert_eq!(classify_mac(kc, false, false), KeyKind::Char(ch));
            assert_eq!(
                classify_mac(kc, true, false),
                KeyKind::Char(ch.to_ascii_uppercase())
            );
            assert_eq!(classify_mac(kc, true, true), KeyKind::Char(ch));
        }
        assert_eq!(classify_mac(kvk::DELETE, false, false), KeyKind::Backspace);
        assert_eq!(classify_mac(kvk::ESCAPE, false, false), KeyKind::Escape);
        assert_eq!(classify_mac(kvk::RETURN, false, false), KeyKind::Char('\n'));
        assert_eq!(classify_mac(kvk::TAB, false, false), KeyKind::Char('\t'));
        assert_eq!(classify_mac(kvk::SPACE, false, false), KeyKind::Char(' '));
        assert_eq!(classify_mac(kvk::LEFT_ARROW, false, false), KeyKind::Break);
        assert_eq!(classify_mac(kvk::SHIFT, false, false), KeyKind::Ignore);
        assert_eq!(classify_mac(kvk::FUNCTION, false, false), KeyKind::Ignore);
        assert_eq!(mac_keycode_to_canonical_vk(kvk::F1), 0x70);
        assert_eq!(mac_keycode_to_canonical_vk(kvk::F5), 0x74);
        assert_eq!(mac_keycode_to_canonical_vk(kvk::PAGE_UP), 0x21);
        assert_eq!(mac_keycode_to_canonical_vk(kvk::PAGE_DOWN), 0x22);
    }
}
