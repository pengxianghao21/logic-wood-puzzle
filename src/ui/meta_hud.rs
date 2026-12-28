// Global Workshop top bar, Stamp Album badge, Craft Material skin switcher modal,
// craft tier selector, and meta settings handlers.

use iced::widget::{button, column, container, horizontal_space, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::core::{Language, Tier};
use crate::games::tiling::{I18n, I18nKey};
use crate::meta::{DesktopMaterial, ThemeMode};

use super::svg_assets::{themed_icon, UiIcon};
use super::{btn_lang_button, theme, type_scale, Message, PuzzleApp};

/// Render a crisp 3-tone color swatch strip representing a `DesktopMaterial`.
fn material_swatch_strip(
    swatch: (Color, Color, Color),
    border_col: Color,
    dot_w: f32,
    dot_h: f32,
    radius: f32,
    gap: f32,
) -> Element<'static, Message> {
    let chip = |fill: Color, w: f32| -> Element<'static, Message> {
        container(text(""))
            .width(Length::Fixed(w))
            .height(Length::Fixed(dot_h))
            .style(move |_theme| container::Style {
                background: Some(Background::Color(fill)),
                border: Border {
                    color: border_col,
                    width: 1.0,
                    radius: radius.into(),
                },
                ..Default::default()
            })
            .into()
    };
    row![
        chip(swatch.0, dot_w),
        chip(swatch.1, dot_w * 0.85),
        chip(swatch.2, dot_w * 0.72),
    ]
    .spacing(gap)
    .align_y(Alignment::Center)
    .into()
}

impl PuzzleApp {
    /// Global compact controls (Surfaces material picker, Theme Sun/Moon, Sound On/Off,
    /// Language EN/中文) shared across Collection Home and every game screen.
    pub(super) fn view_global_controls(&self, show_theme_label: bool) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let mode = self.meta.theme;
        let p = theme::palette_for_material(mat);

