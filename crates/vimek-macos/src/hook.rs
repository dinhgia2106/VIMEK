//! macOS global keyboard & mouse hook (`CGEventTap`) typing state machine.
//!
//! All side effects go through [`HookHost`] so every typing flow (Telex/VNI/AI, modifier chords,
//! game mode, browser/Spotlight autocomplete fix, IMK yield/fallback, per-app memory, suggestions)
//! is deterministically testable on every operating system.

use crate::browser::AddressBarState;
use crate::keymap::{
    classify_canonical, decode_cg_modifiers, mac_keycode_to_canonical_vk, KeyKind,
};
use crate::state::{self, ActiveApp, ResidentEvent};
use crate::system::{self, InjectStep, MAX_UNICODE_CHUNK_UTF16};
use crate::{browser, games, insights, suggest};
use std::sync::{Mutex, OnceLock};
use vimek_core::shortcut::{ModifierChord, ALT, CONTROL, SHIFT, WIN};
use vimek_core::suggest::SuggestRun;
use vimek_core::{Charset, Engine, InputMethod, Key, Output};
use vimek_desktop::settings::Settings;

pub const EVENT_KEY_DOWN: i32 = 1;
pub const EVENT_KEY_UP: i32 = 2;
pub const EVENT_FLAGS_CHANGED: i32 = 3;

/// macOS system UI apps that preserve the current Viet/Eng mode when activated.
pub const NEUTRAL_APPS: &[&str] = &[
    "vn.grazt.vimek",
    "vn.grazt.vimek.inputmethod",
    "vimek",
    "vimek-ime",
    "com.apple.controlcenter",
    "com.apple.notificationcenterui",
    "com.apple.systemuiserver",
    "com.apple.dock",
];

/// Platform boundary for [`HookProcessor`], implemented by [`LiveHookHost`] in production and by
/// mock hosts in unit/spec tests.
pub trait HookHost: Send {
    fn settings_version(&self) -> u64;
    fn snapshot_settings(&self) -> (Settings, u64);
    fn update_vietnamese(&mut self, on: bool, per_app_key: Option<String>);
    fn notify_language_changed(&mut self, play_sound: bool);
    fn trigger_convert_clipboard(&mut self);

    fn active_app(&self) -> ActiveApp;
    fn is_english_layout(&self) -> bool;
    fn is_vimek_imk_active(&self) -> bool;
    fn is_foreground_claimed_by_ime(&self, pid: u32) -> bool;
    fn is_secure_input(&self) -> bool;
    fn key_is_down(&self, mac_keycode: u16) -> bool;

    fn browser_state(&self) -> AddressBarState;
    fn browser_set_foreground(&mut self, active: bool);
    fn browser_assume_at_end(&mut self);
    fn browser_mark_at_end(&mut self);
    fn browser_mark_mid_text(&mut self);
    fn browser_schedule_probe(&mut self, delay_ms: u64);

    fn suggest_visible(&self) -> bool;
    fn suggest_shown_for(&self, run: &SuggestRun) -> Vec<String>;
    fn suggest_top_for(&self, run: &SuggestRun) -> Option<String>;
    fn suggest_turn_page(&mut self, run: &SuggestRun, forward: bool) -> bool;
    fn suggest_selected_choice(
        &mut self,
        run: &SuggestRun,
        choice: &str,
        rejected: Option<String>,
    );
    fn suggest_changed(&mut self, run: &SuggestRun, game: bool);
    fn suggest_committed(&mut self, text: &str, game: bool);
    fn suggest_hide(&mut self);

    fn emit_steps(&mut self, steps: &[InjectStep]);

    fn insights_active(&self) -> bool;
    fn insights_focus_safe(&self) -> bool;
    fn insights_discard(&mut self);
    fn insights_focus_moved(&mut self);
    fn insights_boundary(&mut self);
    fn insights_key(
        &mut self,
        category: vimek_insights::Category,
        input: vimek_insights::Input,
        backspaces: usize,
        text: &str,
    );
    fn insights_current_is(&self, window: &str) -> bool;
    fn insights_suggestion_accepted(&mut self, choice: &str, rank: u8);
    fn insights_suggestion_dismissed(&mut self);
}

pub struct LiveHookHost;

