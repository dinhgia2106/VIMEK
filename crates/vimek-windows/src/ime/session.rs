//! Per-client IME typing state machine wrapping `vimek_core::Engine` and `SuggestRun`.

use crate::keymap::{classify, KeyKind};
use crate::settings::Settings;
use crate::{games, insights};
use vimek_core::suggest::SuggestRun;
use vimek_core::{Charset, Engine, InputMethod, Key, Output};
use vimek_ime_proto::{
    KeyAction, ScreenRect, TestAction, FLAG_ALT, FLAG_CAPS, FLAG_CTRL, FLAG_SHIFT, FLAG_WIN,
};
use windows::Win32::Foundation::RECT;

/// Abstraction over the suggestion popup and worker so `ImeSession` can be unit-tested cleanly.
pub trait SuggestHost: Send + Sync {
    fn is_visible(&self) -> bool;
    fn shown_for(&self, run: &SuggestRun) -> Vec<String>;
    fn top_for(&self, run: &SuggestRun) -> Option<String> {
        self.shown_for(run).into_iter().next()
    }
    fn has_pages(&self, _run: &SuggestRun) -> bool {
        false
    }
    fn turn_page(&self, _run: &SuggestRun, _forward: bool) -> bool {
        false
    }
    fn selected(&self, run: &SuggestRun, candidate: &str);
    fn selected_choice(&self, run: &SuggestRun, candidate: &str, _rejected: Option<String>) {
        self.selected(run, candidate);
    }
    fn committed(&self, _text: &str, _game: bool) {}
    fn changed(&self, run: &SuggestRun, game: bool, caret: Option<RECT>);
    fn hide(&self);
}

pub struct LiveSuggestHost;

impl SuggestHost for LiveSuggestHost {
    fn is_visible(&self) -> bool {
        crate::suggest::visible()
    }

    fn shown_for(&self, run: &SuggestRun) -> Vec<String> {
        crate::suggest::shown_for(run)
    }

    fn top_for(&self, run: &SuggestRun) -> Option<String> {
        crate::suggest::top_for(run)
    }

    fn has_pages(&self, run: &SuggestRun) -> bool {
        crate::suggest::has_pages(run)
    }

    fn turn_page(&self, run: &SuggestRun, forward: bool) -> bool {
        crate::suggest::turn_page(run, forward)
    }

    fn selected(&self, run: &SuggestRun, candidate: &str) {
        crate::suggest::selected(run, candidate);
    }

    fn selected_choice(&self, run: &SuggestRun, candidate: &str, rejected: Option<String>) {
        crate::suggest::selected_choice(run, candidate, rejected);
    }

    fn committed(&self, text: &str, game: bool) {
        crate::suggest::committed(text, game, "", true);
    }

    fn changed(&self, run: &SuggestRun, game: bool, caret: Option<RECT>) {
        crate::suggest::changed_from_ime(run, game, caret);
    }

    fn hide(&self) {
        crate::suggest::hide();
    }
}

pub struct ImeSession<S: SuggestHost = LiveSuggestHost> {
    engine: Engine,
    settings: Settings,
    exe: String,
    english_app: bool,
    game_app: bool,
    comp: Vec<char>,
    preserved_prefix: String,
    recent_committed: Vec<char>,
    auto_space: bool,
    run: SuggestRun,
    caret: Option<RECT>,
    insight_category: vimek_insights::Category,
    insight_excluded: bool,
    insight_focus: i64,
    host: S,
}

impl ImeSession<LiveSuggestHost> {
    pub fn new(settings: Settings, exe: String) -> Self {
        Self::with_host(settings, exe, LiveSuggestHost)
    }
}

impl<S: SuggestHost> ImeSession<S> {
    pub fn with_host(settings: Settings, exe: String, host: S) -> Self {
        let mut engine = Engine::new(settings.options());
        engine.set_macros(settings.macro_table());
        let english_app = listed(&settings.english_apps, &exe);
        let game_app = is_game(&settings, &exe);
        let vietnamese = settings.vietnamese && !english_app;
        engine.set_vietnamese(vietnamese && !settings.ai_only);
        let mut run = SuggestRun::new();
        run.set_method(settings.method);
        let insight_category = insights::category(&exe);
        let insight_excluded = insights::excluded(&settings, &exe);
        Self {
            engine,
            settings,
            exe,
            english_app,
            game_app,
            comp: Vec::new(),
            preserved_prefix: String::new(),
            recent_committed: Vec::new(),
            auto_space: false,
            run,
            caret: None,
            insight_category,
            insight_excluded,
            insight_focus: 0,
            host,
        }
    }

