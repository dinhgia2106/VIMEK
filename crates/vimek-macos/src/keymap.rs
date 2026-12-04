//! macOS hardware keycode translation and device-dependent modifier decoding.

pub use vimek_macos_ime::keymap::{
    classify_canonical, classify_mac, kvk, mac_keycode_to_canonical_vk, KeyKind,
};
use vimek_core::shortcut::{ALT, CONTROL, SHIFT, WIN};

// Device-independent CGEventFlags masks.
pub const CG_FLAG_CAPS_LOCK: u64 = 0x0001_0000;
pub const CG_FLAG_SHIFT: u64 = 0x0002_0000;
pub const CG_FLAG_CONTROL: u64 = 0x0004_0000;
pub const CG_FLAG_ALTERNATE: u64 = 0x0008_0000;
pub const CG_FLAG_COMMAND: u64 = 0x0010_0000;

// Device-dependent left/right modifier masks from IOKit/hidsystem/IOLLEvent.h.
pub const NX_DEVICE_LCTL: u64 = 0x0000_0001;
pub const NX_DEVICE_LSHIFT: u64 = 0x0000_0002;
pub const NX_DEVICE_RSHIFT: u64 = 0x0000_0004;
pub const NX_DEVICE_LCMD: u64 = 0x0000_0008;
pub const NX_DEVICE_RCMD: u64 = 0x0000_0010;
pub const NX_DEVICE_LALT: u64 = 0x0000_0020;
pub const NX_DEVICE_RALT: u64 = 0x0000_0040;
pub const NX_DEVICE_RCTL: u64 = 0x0000_2000;

/// Decodes `CGEventFlags` into `([left_bits, right_bits], caps_lock)`.
/// Falls back to left-side bit if a device-independent modifier flag is set without
/// device-dependent side bits (common in synthetic or remote-desktop events).
pub fn decode_cg_modifiers(flags: u64) -> ([u8; 2], bool) {
    let mut left = 0u8;
    let mut right = 0u8;

    if flags & CG_FLAG_CONTROL != 0 {
        let l = flags & NX_DEVICE_LCTL != 0;
        let r = flags & NX_DEVICE_RCTL != 0;
        if l || !r {
            left |= CONTROL;
        }
        if r {
            right |= CONTROL;
        }
    }
    if flags & CG_FLAG_ALTERNATE != 0 {
        let l = flags & NX_DEVICE_LALT != 0;
        let r = flags & NX_DEVICE_RALT != 0;
        if l || !r {
            left |= ALT;
        }
        if r {
            right |= ALT;
        }
    }
    if flags & CG_FLAG_COMMAND != 0 {
        let l = flags & NX_DEVICE_LCMD != 0;
        let r = flags & NX_DEVICE_RCMD != 0;
        if l || !r {
            left |= WIN;
        }
        if r {
            right |= WIN;
        }
    }
    if flags & CG_FLAG_SHIFT != 0 {
        let l = flags & NX_DEVICE_LSHIFT != 0;
        let r = flags & NX_DEVICE_RSHIFT != 0;
        if l || !r {
            left |= SHIFT;
        }
        if r {
            right |= SHIFT;
        }
    }

    ([left, right], flags & CG_FLAG_CAPS_LOCK != 0)
}

/// Modifier bit and side (0 = left, 1 = right) for a macOS hardware keycode.
pub fn modifier_of_mac_keycode(kc: u16) -> Option<(u8, usize)> {
    Some(match kc {
        kvk::CONTROL => (CONTROL, 0),
        kvk::RIGHT_CONTROL => (CONTROL, 1),
        kvk::OPTION => (ALT, 0),
        kvk::RIGHT_OPTION => (ALT, 1),
        kvk::COMMAND => (WIN, 0),
        kvk::RIGHT_COMMAND => (WIN, 1),
        kvk::SHIFT => (SHIFT, 0),
        kvk::RIGHT_SHIFT => (SHIFT, 1),
        _ => return None,
    })
}

