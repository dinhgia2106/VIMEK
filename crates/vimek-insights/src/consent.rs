//! The person's answer about data sharing (`docs/data-sharing.md`, "Consent").

use crate::{parse_rfc3339, rfc3339, MAX_PROMPTS, PROMPT_INTERVAL_DAYS, TERMS_VERSION};
use serde::{Deserialize, Serialize};

/// Stored in `settings.json` as the object `sharing`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sharing {
    /// Sharing is on. Effective only when `terms_version == TERMS_VERSION`.
    pub enabled: bool,
    /// Terms version of the last answer (0: never answered).
    pub terms_version: u32,
    /// Questions shown for `terms_version` without an Agree.
    pub prompts: u8,
    /// RFC 3339 UTC time of the last question, empty if none.
    pub last_prompt: String,
    /// Extra executables (lowercase) never collected from.
    pub excluded_apps: Vec<String>,
}

impl Sharing {
    /// Collection runs and batches are sent.
    pub fn effective(&self) -> bool {
        self.enabled && self.terms_version == TERMS_VERSION
    }

    /// Whether to ask now (`now`: Unix seconds). Never after an Agree for the current terms; at
    /// most `MAX_PROMPTS` times, `PROMPT_INTERVAL_DAYS` apart, after "No, thanks".
    pub fn should_prompt(&self, now: u64) -> bool {
        if self.terms_version == TERMS_VERSION && self.enabled {
            return false;
        }
        // Never answered these terms (prompts counted questions under older ones): ask.
        self.terms_version != TERMS_VERSION || self.prompts_left(now)
    }

    fn prompts_left(&self, now: u64) -> bool {
        if self.prompts >= MAX_PROMPTS {
            return false;
        }
        match parse_rfc3339(&self.last_prompt) {
            Some(last) => now >= last.saturating_add(PROMPT_INTERVAL_DAYS * 86_400),
            None => true,
        }
    }

    /// Records the answer to a question shown at `now`.
    pub fn answer(&mut self, agree: bool, now: u64) {
        if self.terms_version != TERMS_VERSION {
            self.prompts = 0;
        }
        self.terms_version = TERMS_VERSION;
        self.enabled = agree;
        self.prompts = if agree { 0 } else { self.prompts.saturating_add(1) };
        self.last_prompt = rfc3339(now);
    }

    /// Turns sharing on or off from the settings window (an explicit choice, not a question).
    pub fn set(&mut self, on: bool) {
        self.terms_version = TERMS_VERSION;
        self.enabled = on;
        if on {
            self.prompts = 0;
        } else {
            // Switched off on purpose: do not ask again for these terms.
            self.prompts = MAX_PROMPTS;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 86_400;
    const T0: u64 = 1_796_256_000;

    #[test]
    fn asks_until_agree_then_never() {
        let mut s = Sharing::default();
        assert!(!s.effective());
        assert!(s.should_prompt(T0));
        s.answer(true, T0);
        assert!(s.effective());
        assert!(!s.should_prompt(T0 + 100 * DAY));
    }

    #[test]
    fn no_thanks_is_asked_again_three_times_three_days_apart() {
        let mut s = Sharing::default();
        s.answer(false, T0);
        assert!(!s.effective());
        assert!(!s.should_prompt(T0 + 2 * DAY));
        assert!(s.should_prompt(T0 + 3 * DAY));
        s.answer(false, T0 + 3 * DAY);
        assert!(s.should_prompt(T0 + 6 * DAY));
        s.answer(false, T0 + 6 * DAY);
        assert!(!s.should_prompt(T0 + 600 * DAY));
    }

    #[test]
    fn new_terms_ask_again() {
        let s = Sharing { enabled: true, terms_version: TERMS_VERSION - 1 + 100, ..Default::default() };
        assert!(!s.effective());
        assert!(s.should_prompt(T0));
    }

    #[test]
    fn switching_off_stops_questions() {
        let mut s = Sharing::default();
        s.set(true);
        assert!(s.effective());
        s.set(false);
        assert!(!s.effective() && !s.should_prompt(T0));
    }

    #[test]
    fn old_settings_without_the_field_read() {
        let s: Sharing = serde_json::from_str("{}").unwrap();
        assert_eq!(s, Sharing::default());
    }
}