    pub fn sync_settings(&mut self, settings: Settings) {
        let options_changed = settings.options() != *self.engine.options()
            || settings.vietnamese != self.settings.vietnamese
            || settings.ai_suggest != self.settings.ai_suggest
            || settings.ai_only != self.settings.ai_only;
        if options_changed {
            self.engine.reset();
            self.reset_suggest();
            for ch in self.comp.drain(..) {
                self.preserved_prefix.push(ch);
            }
        }
        if settings.options() != *self.engine.options() {
            self.engine.set_options(settings.options());
        }
        if settings.macros != self.settings.macros {
            self.engine.set_macros(settings.macro_table());
        }
        self.settings = settings;
        self.english_app = listed(&self.settings.english_apps, &self.exe);
        self.game_app = is_game(&self.settings, &self.exe);
        self.insight_excluded = insights::excluded(&self.settings, &self.exe);
        self.run.set_method(self.settings.method);
        let vn = self.composing();
        if vn != self.engine.is_vietnamese() {
            self.engine.set_vietnamese(vn);
            self.reset_suggest();
        }
    }

    pub fn set_caret(&mut self, caret: Option<ScreenRect>) {
        if let Some(r) = caret.filter(|r| r.is_valid()) {
            self.caret = Some(to_win_rect(r));
        }
    }

    #[cfg_attr(test, allow(dead_code))]
    pub fn caret_rect(&self) -> Option<RECT> {
        self.caret
    }

    #[cfg_attr(test, allow(dead_code))]
    pub fn composition_text(&self) -> String {
        self.comp.iter().collect()
    }

    #[cfg_attr(test, allow(dead_code))]
    pub fn is_composing(&self) -> bool {
        !self.comp.is_empty()
    }

    pub fn focus_changed(&mut self, hwnd: i64, focused: bool, caret: Option<ScreenRect>) {
        self.set_caret(caret);
        if !focused || hwnd != self.insight_focus {
            self.engine.reset();
            self.comp.clear();
            self.preserved_prefix.clear();
            self.recent_committed.clear();
            self.reset_suggest();
            self.insight_focus = hwnd;
            if insights::active() {
                insights::discard();
                insights::focus_moved();
            }
        }
    }

    pub fn composition_terminated(&mut self) {
        self.comp.clear();
        self.preserved_prefix.clear();
        self.recent_committed.clear();
        self.engine.reset();
        self.reset_suggest();
        if insights::active() {
            insights::discard();
        }
    }

    pub fn reset(&mut self) {
        self.comp.clear();
        self.preserved_prefix.clear();
        self.recent_committed.clear();
        self.engine.reset();
        self.reset_suggest();
    }

