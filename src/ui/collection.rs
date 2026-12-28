// Full-screen Workshop Collection Book / Stamp Album (v0.5).
//
// Three craft tabs with zero F2P jargon and zero blank placeholders:
//   1. Stamp Map (`WorldMap::workshop_v05()` — 4 populated craft regions, 56 levels
//      across Tiling, Memory Match, Sokoban, and Wood Sudoku, direct 1-click launch).
//   2. Materials (`DesktopMaterial::all()` — 2×2 craft gallery with 3-swatch bars,
//      stamp milestones, and 1-click equip persisted to `settings.json`).
//   3. Wood Totems (`svg_assets::all_totem_meta()` — 5×3 cabinet grid of all 15
//      carved wooden nature totems with localized notes and collection status).

use iced::widget::{button, column, container, horizontal_space, row, scrollable, text, Space};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::core::{GameKind, Language};
use crate::games::memory::{MemoryDifficulty, MemoryI18n, MemoryI18nKey, MemoryPlayMode};
use crate::games::sokoban::SokobanState;
use crate::games::sudoku::SudokuState;
use crate::games::tiling::{stage_index_by_key, GameMode, I18n, I18nKey};
use crate::meta::DesktopMaterial;

use super::meta_hud::format_workshop_summary;
use super::svg_assets::{all_totem_meta, memory_totem_svg, themed_icon, UiIcon};
use super::{format_stars, theme, type_scale, Message, PuzzleApp};

/// Active tab inside the full-screen Workshop Collection Book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectionTab {
    StampMap,
    Materials,
    Totems,
}

const COLLECTION_STAMP_MAP_SCROLL_ID: &str = "collection_stamp_map";
const COLLECTION_MATERIALS_SCROLL_ID: &str = "collection_materials";
const COLLECTION_TOTEMS_SCROLL_ID: &str = "collection_totems";

impl CollectionTab {
    /// Distinct, stable `scrollable::Id` for each Collection Book tab so every
    /// tab's scroll viewport is uniquely addressable.
    pub(super) fn scrollable_id(self) -> scrollable::Id {
        match self {
            CollectionTab::StampMap => scrollable::Id::new(COLLECTION_STAMP_MAP_SCROLL_ID),
            CollectionTab::Materials => scrollable::Id::new(COLLECTION_MATERIALS_SCROLL_ID),
            CollectionTab::Totems => scrollable::Id::new(COLLECTION_TOTEMS_SCROLL_ID),
        }
    }
}

/// Render a wide 3-tone color swatch bar representing a `DesktopMaterial`.
fn gallery_material_swatch_bar(swatch: (Color, Color, Color), border_col: Color) -> Element<'static, Message> {
    let chip = |fill: Color, w: f32| -> Element<'static, Message> {
        container(text(""))
            .width(Length::Fixed(w))
            .height(Length::Fixed(30.0))
            .style(move |_theme| container::Style {
                background: Some(Background::Color(fill)),
                border: Border {
                    color: border_col,
                    width: 1.2,
                    radius: 8.0.into(),
                },
                ..Default::default()
            })
            .into()
    };
    row![chip(swatch.0, 88.0), chip(swatch.1, 70.0), chip(swatch.2, 54.0)]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}

impl PuzzleApp {
    pub(super) fn handle_open_collection_book(&mut self) {
        self.cancel_active_solver();
        self.tiling.solution_anim = None;
        self.memory_last_tick = None;
        self.memory_status = None;
        self.last_meta_delta = None;
        self.show_material_picker = false;
        self.show_settings = false;
        self.pattern_select = false;
        self.ladder_select = false;
        self.blueprint_editor_open = false;
        self.on_home = false;
        self.on_collection = true;
    }

    pub(super) fn handle_close_collection_book(&mut self) {
        self.on_collection = false;
        self.on_home = true;
    }

    pub(super) fn handle_collection_select_tab(&mut self, tab: CollectionTab) {
        self.collection_tab = tab;
    }

