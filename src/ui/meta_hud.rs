// Meta HUD view, tier switcher, and global settings/meta update handlers.

use iced::widget::{button, column, container, row, text};
use iced::Element;

use crate::core::{Language, Tier};

use super::{dark_wood_panel_style, Message, PuzzleApp, ACCENT_GOLD, MODAL_BORDER, TEXT_CREAM, TEXT_MUTED};

impl PuzzleApp {
    /// Run the daily check-in at application startup and record today's bonus for the home HUD.
    pub fn run_startup_checkin(&mut self) -> u32 {
        let award = self.meta.checkin_now();
        self.checkin_bonus = award;
        award
    }

    /// Render the Collection Home Meta HUD card (coins, stars, EXP/level, streak,
    /// tier switcher, and optional daily check-in bonus banner).
    pub(super) fn view_meta_hud(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let total_stars: u32 = self.meta.profile.stars.values().map(|&s| u32::from(s)).sum();
        let meta_stats = format_meta_stats(
            lang,
            self.meta.profile.coins,
            total_stars,
            self.meta.profile.level,
            self.meta.profile.exp,
            self.meta.profile.checkin_streak,
        );
        let tier_title = match lang {
            Language::Chinese => "难度档位:",
            Language::English => "Tier:",
        };
        let mut tier_row = row![text(tier_title).size(13).color(TEXT_MUTED)]
            .spacing(8)
            .align_y(iced::Alignment::Center);
        for tier in [Tier::Sprout, Tier::Artisan, Tier::Master] {
            let label = format_tier_button_label(lang, tier, self.meta.tier == tier);
            tier_row = tier_row.push(
                button(text(label).size(12))
                    .padding([4, 12])
                    .on_press(Message::SelectTier(tier)),
            );
        }

        let mut meta_col = column![text(meta_stats).size(13).color(TEXT_CREAM), tier_row]
            .spacing(8)
            .align_x(iced::Alignment::Center);
        if self.checkin_bonus > 0 {
            let bonus_text = format_checkin_banner(lang, self.checkin_bonus);
            meta_col = meta_col.push(text(bonus_text).size(13).color(ACCENT_GOLD));
        }

        container(meta_col)
            .padding([10, 18])
            .style(dark_wood_panel_style(MODAL_BORDER))
            .into()
    }

    pub(super) fn handle_toggle_language(&mut self) {
        let next = match self.meta.language {
            Language::Chinese => Language::English,
            Language::English => Language::Chinese,
        };
        self.meta.set_language(next);
    }

    pub(super) fn handle_select_tier(&mut self, tier: Tier) {
        self.meta.set_tier(tier);
    }

    pub(super) fn handle_toggle_sound(&mut self) {
        self.meta.set_sound_enabled(!self.meta.sound_enabled);
    }

    pub(super) fn handle_toggle_help(&mut self) {
        self.meta.show_help = !self.meta.show_help;
    }

    pub(super) fn handle_dismiss_break_reminder(&mut self) {
        self.meta.show_break_reminder = false;
    }
}

/// Format the Meta HUD top summary line using verified crisp glyphs (`★`).
pub(super) fn format_meta_stats(
    lang: &Language,
    coins: u32,
    total_stars: u32,
    level: u32,
    exp: u32,
    streak: u32,
) -> String {
    match lang {
        Language::Chinese => {
            format!("木币: {coins}   总星数: {total_stars}★   等级: Lv.{level} ({exp} EXP)   连签: {streak}天")
        }
        Language::English => {
            format!("Coins: {coins}   Stars: {total_stars}★   Lv.{level} ({exp} EXP)   Streak: {streak}d")
        }
    }
}

/// Format a tier switcher button label using verified crisp `★` for the active tier.
pub(super) fn format_tier_button_label(lang: &Language, tier: Tier, active: bool) -> String {
    let name = tier_label(lang, tier);
    if active {
        format!("\u{2605} {name}")
    } else {
        name.to_string()
    }
}

/// Format the daily check-in reward banner using verified crisp `★` (no emoji tofu).
pub(super) fn format_checkin_banner(lang: &Language, bonus: u32) -> String {
    match lang {
        Language::Chinese => format!("\u{2605} 今日签到奖励: +{bonus} 木币"),
        Language::English => format!("\u{2605} Daily Check-in: +{bonus} Coins"),
    }
}

