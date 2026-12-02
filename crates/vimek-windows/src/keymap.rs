//! Virtual keys to the characters the US layout types. VIMEK works on top of the English layout
//! (other layouts are let through untouched), so this never needs `ToUnicode`, which would
//! disturb dead-key state in the application.

/// What a key means to the engine.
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

pub fn classify(vk: u16, shift: bool, caps: bool) -> KeyKind {
    match vk {
        0x08 => KeyKind::Backspace,
        0x1B => KeyKind::Escape,
        0x0D => KeyKind::Char('\n'),
        0x09 => KeyKind::Char('\t'),
        0x20 => KeyKind::Char(' '),
        0x41..=0x5A => {
            let c = (vk as u8 + 32) as char;
            KeyKind::Char(if shift != caps { c.to_ascii_uppercase() } else { c })
        }
        0x30..=0x39 => {
            let i = (vk - 0x30) as usize;
            KeyKind::Char(if shift { b")!@#$%^&*("[i] as char } else { (b'0' + i as u8) as char })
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
        // Shift, Ctrl, Alt, Win, Caps/Num/Scroll Lock, IME and media keys.
        0x10..=0x12 | 0xA0..=0xA5 | 0x5B | 0x5C | 0x14 | 0x90 | 0x91 | 0x15..=0x1A | 0x1C..=0x1F | 0xAD..=0xB7 => {
            KeyKind::Ignore
        }
        _ => KeyKind::Break,
    }
}

/// Modifier bit for a virtual key (`vimek_core::shortcut` bits), with its side: 0 left, 1 right.
pub fn modifier(vk: u16) -> Option<(u8, usize)> {
    use vimek_core::shortcut::{ALT, CONTROL, SHIFT, WIN};
    Some(match vk {
        0xA2 | 0x11 => (CONTROL, 0),
        0xA3 => (CONTROL, 1),
        0xA4 | 0x12 => (ALT, 0),
        0xA5 => (ALT, 1),
        0x5B => (WIN, 0),
        0x5C => (WIN, 1),
        0xA0 | 0x10 => (SHIFT, 0),
        0xA1 => (SHIFT, 1),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_digits_and_symbols() {
        assert_eq!(classify(0x41, false, false), KeyKind::Char('a'));
        assert_eq!(classify(0x41, true, false), KeyKind::Char('A'));
        assert_eq!(classify(0x41, true, true), KeyKind::Char('a'));
        assert_eq!(classify(0x31, false, false), KeyKind::Char('1'));
        assert_eq!(classify(0x31, true, false), KeyKind::Char('!'));
        assert_eq!(classify(0xDB, false, false), KeyKind::Char('['));
        assert_eq!(classify(0xBF, true, false), KeyKind::Char('?'));
        assert_eq!(classify(0x25, false, false), KeyKind::Break); // Left
        assert_eq!(classify(0xA0, false, false), KeyKind::Ignore);
        assert_eq!(modifier(0xA3), Some((vimek_core::shortcut::CONTROL, 1)));
    }
}