impl HookHost for LiveHookHost {
    fn settings_version(&self) -> u64 {
        state::version()
    }

    fn snapshot_settings(&self) -> (Settings, u64) {
        state::snapshot()
    }

    fn update_vietnamese(&mut self, on: bool, per_app_key: Option<String>) {
        state::update(|s| {
            s.vietnamese = on;
            if let Some(key) = per_app_key {
                s.app_modes.insert(key, on);
            }
        });
    }

    fn notify_language_changed(&mut self, play_sound: bool) {
        state::push_event(ResidentEvent::StateChanged { play_sound });
    }

    fn trigger_convert_clipboard(&mut self) {
        state::push_event(ResidentEvent::ConvertClipboard);
    }

    fn active_app(&self) -> ActiveApp {
        state::active_app()
    }

    fn is_english_layout(&self) -> bool {
        state::is_english_layout()
    }

    fn is_vimek_imk_active(&self) -> bool {
        state::is_vimek_imk_active()
    }

    fn is_foreground_claimed_by_ime(&self, pid: u32) -> bool {
        crate::ime::server::is_foreground_claimed(pid)
    }

    fn is_secure_input(&self) -> bool {
        crate::ffi::is_secure_input()
    }

    fn key_is_down(&self, mac_keycode: u16) -> bool {
        crate::ffi::key_is_down(mac_keycode)
    }

    fn browser_state(&self) -> AddressBarState {
        browser::state()
    }

    fn browser_set_foreground(&mut self, active: bool) {
        browser::set_foreground(active);
    }

    fn browser_assume_at_end(&mut self) {
        browser::assume_address_bar_at_end();
    }

    fn browser_mark_at_end(&mut self) {
        browser::mark_at_end();
    }

    fn browser_mark_mid_text(&mut self) {
        browser::mark_mid_text();
    }

    fn browser_schedule_probe(&mut self, delay_ms: u64) {
        browser::schedule_probe(delay_ms);
    }

    fn suggest_visible(&self) -> bool {
        suggest::visible()
    }

    fn suggest_shown_for(&self, run: &SuggestRun) -> Vec<String> {
        suggest::shown_for(run)
    }

    fn suggest_top_for(&self, run: &SuggestRun) -> Option<String> {
        suggest::top_for(run)
    }

    fn suggest_turn_page(&mut self, run: &SuggestRun, forward: bool) -> bool {
        suggest::turn_page(run, forward)
    }

    fn suggest_selected_choice(
        &mut self,
        run: &SuggestRun,
        choice: &str,
        rejected: Option<String>,
    ) {
        suggest::selected_choice(run, choice, rejected);
    }

    fn suggest_changed(&mut self, run: &SuggestRun, game: bool) {
        suggest::changed(run, game);
    }

    fn suggest_committed(&mut self, text: &str, game: bool) {
        suggest::committed(text, game, false);
    }

    fn suggest_hide(&mut self) {
        suggest::hide();
    }

    fn emit_steps(&mut self, steps: &[InjectStep]) {
        system::emit_steps(steps);
    }

    fn insights_active(&self) -> bool {
        insights::active()
    }

    fn insights_focus_safe(&self) -> bool {
        insights::focus_safe()
    }

    fn insights_discard(&mut self) {
        insights::discard();
    }

    fn insights_focus_moved(&mut self) {
        insights::focus_moved();
    }

    fn insights_boundary(&mut self) {
        insights::boundary();
    }

    fn insights_key(
        &mut self,
        category: vimek_insights::Category,
        input: vimek_insights::Input,
        backspaces: usize,
        text: &str,
    ) {
        insights::key(category, input, backspaces, text);
    }

    fn insights_current_is(&self, window: &str) -> bool {
        insights::current_is(window)
    }

    fn insights_suggestion_accepted(&mut self, choice: &str, rank: u8) {
        insights::suggestion_accepted(choice, rank);
    }

    fn insights_suggestion_dismissed(&mut self) {
        insights::suggestion_dismissed();
    }
}