    pub fn test_key(
        &mut self,
        hwnd: i64,
        vk: u16,
        flags: u8,
        repeat: bool,
        editable: bool,
        password: bool,
        caret: Option<ScreenRect>,
    ) -> TestAction {
        self.set_caret(caret);
        if hwnd != 0 && hwnd != self.insight_focus {
            self.insight_focus = hwnd;
            if insights::active() {
                insights::discard();
                insights::focus_moved();
            }
        }
        if password {
            self.reset_suggest();
        }

        if !self.settings.ime_enabled || !editable {
            return self.commit_active_and_pass();
        }

        if flags & (FLAG_CTRL | FLAG_ALT | FLAG_WIN) != 0 {
            self.engine.key(Key::Break);
            self.reset_suggest();
            if insights::active() {
                insights::discard();
                insights::focus_moved();
            }
            return self.commit_active_and_pass();
        }

        let shift = flags & FLAG_SHIFT != 0;
        let caps = flags & FLAG_CAPS != 0;
        let kind = classify(vk, shift, caps);

        if kind == KeyKind::Ignore {
            return TestAction::Pass;
        }

        if self.game_app && repeat {
            self.reset_suggest();
            self.engine.reset();
            if insights::active() {
                insights::discard();
            }
            return self.commit_active_and_pass();
        }

        if !self.vietnamese() && !(self.settings.macros_enabled && self.settings.macro_in_english) {
            return self.commit_active_and_pass();
        }

        if self.auto_space {
            match kind {
                KeyKind::Char(' ') | KeyKind::Char('.' | ',' | ';' | ':' | '!' | '?' | ')') => {
                    return TestAction::Eat;
                }
                _ => {}
            }
        }

        if self.host.is_visible() && self.suggest_active() && !password {
            if self.suggestion_index(vk, flags, kind).is_some() {
                return TestAction::Eat;
            }
            if flags & FLAG_SHIFT == 0 && matches!(vk, 0x21 | 0x22) && self.host.has_pages(&self.run) {
                return TestAction::Eat;
            }
            if kind == KeyKind::Escape {
                return TestAction::Eat;
            }
        }

        if kind == KeyKind::Break {
            self.engine.key(Key::Break);
            if self.suggest_active() && !password {
                let clause = self.run.screen();
                if !clause.is_ascii() {
                    self.host.committed(&clause, self.game_app);
                }
            }
            self.reset_suggest();
            if insights::active() {
                insights::boundary();
            }
            return self.commit_active_and_pass();
        }

        match kind {
            KeyKind::Escape => {
                if self.settings.escape_restores && !self.comp.is_empty() {
                    TestAction::Eat
                } else {
                    self.engine.reset();
                    self.reset_suggest();
                    if insights::active() {
                        insights::discard();
                    }
                    self.commit_active_and_pass()
                }
            }
            KeyKind::Char(c @ ('\n' | '\t')) => {
                if self.engine.would_expand_macro(c) {
                    return TestAction::Eat;
                }
                let had_comp = !self.comp.is_empty() || !self.preserved_prefix.is_empty();
                let out = self.engine.key(Key::Char(c));
                self.track_insights(kind, &out, password);
                self.apply_output_to_comp(&out, 0, None);
                if self.suggest_active() && !password {
                    let clause = self.run.screen();
                    if !clause.is_ascii() {
                        self.host.committed(&clause, self.game_app);
                    }
                }
                self.reset_suggest();
                self.recent_committed.clear();
                if had_comp || !self.comp.is_empty() {
                    let text = self.take_full_comp();
                    if text.is_empty() {
                        TestAction::Pass
                    } else {
                        TestAction::CommitAndPass { text }
                    }
                } else {
                    TestAction::Pass
                }
            }
            KeyKind::Backspace => {
                if !self.comp.is_empty() {
                    TestAction::Eat
                } else {
                    if self.engine.has_macro_prefix() {
                        let _ = self.engine.key(Key::Backspace);
                    } else {
                        self.engine.reset();
                    }
                    self.auto_space = false;
                    self.recent_committed.pop();
                    if self.suggest_active() && !password && !self.run.is_empty() {
                        self.run.key('\u{8}');
                        self.run.erase(1);
                        self.host.changed(&self.run, self.game_app, self.caret);
                    } else {
                        self.reset_suggest();
                    }
                    if insights::active() {
                        insights::discard();
                    }
                    self.commit_active_and_pass()
                }
            }
            KeyKind::Char(c) => {
                if self.comp.is_empty() && !self.is_word_char_for_comp(c) {
                    if self.engine.would_expand_macro(c) {
                        return TestAction::Eat;
                    }
                    // Let standalone spaces or punctuation pass directly without opening composition,
                    // while updating sentence state and insights.
                    let out = self.engine.key(Key::Char(c));
                    self.track_suggest(Key::Char(c), &out, password);
                    self.track_insights(kind, &out, password);
                    self.record_committed_char(c);
                    self.commit_active_and_pass()
                } else {
                    TestAction::Eat
                }
            }
            KeyKind::Break | KeyKind::Ignore => TestAction::Pass,
        }
    }

