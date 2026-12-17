// Global Workshop top bar, Stamp Album badge, craft tier selector, and meta settings handlers.

use iced::widget::{button, column, container, horizontal_space, row, text};
use iced::{Alignment, Element, Length};

use crate::core::{Language, Tier};
use crate::games::tiling::{I18n, I18nKey};
use crate::meta::ThemeMode;

use super::svg_assets::{themed_icon, UiIcon};
use super::{btn_lang_button, theme, type_scale, Message, PuzzleApp};

impl PuzzleApp {
    /// Global compact controls (Theme Sun/Moon, Sound On/Off, Language EN/中文)
    /// shared across Collection Home and every game screen.
    pub(super) fn view_global_controls(&self, show_theme_label: bool) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mode = self.meta.theme;
        let p = theme::palette(mode);

        let (theme_icon, theme_key) = match mode {
            ThemeMode::Sunlit => (UiIcon::Sun, I18nKey::ThemeSunlit),
            ThemeMode::Walnut => (UiIcon::Moon, I18nKey::ThemeWalnut),
        };
        let theme_content: Element<'_, Message> = if show_theme_label {
            row![
                themed_icon(theme_icon, 18.0, p.accent_gold),
                text(I18n::t(lang, theme_key)).size(13).color(p.ink_primary),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
        } else {
            themed_icon(theme_icon, 18.0, p.accent_gold)
        };
        let btn_theme = button(theme_content)
            .padding(if show_theme_label { [7, 12] } else { [7, 10] })
            .style(theme::secondary_button(mode))
            .on_press(Message::ToggleTheme);

        let (sound_icon, sound_tint) = if self.meta.sound_enabled {
            (UiIcon::SoundOn, p.ink_primary)
        } else {
            (UiIcon::SoundOff, p.ink_secondary)
        };
        let btn_sound = button(themed_icon(sound_icon, 18.0, sound_tint))
            .padding([7, 10])
            .style(theme::secondary_button(mode))
            .on_press(Message::ToggleSound);

        let btn_lang = btn_lang_button(lang, self.meta.cjk_available, mode);