pub struct HookProcessor<H: HookHost = LiveHookHost> {
    host: H,
    engine: Engine,
    settings: Settings,
    version: u64,
    held: [u8; 2],
    chord: ModifierChord,
    app: ActiveApp,
    english_app: bool,
    game_app: bool,
    game_chat: bool,
    down_keys: [u64; 4],
    reached_keys: [u64; 4],
    sent_to_game: bool,
    run: SuggestRun,
    auto_space: bool,
    insight_category: vimek_insights::Category,
    insight_excluded: bool,
}

impl<H: HookHost> HookProcessor<H> {
    pub fn new(host: H) -> Self {
        let (settings, version) = host.snapshot_settings();
        let mut engine = Engine::new(settings.options());
        engine.set_macros(settings.macro_table());
        engine.set_vietnamese(settings.vietnamese && !settings.ai_only);
        let mut run = SuggestRun::new();
        run.set_method(settings.method);
        Self {
            host,
            engine,
            settings,
            version,
            held: [0; 2],
            chord: ModifierChord::default(),
            app: ActiveApp::default(),
            english_app: false,
            game_app: false,
            game_chat: false,
            down_keys: [0; 4],
            reached_keys: [0; 4],
            sent_to_game: false,
            run,
            auto_space: false,
            insight_category: vimek_insights::Category::Other,
            insight_excluded: true,
        }
    }

    pub fn host(&self) -> &H {
        &self.host
    }

    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn game_chat(&self) -> bool {
        self.game_chat
    }

    fn modifiers(&self) -> u8 {
        self.held[0] | self.held[1]
    }

    fn vietnamese(&self) -> bool {
        self.settings.vietnamese && !self.english_app
    }

    fn composing(&self) -> bool {
        self.vietnamese() && !self.settings.ai_only
    }

    fn is_game(&self, app: &ActiveApp) -> bool {
        games::matches_list(&self.settings.game_apps, &app.bundle_id, &app.name)
            || (self.settings.known_games && games::is_known(&app.bundle_id, &app.name))
    }

    fn browser_fix_active(&self) -> bool {
        self.settings.fix_browser
            && self.composing()
            && !self.game_app
            && browser::is_autocomplete_app(&self.app.bundle_id, &self.app.name)
    }

    fn ime_claims_foreground(&self) -> bool {
        self.settings.ime_enabled && self.host.is_foreground_claimed_by_ime(self.app.pid)
    }

    fn layout_allowed_for_hook(&self) -> bool {
        if !self.settings.only_english_layout || self.host.is_english_layout() {
            return true;
        }
        // When the VIMEK IMK input source is selected, allow the hook either as fallback for
        // unclaimed apps (when IMK is enabled) or as the primary engine when IMK is turned off
        // in settings (otherwise typing would stall with both IMK and hook inactive).
        self.host.is_vimek_imk_active()
            && (!self.settings.ime_enabled || self.settings.ime_fallback_hook)
    }

    fn suggest_active(&self) -> bool {
        self.settings.ai_suggest
            && (!self.game_app || self.game_chat)
            && self.vietnamese()
            && self.settings.charset == Charset::Unicode
    }

    fn collecting(&self) -> bool {
        self.settings.sharing.effective()
            && self.vietnamese()
            && !self.insight_excluded
            && !self.host.is_secure_input()
            && self.host.insights_active()
            && self.host.insights_focus_safe()
    }

    fn is_neutral_app(app: &ActiveApp) -> bool {
        let bid = games::normalize_entry(&app.bundle_id);
        let name = games::normalize_entry(&app.name);
        NEUTRAL_APPS
            .iter()
            .any(|&n| (!bid.is_empty() && n == bid) || (!name.is_empty() && n == name))
    }

    fn reset_suggest(&mut self) {
        self.run.reset();
        self.auto_space = false;
        self.host.suggest_hide();
    }