    /// Launch directly from a Stamp Map medallion into the exact target level.
    pub(super) fn handle_collection_launch_level(&mut self, game: GameKind, key: String) {
        self.cancel_active_solver();
        self.tiling.solution_anim = None;
        self.memory_last_tick = None;
        self.memory_status = None;
        self.last_meta_delta = None;
        self.show_material_picker = false;
        self.show_settings = false;
        self.pattern_select = false;
        self.ladder_select = false;
        self.blueprint_editor_open = false;

        match game {
            GameKind::Tiling => {
                if key == "full" {
                    self.active_game = GameKind::Tiling;
                    self.on_collection = false;
                    self.on_home = false;
                    self.handle_tiling_select_mode(GameMode::FullBoard);
                } else if let Some(idx) = stage_index_by_key(&key) {
                    self.active_game = GameKind::Tiling;
                    self.on_collection = false;
                    self.on_home = false;
                    self.handle_tiling_select_mode(GameMode::Stage(idx));
                }
            }
            GameKind::Memory => {
                if let Some(diff) = memory_difficulty_from_key(&key) {
                    self.active_game = GameKind::Memory;
                    self.on_collection = false;
                    self.on_home = false;
                    self.memory.play_mode = MemoryPlayMode::Solo;
                    self.handle_memory_select_difficulty(diff);
                }
            }
            GameKind::Sokoban => {
                if SokobanState::from_key(&key).is_some() {
                    self.active_game = GameKind::Sokoban;
                    self.on_collection = false;
                    self.on_home = false;
                    self.handle_soko_select_level(key);
                }
            }
            GameKind::Sudoku => {
                if SudokuState::from_key(&key).is_some() {
                    self.active_game = GameKind::Sudoku;
                    self.on_collection = false;
                    self.on_home = false;
                    self.handle_sudoku_select_level(key);
                }
            }
        }
    }