        row![btn_theme, btn_sound, btn_lang]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
    }

    /// Collection Home top workshop bar: Workshop Stamp Album summary on the left,
    /// global Theme / Sound / Language controls on the right (zero F2P chrome).
    pub(super) fn view_workshop_top_bar(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mode = self.meta.theme;
        let p = theme::palette(mode);
        let ts = type_scale(self.meta.tier);

        let stamps = self.meta.profile.total_stamps();
        let stars = self.meta.profile.total_stars();
        let summary = format_workshop_summary(lang, stamps, stars);

        let stamp_pill = container(
            row![
                themed_icon(UiIcon::Stamp, 18.0, p.accent_gold),
                text(summary).size(ts.caption + 1.0).color(p.ink_primary),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([7, 14])
        .style(theme::stamp_badge_style(mode));

        let bar = row![stamp_pill, horizontal_space(), self.view_global_controls(true)]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill);

        container(bar)
            .width(Length::Fill)
            .padding([10, 16])
            .style(theme::toolbar_strip_style(mode))
            .into()
    }

    /// Clean compact craft-difficulty selector (`萌新 / 匠人 / 大师` or `Sprout / Artisan / Master`).
    pub(super) fn view_tier_selector(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mode = self.meta.theme;
        let p = theme::palette(mode);
        let ts = type_scale(self.meta.tier);

        let tier_title = match lang {
            Language::Chinese => "体验档位",
            Language::English => "Craft Tier",
        };
        let mut tier_row = row![text(tier_title).size(ts.caption).color(p.ink_secondary)]
            .spacing(8)
            .align_y(Alignment::Center);

        for tier in [Tier::Sprout, Tier::Artisan, Tier::Master] {
            let active = self.meta.tier == tier;
            let label = format_tier_button_label(lang, tier, active);
            let btn = if active {
                button(text(label).size(ts.caption + 1.0))
                    .padding([7, 16])
                    .style(theme::active_pill_button(mode))
                    .on_press(Message::SelectTier(tier))
            } else {
                button(text(label).size(ts.caption + 1.0))
                    .padding([7, 16])
                    .style(theme::secondary_button(mode))
                    .on_press(Message::SelectTier(tier))
            };
            tier_row = tier_row.push(btn);
        }

        let tier_note = tier_description(lang, self.meta.tier);

        container(
            column![tier_row, text(tier_note).size(ts.caption).color(p.ink_secondary)]
                .spacing(6)
                .align_x(Alignment::Center),
        )
        .padding([10, 18])
        .style(theme::wooden_card_style(mode))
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

    pub(super) fn handle_toggle_theme(&mut self) {
        let next = match self.meta.theme {
            ThemeMode::Sunlit => ThemeMode::Walnut,
            ThemeMode::Walnut => ThemeMode::Sunlit,
        };
        self.meta.set_theme(next);
    }

    pub(super) fn handle_toggle_help(&mut self) {
        self.meta.show_help = !self.meta.show_help;
    }

    pub(super) fn handle_dismiss_break_reminder(&mut self) {
        self.meta.show_break_reminder = false;
    }
}

/// Format the Workshop Stamp Album summary pill using verified crisp glyphs (`★`, `·`).
pub(super) fn format_workshop_summary(lang: &Language, stamps: usize, total_stars: u32) -> String {
    match lang {
        Language::Chinese => format!("工坊印章 {stamps}  \u{00B7}  {total_stars}\u{2605}"),
        Language::English => format!("Stamps {stamps}  \u{00B7}  {total_stars}\u{2605}"),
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

/// Localized display label for a craft difficulty tier.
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

/// Short localized description of each craft tier (zero F2P terms, zero tofu glyphs).
fn tier_description(lang: &Language, tier: Tier) -> &'static str {
    match (lang, tier) {
        (Language::Chinese, Tier::Sprout) => "大号字体 · 免费三步提示与温和防卡死引导",
        (Language::English, Tier::Sprout) => "Large readable text · Free hints & gentle idle nudges",
        (Language::Chinese, Tier::Artisan) => "经典手感 · 免费三步提示与标准节奏",
        (Language::English, Tier::Artisan) => "Classic feel · Free progressive hints & balanced pacing",
        (Language::Chinese, Tier::Master) => "自律挑战 · 仅保留 L1/L2 轻提示，禁用剧透与自动解法",
        (Language::English, Tier::Master) => "No-spoiler challenge · L1/L2 nudges only, L3/L4 disabled",
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{fresh_app, fresh_app_with_dir, TempTestDir};
    use super::*;
    use crate::meta::MetaState;

    #[test]
    fn select_tier_theme_toggle_and_language_guard() {
        let mut app = fresh_app();

        // Sunlit default & ToggleTheme switches Sunlit <-> Walnut.
        assert_eq!(app.meta.theme, ThemeMode::Sunlit);
        let _ = app.update(Message::ToggleTheme);
        assert_eq!(app.meta.theme, ThemeMode::Walnut);
        let _ = app.update(Message::ToggleTheme);
        assert_eq!(app.meta.theme, ThemeMode::Sunlit);

        // Tier switcher updates meta.tier.
        let _ = app.update(Message::SelectTier(Tier::Master));
        assert_eq!(app.meta.tier, Tier::Master);
        let _ = app.update(Message::SelectTier(Tier::Artisan));
        assert_eq!(app.meta.tier, Tier::Artisan);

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
        assert_eq!(app.meta.theme, ThemeMode::Sunlit);

        // Toggle language (Chinese -> English), sound (true -> false), theme (Sunlit -> Walnut), tier (-> Master).
        let _ = app.update(Message::ToggleLanguage);
        let _ = app.update(Message::ToggleSound);
        let _ = app.update(Message::ToggleTheme);
        let _ = app.update(Message::SelectTier(Tier::Master));

        assert_eq!(app.meta.language, Language::English);
        assert!(!app.meta.sound_enabled);
        assert_eq!(app.meta.theme, ThemeMode::Walnut);
        assert_eq!(app.meta.tier, Tier::Master);
        assert!(
            dir.path().join("settings.json").exists(),
            "UI settings toggles must persist settings.json"
        );

        // Reload from the same temp dir and verify all four persisted values round-trip.
        let reloaded = MetaState::with_data_dir_and_cjk(Some(dir.path()), true);
        assert_eq!(reloaded.language, Language::English);
        assert!(!reloaded.sound_enabled);
        assert_eq!(reloaded.theme, ThemeMode::Walnut);
        assert_eq!(reloaded.tier, Tier::Master);

        // Toggle theme back to Sunlit and language back to Chinese and verify persistence.
        let _ = app.update(Message::ToggleTheme);
        let _ = app.update(Message::ToggleLanguage);
        assert_eq!(app.meta.theme, ThemeMode::Sunlit);
        assert_eq!(app.meta.language, Language::Chinese);
        let reloaded_zh = MetaState::with_data_dir_and_cjk(Some(dir.path()), true);
        assert_eq!(reloaded_zh.theme, ThemeMode::Sunlit);
        assert_eq!(reloaded_zh.language, Language::Chinese);

        // Reload without CJK font falls back to English while preserving sound/tier/theme.
        let reloaded_no_cjk = MetaState::with_data_dir_and_cjk(Some(dir.path()), false);
        assert_eq!(reloaded_no_cjk.language, Language::English);
        assert!(!reloaded_no_cjk.sound_enabled);
        assert_eq!(reloaded_no_cjk.theme, ThemeMode::Sunlit);
        assert_eq!(reloaded_no_cjk.tier, Tier::Master);
    }
}