        let swatch_dots = material_swatch_strip(
            theme::material_swatch_colors(mat),
            p.board_frame_edge,
            9.0,
            9.0,
            4.5,
            3.0,
        );
        let surfaces_label = material_picker_button_label(lang);
        let mat_content: Element<'_, Message> = if show_theme_label {
            row![swatch_dots, text(surfaces_label).size(13).color(p.ink_primary)]
                .spacing(6)
                .align_y(Alignment::Center)
                .into()
        } else {
            swatch_dots
        };
        let btn_material = if self.show_material_picker {
            button(mat_content)
                .padding(if show_theme_label { [7, 12] } else { [8, 9] })
                .style(theme::active_pill_button_mat(mat))
                .on_press(Message::ToggleMaterialPicker)
        } else {
            button(mat_content)
                .padding(if show_theme_label { [7, 12] } else { [8, 9] })
                .style(theme::secondary_button_mat(mat))
                .on_press(Message::ToggleMaterialPicker)
        };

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
            .style(theme::secondary_button_mat(mat))
            .on_press(Message::ToggleTheme);

        let (sound_icon, sound_tint) = if self.meta.sound_enabled {
            (UiIcon::SoundOn, p.ink_primary)
        } else {
            (UiIcon::SoundOff, p.ink_secondary)
        };
        let btn_sound = button(themed_icon(sound_icon, 18.0, sound_tint))
            .padding([7, 10])
            .style(theme::secondary_button_mat(mat))
            .on_press(Message::ToggleSound);

        let btn_lang = btn_lang_button(lang, self.meta.cjk_available, mat);

        row![btn_material, btn_theme, btn_sound, btn_lang]
            .spacing(if show_theme_label { 8 } else { 6 })
            .align_y(Alignment::Center)
            .into()
    }

    /// Collection Home top workshop bar: clickable Workshop Stamp Album pill (opens
    /// full-screen Workshop Collection Book) on the left, global Surfaces / Theme / Sound /
    /// Language controls on the right (zero F2P chrome).
    pub(super) fn view_workshop_top_bar(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

        let stamps = self.meta.profile.total_stamps();
        let stars = self.meta.profile.total_stars();
        let summary = format_workshop_album_pill(lang, stamps, stars);

        let stamp_pill = button(
            row![
                themed_icon(UiIcon::Stamp, 18.0, p.accent_gold),
                text(summary).size(ts.caption + 1.0).color(p.ink_primary),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([7, 14])
        .style(theme::active_pill_button_mat(mat))
        .on_press(Message::OpenCollectionBook);

        let bar = row![stamp_pill, horizontal_space(), self.view_global_controls(true)]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill);

        container(bar)
            .width(Length::Fill)
            .padding([8, 14])
            .style(theme::toolbar_strip_style_mat(mat))
            .into()
    }

    /// Warm wooden modal overlay listing all 4 `DesktopMaterial` skins in a 2x2 grid
    /// with live 3-tone color swatches, localized titles, and stamp unlock gating.
    pub(super) fn view_material_picker_modal(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);
        let cur_stamps = self.meta.profile.total_stamps();

        let title = match lang {
            Language::Chinese => "工坊桌面材质",
            Language::English => "Workshop Surfaces",
        };
        let subtitle = match lang {
            Language::Chinese => format!("当前工坊印章 {cur_stamps} 枚 · 收集印章即可解锁更多手作桌面"),
            Language::English => format!("{cur_stamps} Workshop Stamps · Collect stamps to unlock surfaces"),
        };
        let close_label = match lang {
            Language::Chinese => "关闭",
            Language::English => "Close",
        };

        let make_card = |m: DesktopMaterial| -> Element<'_, Message> {
            let is_active = self.meta.material == m;
            let unlocked = self.meta.profile.is_desktop_material_unlocked(m);
            let req = m.required_stamps();
            let status_label = format_material_status(lang, is_active, unlocked, cur_stamps, req);
            let swatch = material_swatch_strip(
                theme::material_swatch_colors(m),
                p.board_frame_edge,
                42.0,
                24.0,
                6.0,
                6.0,
            );
            let name_color = if unlocked { p.ink_primary } else { p.btn_disabled_ink };
            let status_color = if is_active {
                p.accent_gold
            } else if unlocked {
                p.accent_sage
            } else {
                p.btn_disabled_ink
            };

            let status_row: Element<'_, Message> = if is_active {
                row![
                    themed_icon(UiIcon::Stamp, 15.0, p.accent_gold),
                    text(status_label).size(ts.caption).color(status_color),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .into()
            } else {
                text(status_label).size(ts.caption).color(status_color).into()
            };

            let card_content = column![
                swatch,
                text(m.display_name(lang)).size(ts.body).color(name_color),
                status_row,
            ]
            .spacing(8)
            .align_x(Alignment::Center)
            .width(Length::Fill);

            if is_active {
                // Non-interactive active plaque (no redundant clickable affordance, P5).
                container(card_content)
                    .width(Length::Fixed(244.0))
                    .height(Length::Fixed(112.0))
                    .padding([12, 16])
                    .align_x(iced::alignment::Horizontal::Center)
                    .align_y(iced::alignment::Vertical::Center)
                    .style(theme::flat_status_badge_style_mat(mat))
                    .into()
            } else {
                button(card_content)
                    .width(Length::Fixed(244.0))
                    .height(Length::Fixed(112.0))
                    .padding([12, 16])
                    .style(theme::card_button_mat(mat))
                    .on_press_maybe(if unlocked {
                        Some(Message::SelectMaterial(m))
                    } else {
                        None
                    })
                    .into()
            }
        };

        let all = DesktopMaterial::all();
        let grid = column![
            row![make_card(all[0]), make_card(all[1])].spacing(14),
            row![make_card(all[2]), make_card(all[3])].spacing(14),
        ]
        .spacing(14)
        .align_x(Alignment::Center);

        let modal = container(
            column![
                row![
                    themed_icon(UiIcon::Stamp, 22.0, p.accent_gold),
                    text(title).size(ts.h1).color(p.ink_primary),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                text(subtitle).size(ts.caption + 1.0).color(p.ink_secondary),
                grid,
                button(text(close_label).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 32])
                    .style(theme::primary_button_mat(mat))
                    .on_press(Message::ToggleMaterialPicker),
            ]
            .spacing(16)
            .align_x(Alignment::Center),
        )
        .padding([24, 30])
        .style(theme::wooden_modal_style_mat(mat));

        container(modal)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(theme::scrim_overlay_style_mat(mat))
            .into()
    }

    /// Clean compact craft-difficulty selector (`萌新 / 匠人 / 大师` or `Sprout / Artisan / Master`).
    pub(super) fn view_tier_selector(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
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
                    .style(theme::active_pill_button_mat(mat))
                    .on_press(Message::SelectTier(tier))
            } else {
                button(text(label).size(ts.caption + 1.0))
                    .padding([7, 16])
                    .style(theme::secondary_button_mat(mat))
                    .on_press(Message::SelectTier(tier))
            };
            tier_row = tier_row.push(btn);
        }

        let tier_note = tier_description(lang, self.meta.tier);

        container(
            column![tier_row, text(tier_note).size(ts.caption).color(p.ink_secondary)]
                .spacing(4)
                .align_x(Alignment::Center),
        )
        .padding([8, 16])
        .style(theme::wooden_card_style_mat(mat))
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

    pub(super) fn handle_toggle_material_picker(&mut self) {
        self.show_material_picker = !self.show_material_picker;
    }

    pub(super) fn handle_select_material(&mut self, material: DesktopMaterial) {
        let _ = self.meta.set_material(material);
    }

    pub(super) fn handle_toggle_help(&mut self) {
        self.meta.show_help = !self.meta.show_help;
    }

    pub(super) fn handle_dismiss_break_reminder(&mut self) {
        self.meta.show_break_reminder = false;
    }
}

/// Compact localized label for the global Surfaces material switcher button.
pub(super) fn material_picker_button_label(lang: &Language) -> &'static str {
    match lang {
        Language::Chinese => "材质",
        Language::English => "Surfaces",
    }
}