/// Converts a canonical virtual key back to a macOS hardware keycode for physical key queries.
pub fn canonical_vk_to_mac_keycode(vk: u16) -> Option<u16> {
    Some(match vk {
        0x41 => kvk::ANSI_A,
        0x42 => kvk::ANSI_B,
        0x43 => kvk::ANSI_C,
        0x44 => kvk::ANSI_D,
        0x45 => kvk::ANSI_E,
        0x46 => kvk::ANSI_F,
        0x47 => kvk::ANSI_G,
        0x48 => kvk::ANSI_H,
        0x49 => kvk::ANSI_I,
        0x4A => kvk::ANSI_J,
        0x4B => kvk::ANSI_K,
        0x4C => kvk::ANSI_L,
        0x4D => kvk::ANSI_M,
        0x4E => kvk::ANSI_N,
        0x4F => kvk::ANSI_O,
        0x50 => kvk::ANSI_P,
        0x51 => kvk::ANSI_Q,
        0x52 => kvk::ANSI_R,
        0x53 => kvk::ANSI_S,
        0x54 => kvk::ANSI_T,
        0x55 => kvk::ANSI_U,
        0x56 => kvk::ANSI_V,
        0x57 => kvk::ANSI_W,
        0x58 => kvk::ANSI_X,
        0x59 => kvk::ANSI_Y,
        0x5A => kvk::ANSI_Z,
        0x30 => kvk::ANSI_0,
        0x31 => kvk::ANSI_1,
        0x32 => kvk::ANSI_2,
        0x33 => kvk::ANSI_3,
        0x34 => kvk::ANSI_4,
        0x35 => kvk::ANSI_5,
        0x36 => kvk::ANSI_6,
        0x37 => kvk::ANSI_7,
        0x38 => kvk::ANSI_8,
        0x39 => kvk::ANSI_9,
        0x08 => kvk::DELETE,
        0x09 => kvk::TAB,
        0x0D => kvk::RETURN,
        0x1B => kvk::ESCAPE,
        0x20 => kvk::SPACE,
        0x21 => kvk::PAGE_UP,
        0x22 => kvk::PAGE_DOWN,
        0x23 => kvk::END,
        0x24 => kvk::HOME,
        0x25 => kvk::LEFT_ARROW,
        0x26 => kvk::UP_ARROW,
        0x27 => kvk::RIGHT_ARROW,
        0x28 => kvk::DOWN_ARROW,
        0x2E => kvk::FORWARD_DELETE,
        0x70 => kvk::F1,
        0x71 => kvk::F2,
        0x72 => kvk::F3,
        0x73 => kvk::F4,
        0x74 => kvk::F5,
        0x75 => kvk::F6,
        0x76 => kvk::F7,
        0x77 => kvk::F8,
        0x78 => kvk::F9,
        0x79 => kvk::F10,
        0x7A => kvk::F11,
        0x7B => kvk::F12,
        0xC0 => kvk::ANSI_GRAVE,
        0xBD => kvk::ANSI_MINUS,
        0xBB => kvk::ANSI_EQUAL,
        0xDB => kvk::ANSI_LEFT_BRACKET,
        0xDD => kvk::ANSI_RIGHT_BRACKET,
        0xDC => kvk::ANSI_BACKSLASH,
        0xBA => kvk::ANSI_SEMICOLON,
        0xDE => kvk::ANSI_QUOTE,
        0xBC => kvk::ANSI_COMMA,
        0xBE => kvk::ANSI_PERIOD,
        0xBF => kvk::ANSI_SLASH,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_left_right_and_generic_modifiers() {
        let (held, caps) = decode_cg_modifiers(CG_FLAG_CONTROL | NX_DEVICE_RCTL | CG_FLAG_ALTERNATE | NX_DEVICE_LALT | CG_FLAG_CAPS_LOCK);
        assert_eq!(held, [ALT, CONTROL]);
        assert!(caps);

        // Synthetic event with no device-dependent side bits falls back to left side.
        let (held, caps) = decode_cg_modifiers(CG_FLAG_COMMAND | CG_FLAG_SHIFT);
        assert_eq!(held, [WIN | SHIFT, 0]);
        assert!(!caps);
    }

    #[test]
    fn canonical_round_trip_for_letters_and_digits() {
        for vk in (0x30u16..=0x39).chain(0x41..=0x5A).chain(0x70..=0x7B) {
            let kc = canonical_vk_to_mac_keycode(vk).expect("mac keycode");
            assert_eq!(mac_keycode_to_canonical_vk(kc), vk);
        }
    }
}