    pub fn sync(&mut self) {
        let v = self.host.settings_version();
        if v == self.version {
            return;
        }
        let was_browser = self.browser_fix_active();
        let (settings, version) = self.host.snapshot_settings();
        if settings.options() != *self.engine.options()
            || settings.vietnamese != self.settings.vietnamese
            || settings.ai_suggest != self.settings.ai_suggest
            || settings.ai_only != self.settings.ai_only
        {
            self.engine.reset();
            self.reset_suggest();
        }
        if settings.options() != *self.engine.options() {
            self.engine.set_options(settings.options());
        }
        if settings.macros != self.settings.macros {
            self.engine.set_macros(settings.macro_table());
        }
        self.settings = settings;
        self.run.set_method(self.settings.method);
        self.version = version;
        let app_key = self.app.key();
        self.insight_excluded = insights::excluded(&self.settings, &app_key);
        self.english_app = games::matches_list(
            &self.settings.english_apps,
            &self.app.bundle_id,
            &self.app.name,
        );
        self.game_app = self.is_game(&self.app);
        let vn = self.composing();
        if vn != self.engine.is_vietnamese() {
            self.engine.set_vietnamese(vn);
            self.reset_suggest();
        }
        let now_browser = self.browser_fix_active();
        if now_browser != was_browser {
            self.host
                .browser_set_foreground(now_browser && !self.ime_claims_foreground());
        }
    }

    fn toggle(&mut self) {
        let on = !self.settings.vietnamese;
        let key = self.app.key();
        let per_app_key = if self.settings.per_app && !key.is_empty() && !Self::is_neutral_app(&self.app)
        {
            Some(key)
        } else {
            None
        };
        self.host.update_vietnamese(on, per_app_key);
        self.sync();
        self.reset_suggest();
        self.host.notify_language_changed(true);
    }

    pub fn active_app_changed(&mut self, next: ActiveApp) {
        self.sync();
        self.engine.reset();
        let ime_claimed = self.settings.ime_enabled && self.host.is_foreground_claimed_by_ime(next.pid);
        if ime_claimed {
            self.run.reset();
            self.auto_space = false;
        } else {
            self.reset_suggest();
        }
        self.host.insights_discard();
        self.host.insights_focus_moved();
        self.down_keys = [0; 4];
        self.reached_keys = [0; 4];
        self.game_chat = false;

        let changed_identity = next.key() != self.app.key();
        self.app = next;
        let app_key = self.app.key();
        self.insight_category = insights::category(&app_key);
        self.insight_excluded = insights::excluded(&self.settings, &app_key);
        self.english_app = games::matches_list(
            &self.settings.english_apps,
            &self.app.bundle_id,
            &self.app.name,
        );
        self.game_app = self.is_game(&self.app);

        if changed_identity && self.settings.per_app && !Self::is_neutral_app(&self.app) {
            if let Some(&on) = self.settings.app_modes.get(&app_key) {
                if on != self.settings.vietnamese {
                    self.host.update_vietnamese(on, None);
                    self.sync();
                    self.host.notify_language_changed(false);
                }
            }
        }
        if self.engine.is_vietnamese() != self.composing() {
            self.engine.set_vietnamese(self.composing());
        }
        self.host
            .browser_set_foreground(self.browser_fix_active() && !ime_claimed);
    }

    pub fn on_mouse_event(&mut self, button: i32, is_down: bool) {
        self.sync();
        let left = button == 0;
        if !is_down {
            if left && self.browser_fix_active() && !self.ime_claims_foreground() {
                self.host.browser_schedule_probe(20);
            }
            return;
        }
        if left {
            self.game_chat = false;
        }
        if self.ime_claims_foreground() {
            self.engine.reset();
            self.run.reset();
            self.auto_space = false;
            return;
        }
        if left && self.browser_fix_active() {
            self.host.browser_schedule_probe(20);
        }
        self.engine.reset();
        self.reset_suggest();
        self.host.insights_boundary();
        self.host.insights_focus_moved();
    }

    /// Handles a `CGEvent` keyboard event. Returns `true` to swallow the event.
    pub fn on_key_event(
        &mut self,
        event_type: i32,
        mac_keycode: u16,
        flags: u64,
        is_repeat: bool,
    ) -> bool {
        self.sync();
        let current_app = self.host.active_app();
        if current_app.pid != 0 && current_app.pid != self.app.pid {
            self.active_app_changed(current_app);
        }

        let switch = self.settings.switch_hotkey;
        if event_type == EVENT_FLAGS_CHANGED {
            let before = self.modifiers();
            let (held, _) = decode_cg_modifiers(flags);
            self.held = held;
            let now = self.modifiers();
            if now != before {
                let required = if switch.key == 0 { switch.modifiers } else { 0 };
                if self.chord.update(now, required, false, false) {
                    self.toggle();
                }
            }
            return false;
        }

        let vk = mac_keycode_to_canonical_vk(mac_keycode);
        let bit = (usize::from(vk & 0xFF) / 64, 1u64 << (vk & 0x3F));

        if event_type == EVENT_KEY_UP {
            self.down_keys[bit.0] &= !bit.1;
            self.reached_keys[bit.0] &= !bit.1;
            return false;
        }

        if event_type != EVENT_KEY_DOWN {
            return false;
        }

        self.sent_to_game = false;
        let swallowed = self.handle_key_down(mac_keycode, vk, flags, is_repeat, bit);
        if !swallowed || self.sent_to_game {
            self.reached_keys[bit.0] |= bit.1;
        } else {
            self.reached_keys[bit.0] &= !bit.1;
        }
        swallowed
    }

