//! Modifier-only shortcut (such as Ctrl+Alt) that fires once when an exact, unused chord is
//! released. Keeping one modifier held allows the other to be pressed and released again for the
//! next toggle.

/// Normalized modifier bits.
pub const CONTROL: u8 = 1;
pub const ALT: u8 = 2;
pub const WIN: u8 = 4;
pub const SHIFT: u8 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModifierChord {
    previous: u8,
    armed: bool,
    cancelled: bool,
}

impl ModifierChord {
    /// Feeds the modifiers now held. `other_key` is a non-modifier key going down; `blocked` is a
    /// modifier that must cancel the chord (AltGr). Returns true when the chord fires.
    pub fn update(&mut self, current: u8, required: u8, other_key: bool, blocked: bool) -> bool {
        if required == 0 {
            self.reset();
            return false;
        }
        if other_key || blocked || (current & !required) != 0 {
            self.cancelled = true;
        }
        let fire = self.armed && !self.cancelled && self.previous == required && current != required;
        if current == required && !self.cancelled {
            self.armed = true;
        }
        self.previous = current;
        if fire {
            self.armed = false;
        }
        if current == 0 {
            self.reset();
        }
        fire
    }

    pub fn reset(&mut self) {
        *self = ModifierChord::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenarios() {
        // (mask, other key, blocked, expected fire)
        type E = (u8, bool, bool, bool);
        let n = |m: u8| (m, false, false, false);
        let f = |m: u8| (m, false, false, true);
        let k = |m: u8| (m, true, false, false);
        let b = |m: u8| (m, false, true, false);
        let cases: Vec<Vec<E>> = vec![
            vec![n(1), n(3), f(2), n(0)],
            vec![n(2), n(3), f(1), n(0)],
            vec![n(1), n(3), n(3), n(3), f(1), n(0)],
            vec![n(1), n(0)],
            vec![n(2), n(0)],
            vec![n(1), n(3), k(3), n(1), n(0)],
            vec![n(1), n(3), n(11), n(3), n(2), n(0)],
            vec![n(9), n(11), n(3), n(1), n(0)],
            vec![n(1), n(3), n(7), n(3), n(1), n(0)],
            vec![n(1), b(3), n(1), n(0)],
            vec![n(1), n(3), f(2), n(3), f(1), n(0)],
            vec![n(1), n(3), f(1), n(0), n(2), n(3), f(1), n(0)],
            vec![n(1), n(3), k(3), n(1), n(0), n(2), n(3), f(2), n(0)],
            vec![n(1), n(3), f(1), n(3), f(1), n(3), f(1), n(0)],
            vec![n(2), n(3), f(2), n(3), f(2), n(3), f(2), n(0)],
            vec![n(1), n(3), n(3), f(1), n(1), n(1), n(3), n(3), f(1), n(0)],
            vec![n(1), n(3), f(1), n(3), k(3), n(1), n(3), n(1), n(0)],
            vec![n(1), n(3), f(1), n(3), n(11), n(3), n(1), n(0)],
            vec![n(1), n(3), f(1), b(3), n(1), n(3), n(1), n(0)],
        ];
        for (i, events) in cases.iter().enumerate() {
            let mut chord = ModifierChord::default();
            for (j, &(mask, key, blocked, fire)) in events.iter().enumerate() {
                assert_eq!(chord.update(mask, 3, key, blocked), fire, "case {i} event {j}");
            }
        }
        let mut disabled = ModifierChord::default();
        assert!(!disabled.update(3, 0, false, false) && !disabled.update(0, 0, false, false));
    }
}