/// Localized display label for a progression difficulty tier.
fn tier_label(lang: &Language, tier: Tier) -> &'static str {
    match (lang, tier) {
        (Language::Chinese, Tier::Sprout) => "萌新",
        (Language::English, Tier::Sprout) => "Sprout",
        (Language::Chinese, Tier::Artisan) => "匠人",
        (Language::English, Tier::Artisan) => "Artisan",
        (Language::Chinese, Tier::Master) => "大师",
        (Language::English, Tier::Master) => "Master",
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{fresh_app, fresh_app_with_dir, TempTestDir};
    use super::*;
    use crate::meta::MetaState;

    #[test]
    fn select_tier_startup_checkin_and_language_guard() {
        let mut app = fresh_app();

        // Tier switcher updates meta.tier.
        let _ = app.update(Message::SelectTier(Tier::Master));
        assert_eq!(app.meta.tier, Tier::Master);
        let _ = app.update(Message::SelectTier(Tier::Artisan));
        assert_eq!(app.meta.tier, Tier::Artisan);

        // Startup check-in awards coins once per day and stores checkin_bonus.
        let coins_before = app.meta.profile.coins;
        let bonus = app.run_startup_checkin();
        assert_eq!(bonus, 5);
        assert_eq!(app.checkin_bonus, 5);
        assert_eq!(app.meta.profile.coins, coins_before + 5);
        assert_eq!(app.run_startup_checkin(), 0, "same-day check-in awards 0");

        // Language toggle is blocked when no CJK font is available.
        app.meta.cjk_available = false;
        app.meta.language = Language::English;
        let _ = app.update(Message::ToggleLanguage);
        assert_eq!(
            app.meta.language,
            Language::English,
            "ToggleLanguage must not switch to Chinese without a CJK font"
        );
        app.meta.cjk_available = true;
        let _ = app.update(Message::ToggleLanguage);
        assert_eq!(app.meta.language, Language::Chinese);
    }

    #[test]
    fn settings_messages_persist_via_meta_setters() {
        let dir = TempTestDir::new("ui-settings-persist");
        let mut app = fresh_app_with_dir(Some(dir.path()));
        app.meta = MetaState::with_data_dir_and_cjk(Some(dir.path()), true);
        assert_eq!(app.meta.language, Language::Chinese);
        assert!(app.meta.sound_enabled);
        assert_eq!(app.meta.tier, Tier::Sprout);

        // Toggle language (Chinese -> English), toggle sound (true -> false), switch tier (-> Master).
        let _ = app.update(Message::ToggleLanguage);
        let _ = app.update(Message::ToggleSound);
        let _ = app.update(Message::SelectTier(Tier::Master));

        assert_eq!(app.meta.language, Language::English);
        assert!(!app.meta.sound_enabled);
        assert_eq!(app.meta.tier, Tier::Master);
        assert!(
            dir.path().join("settings.json").exists(),
            "UI settings toggles must persist settings.json"
        );

        // Reload from the same temp dir and verify all three persisted values round-trip.
        let reloaded = MetaState::with_data_dir_and_cjk(Some(dir.path()), true);
        assert_eq!(reloaded.language, Language::English);
        assert!(!reloaded.sound_enabled);
        assert_eq!(reloaded.tier, Tier::Master);

        // Toggle language back to Chinese and verify persistence.
        let _ = app.update(Message::ToggleLanguage);
        assert_eq!(app.meta.language, Language::Chinese);
        let reloaded_zh = MetaState::with_data_dir_and_cjk(Some(dir.path()), true);
        assert_eq!(reloaded_zh.language, Language::Chinese);

        // Reload without CJK font falls back to English.
        let reloaded_no_cjk = MetaState::with_data_dir_and_cjk(Some(dir.path()), false);
        assert_eq!(reloaded_no_cjk.language, Language::English);
        assert!(!reloaded_no_cjk.sound_enabled);
        assert_eq!(reloaded_no_cjk.tier, Tier::Master);
    }
}