    fn handle_key_down(
        &mut self,
        mac_keycode: u16,
        vk: u16,
        flags: u64,
        os_repeat: bool,
        bit: (usize, u64),
    ) -> bool {
        let reached = self.reached_keys[bit.0] & bit.1 != 0;
        let tracked_repeat = self.down_keys[bit.0] & bit.1 != 0
            && (!self.game_app || !reached || self.host.key_is_down(mac_keycode));
        let repeat = os_repeat || tracked_repeat;
        self.down_keys[bit.0] |= bit.1;

        let (held, caps) = decode_cg_modifiers(flags);
        self.held = held;
        let mods = self.modifiers();
        let switch = self.settings.switch_hotkey;
        let required = if switch.key == 0 { switch.modifiers } else { 0 };
        self.chord.update(mods, required, true, false);

        if switch.modifiers != 0 && switch.key != 0 && vk == switch.key && mods == switch.modifiers
        {
            self.toggle();
            return true;
        }
        let convert = self.settings.convert.hotkey;
        if convert.modifiers != 0
            && convert.key != 0
            && vk == convert.key
            && mods == convert.modifiers
        {
            self.auto_space = false;
            self.host.trigger_convert_clipboard();
            return true;
        }
        if self.ime_claims_foreground() {
            self.engine.reset();
            self.run.reset();
            self.auto_space = false;
            return false;
        }
        if self.host.is_secure_input() {
            self.engine.reset();
            self.reset_suggest();
            self.host.insights_discard();
            return false;
        }
        if mods & (CONTROL | ALT | WIN) != 0 {
            if self.browser_fix_active() {
                // macOS browser address bar shortcuts use Command (WIN bit).
                if mods == WIN && vk == 0x54 {
                    self.host.browser_assume_at_end();
                } else if mods == WIN && matches!(vk, 0x4C | 0x4B | 0x41) {
                    self.host.browser_mark_at_end();
                    self.host.browser_schedule_probe(20);
                } else if mods == WIN && matches!(vk, 0x25 | 0x24) {
                    self.host.browser_mark_mid_text();
                } else if mods == WIN && matches!(vk, 0x27 | 0x23) {
                    self.host.browser_mark_at_end();
                } else {
                    self.host.browser_schedule_probe(25);
                }
            }
            self.engine.key(Key::Break);
            self.reset_suggest();
            self.host.insights_discard();
            self.host.insights_focus_moved();
            return false;
        }
        if !self.layout_allowed_for_hook() {
            self.engine.reset();
            self.reset_suggest();
            self.host.insights_discard();
            return false;
        }

        let kind = if vk == 0 {
            KeyKind::Break
        } else {
            classify_canonical(vk, mods & SHIFT != 0, caps)
        };

        if self.browser_fix_active() {
            if mods == 0 && vk == 0x75 {
                self.host.browser_assume_at_end();
            } else {
                match kind {
                    KeyKind::Break => match vk {
                        0x25 | 0x24 => self.host.browser_mark_mid_text(),
                        0x23 => self.host.browser_mark_at_end(),
                        _ => self.host.browser_schedule_probe(15),
                    },
                    KeyKind::Char('\n' | '\t') => self.host.browser_schedule_probe(25),
                    _ => {}
                }
            }
        }

        // Game mode chat open/close tracking.
        if self.game_app && !repeat && kind == KeyKind::Char('\n') {
            self.game_chat = !self.game_chat;
            self.reset_suggest();
        }
        if self.game_app && !repeat && !self.game_chat && kind == KeyKind::Char('/') {
            self.game_chat = true;
            self.reset_suggest();
        }
        let escape_passes = kind == KeyKind::Escape && !self.settings.escape_restores;
        if self.game_app && (repeat || escape_passes) {
            if escape_passes || matches!(kind, KeyKind::Char(c) if c.is_alphanumeric()) {
                self.game_chat = false;
            }
            self.engine.reset();
            self.reset_suggest();
            self.host.insights_discard();
            return false;
        }

        // Auto-space after picking an AI suggestion.
        if std::mem::take(&mut self.auto_space) {
            match kind {
                KeyKind::Char(' ') => return true,
                KeyKind::Char(c @ ('.' | ',' | ';' | ':' | '!' | '?' | ')')) => {
                    self.host.insights_boundary();
                    self.run.reset();
                    self.engine.key(Key::Char(c));
                    self.send_change(1, "", Some((mac_keycode, flags)));
                    return true;
                }
                _ => {}
            }
        }

        // Visible AI suggestion popup interactions (1-5 / F1-F5 / PgUp / PgDn / Esc).
        if self.host.suggest_visible() {
            if !self.suggest_active() {
                self.reset_suggest();
            } else {
                let index = match (self.settings.method, kind) {
                    (InputMethod::Vni, _) if mods == 0 && (0x70..=0x74).contains(&vk) => {
                        Some((vk - 0x70) as usize)
                    }
                    (InputMethod::Vni, _) => None,
                    (_, KeyKind::Char(c @ '1'..='5')) => Some((c as u8 - b'1') as usize),
                    _ => None,
                };
                if let Some(index) = index {
                    if self.apply_suggestion_choice(index) {
                        return true;
                    }
                    if self.settings.method == InputMethod::Vni {
                        return true;
                    }
                } else if mods == 0
                    && matches!(vk, 0x21 | 0x22)
                    && self.host.suggest_turn_page(&self.run, vk == 0x22)
                {
                    return true;
                } else if kind == KeyKind::Escape {
                    if self.collecting() {
                        self.host.insights_suggestion_dismissed();
                    }
                    self.run.lock_all();
                    self.host.suggest_hide();
                    return true;
                }
            }
        }

        let key = match kind {
            KeyKind::Char(c) => Key::Char(c),
            KeyKind::Backspace => Key::Backspace,
            KeyKind::Escape => Key::Escape,
            KeyKind::Break => Key::Break,
            KeyKind::Ignore => return false,
        };
        let out = self.engine.key(key);
        self.track_suggest(key, &out);
        self.track_insights(kind, &out);

        if out.is_pass() {
            if kind == KeyKind::Escape {
                self.game_chat = false;
            }
            return false;
        }

        match kind {
            KeyKind::Char(c) if self.game_app && !matches!(c, '\n' | '\r' | '\t') => {
                let mut text = out.text.clone();
                if out.pass_key {
                    text.push(c);
                }
                let mut steps = vec![InjectStep::KeyDown {
                    mac_keycode,
                    flags,
                }];
                self.sent_to_game = true;
                steps.extend(self.change_steps(out.backspaces + 1, &text));
                self.host.emit_steps(&steps);
                true
            }
            _ => {
                self.send_change(
                    out.backspaces,
                    &out.text,
                    out.pass_key.then_some((mac_keycode, flags)),
                );
                true
            }
        }
    }