    pub fn key_down(
        &mut self,
        hwnd: i64,
        vk: u16,
        flags: u8,
        repeat: bool,
        editable: bool,
        password: bool,
        caret: Option<ScreenRect>,
    ) -> KeyAction {
        self.set_caret(caret);
        if hwnd != 0 {
            self.insight_focus = hwnd;
        }
        if !self.settings.ime_enabled || !editable || (self.game_app && repeat) {
            return self.commit_active_or_pass();
        }
        if flags & (FLAG_CTRL | FLAG_ALT | FLAG_WIN) != 0 {
            return self.commit_active_or_pass();
        }
        if !self.vietnamese() && !(self.settings.macros_enabled && self.settings.macro_in_english) {
            return self.commit_active_or_pass();
        }

        let shift = flags & FLAG_SHIFT != 0;
        let caps = flags & FLAG_CAPS != 0;
        let kind = classify(vk, shift, caps);

        if std::mem::take(&mut self.auto_space) {
            match kind {
                KeyKind::Char(' ') => return KeyAction::Swallow,
                KeyKind::Char(c @ ('.' | ',' | ';' | ':' | '!' | '?' | ')')) => {
                    if insights::active() && self.collecting(password) {
                        insights::boundary();
                    }
                    self.run.reset();
                    self.engine.key(Key::Char(c));
                    self.comp.clear();
                    return KeyAction::ReplaceAndCommit {
                        delete_before_comp_utf16: 1,
                        text: c.to_string(),
                    };
                }
                _ => {}
            }
        }

        if self.host.is_visible() && self.suggest_active() && !password {
            if let Some(index) = self.suggestion_index(vk, flags, kind) {
                if let Some(choice) = self.host.shown_for(&self.run).get(index).cloned() {
                    let rejected = self.host.top_for(&self.run);
                    self.host.selected_choice(&self.run, &choice, rejected);
                    if insights::active() {
                        if self.collecting(password) && insights::current_is(&self.run.window()) {
                            insights::suggestion_accepted(&choice, (index + 1) as u8);
                        } else {
                            insights::discard();
                        }
                    }
                    let typed = vimek_core::suggest::proper_case(&choice);
                    let screen_before = self.run.screen();
                    let r = self.run.replace_window(&typed);
                    self.run.lock_all();
                    self.run.append(' ');
                    self.engine.reset();
                    self.host.hide();
                    self.auto_space = true;
                    return self.commit_replacement(&screen_before, r.backspaces, &format!("{} ", r.insert));
                }
                if self.settings.method == InputMethod::Vni {
                    return KeyAction::Swallow;
                }
            } else if !shift && matches!(vk, 0x21 | 0x22) && self.host.turn_page(&self.run, vk == 0x22) {
                return KeyAction::Swallow;
            } else if kind == KeyKind::Escape {
                if insights::active() && self.collecting(password) {
                    insights::suggestion_dismissed();
                }
                self.run.lock_all();
                self.host.hide();
                return KeyAction::Swallow;
            }
        }

        let key = match kind {
            KeyKind::Char(c) => Key::Char(c),
            KeyKind::Backspace => Key::Backspace,
            KeyKind::Escape => Key::Escape,
            KeyKind::Break => Key::Break,
            KeyKind::Ignore => return KeyAction::Pass,
        };

        let out = self.engine.key(key);
        self.track_suggest(key, &out, password);
        self.track_insights(kind, &out, password);

        let extra_utf16 = self.apply_output_to_comp(
            &out,
            usize::from(matches!(key, Key::Backspace) && out.pass_key),
            match key {
                Key::Char(c) if out.pass_key => Some(c),
                _ => None,
            },
        );

        if extra_utf16 > 0 {
            let text = self.take_full_comp();
            self.record_committed_str(&text);
            return KeyAction::ReplaceAndCommit {
                delete_before_comp_utf16: extra_utf16 as u32,
                text,
            };
        }

        match kind {
            KeyKind::Escape => {
                if self.comp.is_empty() && self.preserved_prefix.is_empty() {
                    KeyAction::Pass
                } else {
                    let text = self.take_full_comp();
                    self.record_committed_str(&text);
                    KeyAction::Commit { text }
                }
            }
            KeyKind::Backspace => {
                if self.comp.is_empty() {
                    if self.preserved_prefix.is_empty() {
                        KeyAction::CancelComposition
                    } else {
                        let text = std::mem::take(&mut self.preserved_prefix);
                        self.record_committed_str(&text);
                        KeyAction::Commit { text }
                    }
                } else {
                    self.update_comp_action()
                }
            }
            KeyKind::Char(c) => {
                if self.comp.is_empty() {
                    if self.preserved_prefix.is_empty() {
                        self.record_committed_char(c);
                        return KeyAction::Pass;
                    }
                    let text = std::mem::take(&mut self.preserved_prefix);
                    self.record_committed_str(&text);
                    return KeyAction::Commit { text };
                }
                if c == ' ' {
                    let text = self.take_full_comp();
                    self.record_committed_str(&text);
                    return KeyAction::Commit { text };
                }
                let keep_for_suggest = self.suggest_active()
                    && !password
                    && (c.is_alphanumeric() || c.is_ascii_punctuation());
                if self.is_word_char_for_comp(c) || keep_for_suggest {
                    self.update_comp_action()
                } else {
                    let text = self.take_full_comp();
                    self.record_committed_str(&text);
                    KeyAction::Commit { text }
                }
            }
            KeyKind::Break | KeyKind::Ignore => self.commit_active_or_pass(),
        }
    }