    pub(super) fn view_collection_book(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

        let total_stamps = self.meta.profile.total_stamps();
        let total_stars = self.meta.profile.total_stars();
        let summary = format_workshop_summary(lang, total_stamps, total_stars);

        let top_bar = container(
            row![
                button(
                    row![
                        themed_icon(UiIcon::Back, 18.0, p.ink_primary),
                        text(I18n::t(lang, I18nKey::BackToHome))
                            .size(ts.toolbar)
                            .color(p.ink_primary),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([8, 14])
                .style(theme::secondary_button_mat(mat))
                .on_press(Message::CloseCollectionBook),
                text(collection_book_title(lang)).size(ts.h2).color(p.ink_primary),
                horizontal_space(),
                container(
                    row![
                        themed_icon(UiIcon::Stamp, 16.0, p.accent_gold),
                        text(summary).size(ts.caption + 1.0).color(p.ink_primary),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([6, 12])
                .style(theme::flat_status_badge_style_mat(mat)),
                self.view_global_controls(false),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding([10, 14])
        .style(theme::toolbar_strip_style_mat(mat));

        let map_total: usize = self.meta.map.regions.iter().map(|r| r.levels.len()).sum();
        let map_stamped: usize = self
            .meta
            .map
            .regions
            .iter()
            .map(|r| self.meta.map.region_stamp_progress(r.id, &self.meta.profile.cleared).0)
            .sum();
        let unlocked_mats = DesktopMaterial::all()
            .iter()
            .filter(|&&m| self.meta.profile.is_desktop_material_unlocked(m))
            .count();
        let collected_totems = all_totem_meta()
            .iter()
            .filter(|m| self.meta.profile.has_stamp(m.unlock_difficulty.key()))
            .count();

        let tabs = [
            (
                CollectionTab::StampMap,
                format!(
                    "{} ({map_stamped}/{map_total})",
                    collection_tab_label(lang, CollectionTab::StampMap)
                ),
            ),
            (
                CollectionTab::Materials,
                format!(
                    "{} ({unlocked_mats}/4)",
                    collection_tab_label(lang, CollectionTab::Materials)
                ),
            ),
            (
                CollectionTab::Totems,
                format!(
                    "{} ({collected_totems}/15)",
                    collection_tab_label(lang, CollectionTab::Totems)
                ),
            ),
        ];

        let mut tab_bar = row![].spacing(10).align_y(Alignment::Center);
        for (tab, label) in tabs {
            let active = self.collection_tab == tab;
            let btn = if active {
                button(text(label).size(ts.caption + 2.0))
                    .padding([9, 18])
                    .style(theme::active_pill_button_mat(mat))
                    .on_press(Message::CollectionSelectTab(tab))
            } else {
                button(text(label).size(ts.caption + 2.0))
                    .padding([9, 18])
                    .style(theme::secondary_button_mat(mat))
                    .on_press(Message::CollectionSelectTab(tab))
            };
            tab_bar = tab_bar.push(btn);
        }

        // Give each tab its own fixed slot so Iced's widget-tree diff sees
        // `Tag::stateless` <-> `Tag::of::<scrollable::State>` on every tab switch
        // and never carries a stale scroll offset across tabs (iced 0.13's
        // `Scrollable::diff` does not reset state on `Id` change alone).
        let empty_slot = || Space::new(Length::Fixed(0.0), Length::Fixed(0.0));
        let tab_content: Element<'_, Message> = match self.collection_tab {
            CollectionTab::StampMap => column![self.view_stamp_map_tab(), empty_slot(), empty_slot()]
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            CollectionTab::Materials => column![empty_slot(), self.view_materials_gallery_tab(), empty_slot()]
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            CollectionTab::Totems => column![empty_slot(), empty_slot(), self.view_totems_gallery_tab()]
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        };

        let page = column![
            top_bar,
            container(tab_bar)
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center),
            tab_content,
        ]
        .spacing(10)
        .padding([10, 16])
        .width(Length::Fill)
        .height(Length::Fill);

        container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::tabletop_page_style_mat(mat))
            .into()
    }

    /// Tab 1: Visual Workshop Stamp Map across all 4 populated `WorldMap::workshop_v05()` regions.
    fn view_stamp_map_tab(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

        let mut regions_col = column![].spacing(14).width(Length::Fill);

        for region in &self.meta.map.regions {
            let (stamped, total) = self
                .meta
                .map
                .region_stamp_progress(region.id, &self.meta.profile.cleared);
            let reg_stars = self.meta.map.region_stars(region.id, &self.meta.profile.stars);
            let max_stars = self.meta.map.region_max_stars(region.id);
            let accessible = self.meta.map.is_region_accessible_in_album(
                region.id,
                &self.meta.profile.cleared,
                &self.meta.profile.stars,
                self.meta.profile.level,
            );
            let unlock_summary = self
                .meta
                .map
                .region_unlock_summary(region.id, lang, &self.meta.profile.stars);

            let stamp_stat = match lang {
                Language::Chinese => format!("{stamped}/{total} 印章"),
                Language::English => format!("{stamped}/{total} Stamps"),
            };
            let star_stat = format!("{reg_stars}/{max_stars}\u{2605}");

            let status_pill: Element<'_, Message> = if accessible {
                let open_label = match lang {
                    Language::Chinese => "已开放",
                    Language::English => "Open",
                };
                container(
                    row![
                        themed_icon(UiIcon::Stamp, 14.0, p.accent_sage),
                        text(open_label).size(ts.caption).color(p.accent_sage),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .padding([4, 12])
                .style(theme::flat_status_badge_style_mat(mat))
                .into()
            } else {
                let goal = unlock_summary.unwrap_or_else(|| match lang {
                    Language::Chinese => "完成前置区域星级后开放".to_string(),
                    Language::English => "Complete earlier region stars to open".to_string(),
                });
                container(text(goal).size(ts.caption).color(p.ink_primary))
                    .padding([4, 12])
                    .style(theme::alert_banner_style_mat(mat))
                    .into()
            };

            let header = row![
                column![
                    text(region.localized_name(lang)).size(ts.h2).color(p.ink_primary),
                    text(region.localized_subtitle(lang))
                        .size(ts.caption)
                        .color(p.ink_secondary),
                ]
                .spacing(2),
                horizontal_space(),
                container(
                    row![
                        themed_icon(UiIcon::Stamp, 14.0, p.accent_gold),
                        text(format!("{stamp_stat}  \u{00B7}  {star_stat}"))
                            .size(ts.caption)
                            .color(p.ink_primary),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([4, 12])
                .style(theme::flat_status_badge_style_mat(mat)),
                status_pill,
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill);

            let mut levels_grid = column![].spacing(8).width(Length::Fill);
            for chunk in region.levels.chunks(4) {
                let mut r = row![].spacing(8).width(Length::Fill);
                for entry in chunk {
                    let key_str = entry.key.as_ref();
                    let is_stamped = self.meta.profile.has_stamp(key_str);
                    let earned_stars = self.meta.profile.stars_for(key_str);
                    let game_tag = short_game_tag(lang, entry.game);

                    let top_line = if is_stamped {
                        row![
                            themed_icon(UiIcon::Stamp, 14.0, p.accent_gold),
                            text(game_tag).size(11).color(p.ink_secondary),
                            horizontal_space(),
                            text(format_stars(earned_stars)).size(12).color(p.accent_gold),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center)
                    } else {
                        let state_text = if accessible {
                            match lang {
                                Language::Chinese => "未盖章",
                                Language::English => "Open",
                            }
                        } else {
                            match lang {
                                Language::Chinese => "待开放",
                                Language::English => "Locked",
                            }
                        };
                        row![
                            text(game_tag).size(11).color(p.ink_secondary),
                            horizontal_space(),
                            text(state_text).size(11).color(if accessible {
                                p.ink_secondary
                            } else {
                                p.btn_disabled_ink
                            }),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center)
                    };

                    let name_color = if accessible { p.ink_primary } else { p.btn_disabled_ink };
                    let card_content = column![
                        top_line,
                        text(entry.localized_name(lang))
                            .size(ts.caption + 1.0)
                            .color(name_color),
                    ]
                    .spacing(4)
                    .width(Length::Fill);

                    let launch_msg = if accessible {
                        Some(Message::CollectionLaunchLevel(entry.game, key_str.to_string()))
                    } else {
                        None
                    };

                    let medallion = if is_stamped {
                        button(card_content)
                            .width(Length::FillPortion(1))
                            .height(Length::Fixed(64.0))
                            .padding([8, 10])
                            .style(theme::active_pill_button_mat(mat))
                            .on_press_maybe(launch_msg)
                    } else {
                        button(card_content)
                            .width(Length::FillPortion(1))
                            .height(Length::Fixed(64.0))
                            .padding([8, 10])
                            .style(theme::card_button_mat(mat))
                            .on_press_maybe(launch_msg)
                    };
                    r = r.push(medallion);
                }
                for _ in chunk.len()..4 {
                    r = r.push(Space::new(Length::FillPortion(1), Length::Shrink));
                }
                levels_grid = levels_grid.push(r);
            }

            let levels_well = container(levels_grid)
                .width(Length::Fill)
                .padding(10)
                .style(theme::recessed_well_style_mat(mat));

            let panel = container(column![header, levels_well].spacing(10).width(Length::Fill))
                .width(Length::Fill)
                .padding([14, 16])
                .style(theme::wooden_card_style_mat(mat));

            regions_col = regions_col.push(panel);
        }

        scrollable(
            container(
                container(regions_col)
                    .max_width(940.0)
                    .width(Length::Fill)
                    .padding([4, 8]),
            )
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center),
        )
        .id(CollectionTab::StampMap.scrollable_id())
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    /// Tab 2: 2×2 Desktop Materials craft gallery with live milestone tracking & 1-click equip.
    fn view_materials_gallery_tab(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);
        let cur_stamps = self.meta.profile.total_stamps();

        let make_card = |m: DesktopMaterial| -> Element<'_, Message> {
            let is_active = self.meta.material == m;
            let unlocked = self.meta.profile.is_desktop_material_unlocked(m);
            let req = m.required_stamps();
            let remaining = req.saturating_sub(cur_stamps);

            let swatch = gallery_material_swatch_bar(theme::material_swatch_colors(m), p.board_frame_edge);
            let desc = material_craft_description(lang, m);

            let milestone_str = if unlocked {
                match lang {
                    Language::Chinese => "已解锁".to_string(),
                    Language::English => "Unlocked".to_string(),
                }
            } else {
                match lang {
                    Language::Chinese => format!("还差 {remaining} 枚印章 ({cur_stamps}/{req})"),
                    Language::English => format!("{remaining} more stamps ({cur_stamps}/{req})"),
                }
            };

            let action_btn: Element<'_, Message> = if is_active {
                let label = match lang {
                    Language::Chinese => "使用中",
                    Language::English => "Active Surface",
                };
                // Non-interactive carved plaque (zero false clickable affordance, P5).
                container(
                    row![
                        themed_icon(UiIcon::Stamp, 16.0, p.accent_gold),
                        text(label).size(ts.body).color(p.ink_primary),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .height(Length::Fixed(48.0))
                .padding([10, 22])
                .align_y(iced::alignment::Vertical::Center)
                .style(theme::flat_status_badge_style_mat(mat))
                .into()
            } else if unlocked {
                let label = match lang {
                    Language::Chinese => "使用此材质",
                    Language::English => "Use Surface",
                };
                button(text(label).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 22])
                    .style(theme::primary_button_mat(mat))
                    .on_press(Message::SelectMaterial(m))
                    .into()
            } else {
                let label = match lang {
                    Language::Chinese => format!("需 {req} 枚印章"),
                    Language::English => format!("Needs {req} Stamps"),
                };
                button(text(label).size(ts.caption + 1.0))
                    .height(Length::Fixed(48.0))
                    .padding([10, 20])
                    .style(theme::secondary_button_mat(mat))
                    .on_press_maybe(None)
                    .into()
            };

            let card = container(
                column![
                    swatch,
                    text(m.display_name(lang)).size(ts.h2).color(p.ink_primary),
                    text(desc).size(ts.caption).color(p.ink_secondary),
                    text(milestone_str)
                        .size(ts.caption)
                        .color(if unlocked { p.accent_sage } else { p.accent_gold }),
                    action_btn,
                ]
                .spacing(9)
                .align_x(Alignment::Center)
                .width(Length::Fill),
            )
            .width(Length::FillPortion(1))
            .padding([16, 18]);

            if is_active {
                card.style(theme::wooden_modal_style_mat(mat)).into()
            } else {
                card.style(theme::wooden_card_style_mat(mat)).into()
            }
        };

        let all = DesktopMaterial::all();
        let grid = column![
            row![make_card(all[0]), make_card(all[1])]
                .spacing(16)
                .width(Length::Fill),
            row![make_card(all[2]), make_card(all[3])]
                .spacing(16)
                .width(Length::Fill),
        ]
        .spacing(16)
        .max_width(860.0)
        .width(Length::Fill);

        scrollable(
            container(grid)
                .width(Length::Fill)
                .padding([8, 12])
                .align_x(iced::alignment::Horizontal::Center),
        )
        .id(CollectionTab::Materials.scrollable_id())
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    /// Tab 3: 5×3 cabinet grid of all 15 carved wooden nature totems (ZERO blank placeholders).
    fn view_totems_gallery_tab(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

        let metas = all_totem_meta();
        let collected = metas
            .iter()
            .filter(|m| self.meta.profile.has_stamp(m.unlock_difficulty.key()))
            .count();

        let banner_str = match lang {
            Language::Chinese => format!("已收录 {collected}/15 枚木刻图腾 · 盖章记忆翻牌对应难度即可点亮收藏徽章"),
            Language::English => {
                format!("{collected}/15 Carved Wood Totems collected · Stamp Memory Match tiers to collect")
            }
        };

        let mut grid = column![].spacing(10).width(Length::Fill);
        for chunk in metas.chunks(5) {
            let mut r = row![].spacing(10).width(Length::Fill);
            for meta in chunk {
                let is_collected = self.meta.profile.has_stamp(meta.unlock_difficulty.key());
                let badge: Element<'_, Message> = if is_collected {
                    let lbl = match lang {
                        Language::Chinese => "已收录",
                        Language::English => "Collected",
                    };
                    container(
                        row![
                            themed_icon(UiIcon::Stamp, 13.0, p.accent_gold),
                            text(lbl).size(12).color(p.ink_primary),
                        ]
                        .spacing(4)
                        .align_y(Alignment::Center),
                    )
                    .padding([3, 10])
                    .style(theme::flat_status_badge_style_mat(mat))
                    .into()
                } else {
                    let diff_lbl = localized_memory_diff_short(lang, meta.unlock_difficulty);
                    container(text(diff_lbl).size(11).color(p.ink_secondary))
                        .padding([3, 8])
                        .style(theme::flat_status_badge_style_mat(mat))
                        .into()
                };

                let card = container(
                    column![
                        memory_totem_svg(meta.id, 48.0, None),
                        text(meta.localized_name(lang))
                            .size(ts.caption + 2.0)
                            .color(p.ink_primary),
                        text(meta.localized_note(lang)).size(11).color(p.ink_secondary),
                        badge,
                    ]
                    .spacing(5)
                    .align_x(Alignment::Center)
                    .width(Length::Fill),
                )
                .width(Length::FillPortion(1))
                .height(Length::Fixed(172.0))
                .padding([10, 8])
                .style(theme::wooden_card_style_mat(mat));

                r = r.push(card);
            }
            for _ in chunk.len()..5 {
                r = r.push(Space::new(Length::FillPortion(1), Length::Shrink));
            }
            grid = grid.push(r);
        }

        let cabinet = container(grid)
            .max_width(940.0)
            .width(Length::Fill)
            .padding(12)
            .style(theme::recessed_well_style_mat(mat));

        let body = column![text(banner_str).size(ts.caption + 1.0).color(p.ink_secondary), cabinet,]
            .spacing(10)
            .align_x(Alignment::Center)
            .width(Length::Fill);

        scrollable(
            container(body)
                .width(Length::Fill)
                .padding([4, 8])
                .align_x(iced::alignment::Horizontal::Center),
        )
        .id(CollectionTab::Totems.scrollable_id())
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

/// Map a persisted Memory difficulty key back to `MemoryDifficulty`.
fn memory_difficulty_from_key(key: &str) -> Option<MemoryDifficulty> {
    match key {
        "memory_beginner" => Some(MemoryDifficulty::Beginner),
        "memory_easy" => Some(MemoryDifficulty::Easy),
        "memory_medium" => Some(MemoryDifficulty::Medium),
        "memory_hard" => Some(MemoryDifficulty::Hard),
        _ => None,
    }
}

/// Localized Collection Book screen title (zero tofu glyphs).
pub(super) fn collection_book_title(lang: &Language) -> &'static str {
    match lang {
        Language::Chinese => "工坊收藏册",
        Language::English => "Workshop Collection Book",
    }
}

/// Localized tab title for `CollectionTab` (zero tofu glyphs).
pub(super) fn collection_tab_label(lang: &Language, tab: CollectionTab) -> &'static str {
    match (lang, tab) {
        (Language::Chinese, CollectionTab::StampMap) => "印章地图",
        (Language::English, CollectionTab::StampMap) => "Stamp Map",
        (Language::Chinese, CollectionTab::Materials) => "桌面材质",
        (Language::English, CollectionTab::Materials) => "Materials",
        (Language::Chinese, CollectionTab::Totems) => "木刻图腾",
        (Language::English, CollectionTab::Totems) => "Wood Totems",
    }
}

/// Short localized game tag rendered inside Stamp Map medallions.
pub(super) fn short_game_tag(lang: &Language, kind: GameKind) -> &'static str {
    match (lang, kind) {
        (Language::Chinese, GameKind::Tiling) => "拼图",
        (Language::English, GameKind::Tiling) => "Tiling",
        (Language::Chinese, GameKind::Memory) => "翻牌",
        (Language::English, GameKind::Memory) => "Memory",
        (Language::Chinese, GameKind::Sokoban) => "推箱",
        (Language::English, GameKind::Sokoban) => "Sokoban",
        (Language::Chinese, GameKind::Sudoku) => "数独",
        (Language::English, GameKind::Sudoku) => "Sudoku",
    }
}

/// Localized craft description for each `DesktopMaterial` on the Materials tab.
pub(super) fn material_craft_description(lang: &Language, mat: DesktopMaterial) -> &'static str {
    match (lang, mat) {
        (Language::Chinese, DesktopMaterial::SunlitBirch) => "晨光洒满的白桦手作案台，柔和护眼",
        (Language::English, DesktopMaterial::SunlitBirch) => "Warm pale birch lit by soft morning sun",
        (Language::Chinese, DesktopMaterial::WarmWalnut) => "沉静温润的深胡桃木，适合夜间专注思考",
        (Language::English, DesktopMaterial::WarmWalnut) => "Deep oiled walnut crafted for calm evening play",
        (Language::Chinese, DesktopMaterial::SageFelt) => "苔绿亚麻毛毡铺面，木块落桌静谧柔和",
        (Language::English, DesktopMaterial::SageFelt) => "Botanical sage linen felt for quiet play",
        (Language::Chinese, DesktopMaterial::HoneyCedar) => "琥珀色蜂蜜雪松木纹，典藏工坊暖光质感",
        (Language::English, DesktopMaterial::HoneyCedar) => "Golden honey-cedar grain with heirloom warmth",
    }
}

fn localized_memory_diff_short(lang: &Language, diff: MemoryDifficulty) -> String {
    let key = match diff {
        MemoryDifficulty::Beginner => MemoryI18nKey::Beginner,
        MemoryDifficulty::Easy => MemoryI18nKey::Easy,
        MemoryDifficulty::Medium => MemoryI18nKey::Medium,
        MemoryDifficulty::Hard => MemoryI18nKey::Hard,
    };
    MemoryI18n::t(lang, key).to_string()
}

#[cfg(test)]
mod tests {
    use super::super::tests::{fresh_app, fresh_app_with_dir, TempTestDir};
    use super::super::SokoShellPhase;
    use super::*;
    use crate::games::memory::MemoryPhase;
    use crate::games::sudoku::SudokuPhase;
    use crate::games::tiling::GamePhase;
    use crate::meta::MetaState;

    #[test]
    fn collection_book_tabs_render_across_all_materials_and_languages() {
        let mut app = fresh_app();
        app.on_home = true;
        let _ = app.update(Message::OpenCollectionBook);
        assert!(app.on_collection);
        assert!(!app.on_home);
        assert_eq!(app.collection_tab, CollectionTab::StampMap);

        // Seed some stamps across all 4 games so both stamped and unstamped paths render.
        app.meta.profile.cleared.insert("ladder_Level1".into());
        app.meta.profile.stars.insert("ladder_Level1".into(), 3);
        app.meta.profile.cleared.insert("memory_beginner".into());
        app.meta.profile.stars.insert("memory_beginner".into(), 3);
        app.meta.profile.cleared.insert("sokoban_intro_1".into());
        app.meta.profile.stars.insert("sokoban_intro_1".into(), 3);
        app.meta.profile.cleared.insert("sudoku_4x4_1".into());
        app.meta.profile.stars.insert("sudoku_4x4_1".into(), 3);

        for tab in [CollectionTab::StampMap, CollectionTab::Materials, CollectionTab::Totems] {
            let _ = app.update(Message::CollectionSelectTab(tab));
            assert_eq!(app.collection_tab, tab);
            for mat in DesktopMaterial::all() {
                app.meta.material = mat;
                app.meta.theme = mat.theme_mode();
                for lang in [Language::Chinese, Language::English] {
                    app.meta.language = lang;
                    drop(app.view());
                }
            }
        }

        let _ = app.update(Message::CloseCollectionBook);
        assert!(!app.on_collection);
        assert!(app.on_home);
    }

    #[test]
    fn stamp_map_launches_all_56_world_map_levels_cleanly() {
        let mut app = fresh_app();
        let regions = app.meta.map.regions.clone();
        assert_eq!(regions.len(), 4);

        let mut total_launched = 0usize;
        for region in regions {
            assert!(!region.levels.is_empty(), "zero empty regions in workshop_v05");
            for entry in region.levels {
                let _ = app.update(Message::OpenCollectionBook);
                assert!(app.on_collection);

                let key = entry.key.to_string();
                let _ = app.update(Message::CollectionLaunchLevel(entry.game, key.clone()));
                assert!(!app.on_collection, "launching {key} must exit Collection Book");
                assert!(!app.on_home, "launching {key} must leave Home");
                assert_eq!(app.active_game, entry.game);

                match entry.game {
                    GameKind::Tiling => {
                        assert_eq!(app.tiling.phase, GamePhase::Playing, "Tiling {key} playing");
                    }
                    GameKind::Memory => {
                        assert!(
                            matches!(app.memory.phase, MemoryPhase::Preview | MemoryPhase::Playing),
                            "Memory {key} playing"
                        );
                        assert_eq!(app.memory.difficulty.key(), key);
                    }
                    GameKind::Sokoban => {
                        assert_eq!(app.soko_phase, SokoShellPhase::InGame);
                        assert_eq!(app.sokoban.level_key(), key);
                    }
                    GameKind::Sudoku => {
                        assert_eq!(app.sudoku_phase, SudokuPhase::Playing);
                        assert_eq!(app.sudoku.level_key(), key);
                    }
                }
                total_launched += 1;
            }
        }
        assert_eq!(total_launched, 56);
    }

    #[test]
    fn collection_materials_tab_equips_and_persists_unlocked_material() {
        let dir = TempTestDir::new("collection-materials");
        let mut app = fresh_app_with_dir(Some(dir.path()));
        app.meta = MetaState::with_data_dir_and_cjk(Some(dir.path()), true);

        let _ = app.update(Message::OpenCollectionBook);
        let _ = app.update(Message::CollectionSelectTab(CollectionTab::Materials));

        // Locked SageFelt is refused.
        let _ = app.update(Message::SelectMaterial(DesktopMaterial::SageFelt));
        assert_eq!(app.meta.material, DesktopMaterial::SunlitBirch);

        // Unlock HoneyCedar and equip -> persists to settings.json.
        app.meta
            .profile
            .unlocked_materials
            .push(DesktopMaterial::HoneyCedar.id().to_string());
        let _ = app.update(Message::SelectMaterial(DesktopMaterial::HoneyCedar));
        assert_eq!(app.meta.material, DesktopMaterial::HoneyCedar);

        let reloaded = MetaState::with_data_dir_and_cjk(Some(dir.path()), true);
        // Reload keeps HoneyCedar only when profile also persisted the unlock.
        app.meta.profile.save(Some(&dir.path()));
        let reloaded_after_profile = MetaState::with_data_dir_and_cjk(Some(dir.path()), true);
        assert_eq!(reloaded_after_profile.material, DesktopMaterial::HoneyCedar);
        let _ = reloaded;
    }

    #[test]
    fn collection_totems_tab_tracks_all_15_totems_by_memory_stamps() {
        let mut app = fresh_app();
        let metas = all_totem_meta();
        assert_eq!(metas.len(), 15);

        let count_collected = |a: &PuzzleApp| -> usize {
            metas
                .iter()
                .filter(|m| a.meta.profile.has_stamp(m.unlock_difficulty.key()))
                .count()
        };
        assert_eq!(count_collected(&app), 0);

        app.meta.profile.cleared.insert(MemoryDifficulty::Beginner.key().into());
        assert_eq!(count_collected(&app), 6);

        app.meta.profile.cleared.insert(MemoryDifficulty::Easy.key().into());
        assert_eq!(count_collected(&app), 8);

        app.meta.profile.cleared.insert(MemoryDifficulty::Medium.key().into());
        assert_eq!(count_collected(&app), 12);

        app.meta.profile.cleared.insert(MemoryDifficulty::Hard.key().into());
        assert_eq!(count_collected(&app), 15);
    }

    #[test]
    fn collection_tabs_use_distinct_scrollable_ids_and_render_cleanly() {
        use std::collections::HashSet;

        let stamp_id = CollectionTab::StampMap.scrollable_id();
        let materials_id = CollectionTab::Materials.scrollable_id();
        let totems_id = CollectionTab::Totems.scrollable_id();

        // Pairwise distinctness and stability across repeated lookups.
        assert_ne!(stamp_id, materials_id);
        assert_ne!(stamp_id, totems_id);
        assert_ne!(materials_id, totems_id);
        assert_eq!(stamp_id, CollectionTab::StampMap.scrollable_id());
        assert_eq!(materials_id, CollectionTab::Materials.scrollable_id());
        assert_eq!(totems_id, CollectionTab::Totems.scrollable_id());

        let unique_ids: HashSet<scrollable::Id> = [stamp_id, materials_id, totems_id].into_iter().collect();
        assert_eq!(unique_ids.len(), 3);

        // Switching across all tab pairs renders every tab's scrollable view cleanly without panicking.
        let mut app = fresh_app();
        let _ = app.update(Message::OpenCollectionBook);
        assert!(app.on_collection);

        for tab in [
            CollectionTab::StampMap,
            CollectionTab::Totems,
            CollectionTab::Materials,
            CollectionTab::StampMap,
            CollectionTab::Materials,
            CollectionTab::Totems,
        ] {
            let _ = app.update(Message::CollectionSelectTab(tab));
            assert_eq!(app.collection_tab, tab);
            drop(app.view());
        }
    }
}