    pub fn pick_suggestion(&mut self, index: usize) -> bool {
        if !self.host.suggest_visible() || !self.suggest_active() {
            return false;
        }
        self.apply_suggestion_choice(index)
    }

    fn apply_suggestion_choice(&mut self, index: usize) -> bool {
        let Some(choice) = self.host.suggest_shown_for(&self.run).get(index).cloned() else {
            return false;
        };
        let rejected = self.host.suggest_top_for(&self.run);
        self.host
            .suggest_selected_choice(&self.run, &choice, rejected);
        if self.collecting() && self.host.insights_current_is(&self.run.window()) {
            self.host
                .insights_suggestion_accepted(&choice, (index + 1) as u8);
        } else {
            self.host.insights_discard();
        }
        let typed = vimek_core::suggest::proper_case(&choice);
        let r = self.run.replace_window(&typed);
        self.run.lock_all();
        self.run.append(' ');
        self.engine.reset();
        self.host.suggest_hide();
        self.send_change(r.backspaces, &format!("{} ", r.insert), None);
        self.auto_space = true;
        true
    }

    fn change_steps(&self, backspaces: usize, text: &str) -> Vec<InjectStep> {
        let mut steps = Vec::new();
        if backspaces > 0
            && self.browser_fix_active()
            && self.host.browser_state() == AddressBarState::AddressBarAtEnd
        {
            steps.push(InjectStep::DeleteSelection);
        }
        steps.extend(system::build_text_steps(
            backspaces,
            text,
            MAX_UNICODE_CHUNK_UTF16,
        ));
        steps
    }