    fn vietnamese(&self) -> bool {
        self.settings.vietnamese && !self.english_app
    }

    fn composing(&self) -> bool {
        self.vietnamese() && !self.settings.ai_only
    }

    fn suggest_active(&self) -> bool {
        self.settings.ai_suggest
            && self.vietnamese()
            && self.settings.charset == Charset::Unicode
    }

    fn is_engine_word_char(&self, c: char) -> bool {
        if c.is_ascii_alphabetic() {
            return true;
        }
        if !self.composing() {
            return c.is_ascii_digit() && !self.vietnamese();
        }
        match self.settings.method {
            InputMethod::Vni => c.is_ascii_digit(),
            InputMethod::Telex => matches!(c, '[' | ']' | '{' | '}'),
            _ => false,
        }
    }

    fn is_word_char_for_comp(&self, c: char) -> bool {
        self.is_engine_word_char(c) || (self.settings.ai_only && self.suggest_active() && c.is_ascii_alphanumeric())
    }

    fn suggestion_index(&self, vk: u16, flags: u8, kind: KeyKind) -> Option<usize> {
        let bare = (flags & (FLAG_SHIFT | FLAG_CTRL | FLAG_ALT | FLAG_WIN)) == 0;
        match (self.settings.method, kind) {
            (InputMethod::Vni, _) if bare && (0x70..=0x74).contains(&vk) => Some((vk - 0x70) as usize),
            (InputMethod::Vni, _) => None,
            (_, KeyKind::Char(c @ '1'..='5')) => Some((c as u8 - b'1') as usize),
            _ => None,
        }
    }

    fn reset_suggest(&mut self) {
        self.run.reset();
        self.auto_space = false;
        self.host.hide();
    }

    fn record_committed_char(&mut self, c: char) {
        if c.is_control() {
            self.recent_committed.clear();
            return;
        }
        self.recent_committed.push(c);
        if self.recent_committed.len() > 64 {
            let overflow = self.recent_committed.len() - 64;
            self.recent_committed.drain(..overflow);
        }
    }

    fn record_committed_str(&mut self, s: &str) {
        for c in s.chars() {
            self.record_committed_char(c);
        }
    }

    fn take_full_comp(&mut self) -> String {
        let mut text = std::mem::take(&mut self.preserved_prefix);
        text.extend(self.comp.drain(..));
        text
    }

    fn commit_active_and_pass(&mut self) -> TestAction {
        let text = self.take_full_comp();
        if text.is_empty() {
            TestAction::Pass
        } else {
            self.record_committed_str(&text);
            TestAction::CommitAndPass { text }
        }
    }

    fn commit_active_or_pass(&mut self) -> KeyAction {
        let text = self.take_full_comp();
        if text.is_empty() {
            KeyAction::Pass
        } else {
            self.record_committed_str(&text);
            KeyAction::Commit { text }
        }
    }

    /// Applies an `Output` to `self.comp`. Returns any excess backspaces beyond `self.comp` in
    /// UTF-16 code units (accounting for surrogate pairs in `recent_committed` when a prior prefix
    /// is modified).
    fn apply_output_to_comp(
        &mut self,
        out: &Output,
        extra_backspaces: usize,
        passed_char: Option<char>,
    ) -> usize {
        let mut extra_utf16 = 0usize;
        let total_backspaces = out.backspaces + extra_backspaces;
        if total_backspaces > self.comp.len() {
            let extra_chars = total_backspaces - self.comp.len();
            self.comp.clear();
            for _ in 0..extra_chars {
                if let Some(prev) = self.recent_committed.pop() {
                    extra_utf16 += prev.len_utf16();
                } else {
                    extra_utf16 += 1;
                }
            }
        } else if total_backspaces > 0 {
            self.comp.truncate(self.comp.len() - total_backspaces);
        }
        self.comp.extend(out.text.chars());
        if let Some(c) = passed_char {
            self.comp.push(c);
        }
        extra_utf16
    }

    fn update_comp_action(&self) -> KeyAction {
        let mut text = self.preserved_prefix.clone();
        text.extend(self.comp.iter());
        let cursor_utf16 = text.encode_utf16().count() as u32;
        KeyAction::UpdateComposition {
            text,
            cursor_utf16,
            underline: self.settings.ime_underline && !self.settings.ai_only,
        }
    }