/// Localized status badge for a desktop material card inside the Material Switcher modal.
pub(super) fn format_material_status(
    lang: &Language,
    is_active: bool,
    unlocked: bool,
    cur_stamps: usize,
    req_stamps: usize,
) -> String {
    if is_active {
        match lang {
            Language::Chinese => "使用中".to_string(),
            Language::English => "Active".to_string(),
        }
    } else if unlocked {
        match lang {
            Language::Chinese => "已解锁 \u{00B7} 点击切换".to_string(),
            Language::English => "Unlocked \u{00B7} Apply".to_string(),
        }
    } else {
        match lang {
            Language::Chinese => format!("需 {req_stamps} 枚印章 ({cur_stamps}/{req_stamps})"),
            Language::English => format!("Needs {req_stamps} Stamps ({cur_stamps}/{req_stamps})"),
        }
    }
}

/// Format the Workshop Stamp Album summary pill using verified crisp glyphs (`★`, `·`).
pub(super) fn format_workshop_summary(lang: &Language, stamps: usize, total_stars: u32) -> String {
    match lang {
        Language::Chinese => format!("工坊印章 {stamps}  \u{00B7}  {total_stars}\u{2605}"),
        Language::English => format!("Stamps {stamps}  \u{00B7}  {total_stars}\u{2605}"),
    }
}

/// Format the Home top-bar clickable Workshop Stamp Album pill opening the Collection Book.
pub(super) fn format_workshop_album_pill(lang: &Language, stamps: usize, total_stars: u32) -> String {
    match lang {
        Language::Chinese => format!("工坊印章 {stamps} \u{00B7} {total_stars}\u{2605} \u{00B7} 收藏册"),
        Language::English => format!("Stamps {stamps} \u{00B7} {total_stars}\u{2605} \u{00B7} Album"),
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

        // Sunlit default & ToggleTheme switches Sunlit <-> Walnut (and SunlitBirch <-> WarmWalnut).
        assert_eq!(app.meta.theme, ThemeMode::Sunlit);
        assert_eq!(app.meta.material, DesktopMaterial::SunlitBirch);
        let _ = app.update(Message::ToggleTheme);
        assert_eq!(app.meta.theme, ThemeMode::Walnut);
        assert_eq!(app.meta.material, DesktopMaterial::WarmWalnut);
        let _ = app.update(Message::ToggleTheme);
        assert_eq!(app.meta.theme, ThemeMode::Sunlit);
        assert_eq!(app.meta.material, DesktopMaterial::SunlitBirch);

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

    #[test]
    fn material_picker_toggle_locked_refusal_unlocked_switch_and_persistence() {
        let dir = TempTestDir::new("ui-material-picker");
        let mut app = fresh_app_with_dir(Some(dir.path()));
        app.meta = MetaState::with_data_dir_and_cjk(Some(dir.path()), true);
        app.on_home = true;

        assert!(!app.show_material_picker);
        let _ = app.update(Message::ToggleMaterialPicker);
        assert!(app.show_material_picker);

        // Locked milestone material (SageFelt requires 6 stamps) must be refused.
        let _ = app.update(Message::SelectMaterial(DesktopMaterial::SageFelt));
        assert_eq!(
            app.meta.material,
            DesktopMaterial::SunlitBirch,
            "locked SageFelt must be refused"
        );

        // Starter WarmWalnut is always unlocked -> switches & persists immediately.
        let _ = app.update(Message::SelectMaterial(DesktopMaterial::WarmWalnut));
        assert_eq!(app.meta.material, DesktopMaterial::WarmWalnut);
        assert_eq!(app.meta.theme, ThemeMode::Walnut);

        // Unlock SageFelt and HoneyCedar in profile and verify live switching + persistence.
        app.meta
            .profile
            .unlocked_materials
            .push(DesktopMaterial::SageFelt.id().to_string());
        app.meta
            .profile
            .unlocked_materials
            .push(DesktopMaterial::HoneyCedar.id().to_string());
        app.meta.profile.save(app.meta.data_dir.as_deref());

        let _ = app.update(Message::SelectMaterial(DesktopMaterial::SageFelt));
        assert_eq!(app.meta.material, DesktopMaterial::SageFelt);
        assert_eq!(app.meta.theme, ThemeMode::Sunlit);

        let reloaded = MetaState::with_data_dir_and_cjk(Some(dir.path()), true);
        assert_eq!(reloaded.material, DesktopMaterial::SageFelt);

        // Smoke-render modal across all 4 materials and both languages.
        for mat in DesktopMaterial::all() {
            let _ = app.update(Message::SelectMaterial(mat));
            assert_eq!(app.meta.material, mat);
            for lang in [Language::Chinese, Language::English] {
                app.meta.language = lang;
                drop(app.view());
            }
        }

        // Escape dismisses open Material Switcher BEFORE navigating back to Home.
        app.on_home = false;
        assert!(app.show_material_picker);
        let _ = app.update(Message::EscapeKey);
        assert!(
            !app.show_material_picker,
            "first Escape must close Material Picker modal"
        );
        assert!(
            !app.on_home,
            "first Escape must NOT navigate back while dismissing modal"
        );
        let _ = app.update(Message::EscapeKey);
        assert!(app.on_home, "second Escape navigates back to Home");
    }
}