    fn send_change(&mut self, backspaces: usize, text: &str, original: Option<(u16, u64)>) {
        let mut steps = self.change_steps(backspaces, text);
        if let Some((mac_keycode, flags)) = original {
            steps.push(InjectStep::KeyDown {
                mac_keycode,
                flags,
            });
        }
        if !steps.is_empty() {
            self.host.emit_steps(&steps);
        }
    }

    fn track_suggest(&mut self, key: Key, out: &Output) {
        if !self.suggest_active() {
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
            Key::Char('\n' | '\t') => {
                let clause = self.run.screen();
                if !clause.is_ascii() {
                    self.host.suggest_committed(&clause, self.game_app);
                }
                self.reset_suggest();
                return;
            }
            Key::Backspace => {
                self.run.key('\u{8}');
                self.run.erase(out.backspaces + usize::from(out.pass_key));
                self.run.append_str(&out.text);
            }
            Key::Break => {
                let clause = self.run.screen();
                if !clause.is_ascii() {
                    self.host.suggest_committed(&clause, self.game_app);
                }
                self.reset_suggest();
                return;
            }
            Key::Escape => {
                self.reset_suggest();
                return;
            }
            Key::Char(_) => {
                self.reset_suggest();
                return;
            }
        }
        self.host.suggest_changed(&self.run, self.game_app);
    }

    fn track_insights(&mut self, kind: KeyKind, out: &Output) {
        if !self.host.insights_active() {
            return;
        }
        if !self.collecting() {
            self.host.insights_discard();
            return;
        }
        let passed = out.pass_key;
        let input = match kind {
            KeyKind::Char(c) => vimek_insights::Input::Char { c, passed },
            KeyKind::Backspace => vimek_insights::Input::Backspace { passed },
            KeyKind::Escape => vimek_insights::Input::Escape,
            KeyKind::Break => {
                self.host.insights_boundary();
                return;
            }
            KeyKind::Ignore => return,
        };
        self.host
            .insights_key(self.insight_category, input, out.backspaces, &out.text);
        if matches!(kind, KeyKind::Char('\n' | '\t')) {
            self.host.insights_boundary();
            self.host.insights_focus_moved();
        }
    }
}

// ---------------------------------------------------------------- global resident hook bridge

fn global_processor() -> &'static Mutex<HookProcessor<LiveHookHost>> {
    static PROC: OnceLock<Mutex<HookProcessor<LiveHookHost>>> = OnceLock::new();
    PROC.get_or_init(|| Mutex::new(HookProcessor::new(LiveHookHost)))
}

pub fn start() {
    let _ = global_processor();
    let _ = std::thread::Builder::new()
        .name("vimek-event-tap".into())
        .spawn(|| {
            crate::ffi::event_tap_run();
        });
}

pub fn stop() {
    crate::ffi::event_tap_stop();
}

pub fn on_cg_key_event(event_type: i32, keycode: u16, flags: u64, is_repeat: bool) -> bool {
    let mut proc = global_processor()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    proc.on_key_event(event_type, keycode, flags, is_repeat)
}

pub fn on_cg_mouse_event(button: i32, is_down: bool) {
    let mut proc = global_processor()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    proc.on_mouse_event(button, is_down);
}

pub fn on_active_app_changed(app: ActiveApp) {
    let mut proc = global_processor()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    proc.active_app_changed(app);
}

pub fn pick_suggestion_from_popup(index: usize) {
    let mut proc = global_processor()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let _ = proc.pick_suggestion(index);
}