    fn commit_replacement(
        &mut self,
        screen_before: &str,
        backspaces: usize,
        insert: &str,
    ) -> KeyAction {
        let comp_len = self.comp.len();
        if backspaces <= comp_len {
            let mut text = std::mem::take(&mut self.preserved_prefix);
            text.extend(self.comp[..comp_len - backspaces].iter());
            self.comp.clear();
            text.push_str(insert);
            self.record_committed_str(&text);
            KeyAction::Commit { text }
        } else {
            let extra_chars = backspaces - comp_len;
            let chars: Vec<char> = screen_before.chars().collect();
            let before_comp_end = chars.len().saturating_sub(comp_len);
            let before_comp_start = before_comp_end.saturating_sub(extra_chars);
            let delete_before_comp_utf16: usize = chars[before_comp_start..before_comp_end]
                .iter()
                .map(|c| c.len_utf16())
                .sum();
            let mut text = std::mem::take(&mut self.preserved_prefix);
            text.push_str(insert);
            self.comp.clear();
            self.record_committed_str(&text);
            KeyAction::ReplaceAndCommit {
                delete_before_comp_utf16: delete_before_comp_utf16 as u32,
                text,
            }
        }
    }

    fn track_suggest(&mut self, key: Key, out: &Output, password: bool) {
        if !self.suggest_active() || password {
            if !self.run.is_empty() {
                self.reset_suggest();
            }
            return;
        }
        match key {
            Key::Char(c) if c.is_alphanumeric() || c == ' ' || c.is_ascii_punctuation() => {
                self.run.key(c);
                self.run.erase(out.backspaces);
                self.run.append_str(&out.text);
                if out.pass_key {
                    self.run.append(c);
                }
            }
            Key::Backspace => {
                self.run.key('\u{8}');
                self.run.erase(out.backspaces + usize::from(out.pass_key));
                self.run.append_str(&out.text);
            }
            _ => {
                self.reset_suggest();
                return;
            }
        }
        self.host.changed(&self.run, self.game_app, self.caret);
    }

    fn collecting(&self, password: bool) -> bool {
        self.settings.sharing.effective()
            && self.vietnamese()
            && !self.insight_excluded
            && !password
            && insights::active()
            && insights::focus_safe()
    }

    fn track_insights(&mut self, kind: KeyKind, out: &Output, password: bool) {
        if !insights::active() {
            return;
        }
        use vimek_insights::Input;
        let collecting = self.collecting(password);
        insights::set_collecting(collecting);
        if !collecting {
            insights::discard();
            return;
        }
        let passed = out.pass_key;
        let input = match kind {
            KeyKind::Char(c) => Input::Char { c, passed },
            KeyKind::Backspace => Input::Backspace { passed },
            KeyKind::Escape => Input::Escape,
            KeyKind::Break => {
                insights::boundary();
                return;
            }
            KeyKind::Ignore => return,
        };
        insights::key(self.insight_category, input, out.backspaces, &out.text);
        if matches!(kind, KeyKind::Char('\n' | '\t')) {
            insights::boundary();
            insights::focus_moved();
        }
    }
}

fn listed(list: &[String], exe: &str) -> bool {
    !exe.is_empty() && list.iter().any(|a| a.eq_ignore_ascii_case(exe))
}

fn is_game(settings: &Settings, exe: &str) -> bool {
    listed(&settings.game_apps, exe) || (settings.known_games && games::is_known(exe))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_output_counts_surrogate_pair_utf16_units_in_recent_committed() {
        let mut s = ImeSession::new(Settings { ime_enabled: true, ..Settings::default() }, "editor.exe".into());
        s.record_committed_char('a');
        s.record_committed_char('😀');
        // Composition has 'x' (1 char); erasing 2 chars pops 'x' + '😀' (UTF-16 length = 2).
        s.comp = vec!['x'];
        let out = Output {
            backspaces: 2,
            text: "y".into(),
            pass_key: false,
        };
        let extra_utf16 = s.apply_output_to_comp(&out, 0, None);
        assert_eq!(extra_utf16, 2);
        assert_eq!(s.composition_text(), "y");

        // AI replacement across a committed astral emoji counts 2 UTF-16 code units too.
        s.comp = vec!['a'];
        assert_eq!(
            s.commit_replacement("😀 a", 3, "á "),
            KeyAction::ReplaceAndCommit {
                delete_before_comp_utf16: 3, // "😀 " -> 2 + 1 UTF-16 code units
                text: "á ".into(),
            }
        );
    }
}

fn to_win_rect(r: ScreenRect) -> RECT {
    RECT {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}
