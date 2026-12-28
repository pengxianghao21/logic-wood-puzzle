// Sokoban views (5-tab 54-level chaptered & custom-pack selector, centered full-viewport diorama),
// movement/Foley/hint handlers, Par Efficiency Stamp badge, and Victory Stamp Ceremony.

use std::path::Path;
use std::time::Instant;

use iced::widget::{button, canvas, column, container, horizontal_space, row, scrollable, stack, text, Canvas, Space};
use iced::{Alignment, Element, Length};

use crate::core::{
    hint_cost, resolve_hint, star_from_hint_max, CompletionReport, HintLevel, HintProvider, HintResult, Language,
    ProgressionSink,
};
use crate::games::sokoban::i18n::I18n as SokoI18n;
use crate::games::sokoban::i18n::I18nKey as SokoI18nKey;
use crate::games::sokoban::level::{Difficulty as SokoDifficulty, Direction};
use crate::games::sokoban::pack::{bundled_bonus_pack, discover_packs_in_dir, LevelPack};
use crate::games::sokoban::state::{MoveOutcome, SokobanPhase};
use crate::games::sokoban::{self, SokobanHintProvider, SokobanState};
use crate::games::tiling::{I18n, I18nKey};
use crate::sound::{self, SoundEffect};

use super::svg_assets::{themed_icon, UiIcon};
use super::{format_stars, theme, type_scale, Message, PuzzleApp, SokoShellPhase};

/// Active tab on the Sokoban v0.4 5-tab level selector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SokoSelectTab {
    Chapter(SokoDifficulty),
    CustomPacks,
}

/// Reload playable Sokoban level packs.
///
/// Always includes the embedded Workshop Bonus pack at index 0; if `data_dir` is
/// `Some(dir)`, scans `dir.join("packs")` for `.xsb`/`.txt`/`.json` packs and returns
/// any per-file validation errors separately without touching real user directories
/// when `data_dir` is `None`.
pub fn reload_soko_packs(data_dir: Option<&Path>) -> (Vec<LevelPack>, Vec<String>) {
    let mut packs = vec![bundled_bonus_pack()];
    let mut errors = Vec::new();
    if let Some(dir) = data_dir {
        let packs_dir = dir.join("packs");
        for result in discover_packs_in_dir(&packs_dir) {
            match result {
                Ok(pack) => packs.push(pack),
                Err(err) => errors.push(err.to_string()),
            }
        }
    }
    (packs, errors)
}

impl PuzzleApp {
    pub(super) fn handle_soko_select_tab(&mut self, tab: SokoSelectTab) {
        self.soko_select_tab = tab;
    }

    pub(super) fn handle_soko_select_level(&mut self, key: String) {
        if let Some(state) = SokobanState::from_key(&key) {
            self.soko_select_tab = SokoSelectTab::Chapter(state.level.difficulty);
            self.sokoban = state;
            self.soko_active_pack = None;
            self.soko_phase = SokoShellPhase::InGame;
            self.soko_start_time = Some(Instant::now());
            self.last_meta_delta = None;
        }
    }

    pub(super) fn handle_soko_select_pack_level(&mut self, pack_idx: usize, level_idx: usize) {
        let Some(level) = self
            .soko_packs
            .get(pack_idx)
            .and_then(|pack| pack.levels.get(level_idx))
            .cloned()
        else {
            return;
        };
        self.soko_select_tab = SokoSelectTab::CustomPacks;
        self.sokoban = SokobanState::from_level(level);
        self.soko_active_pack = Some((pack_idx, level_idx));
        self.soko_phase = SokoShellPhase::InGame;
        self.soko_start_time = Some(Instant::now());
        self.last_meta_delta = None;
    }

    pub(super) fn handle_soko_refresh_packs(&mut self) {
        let (packs, errors) = reload_soko_packs(self.meta.data_dir.as_deref());
        self.soko_packs = packs;
        self.soko_pack_errors = errors;
        if let Some((p_idx, l_idx)) = self.soko_active_pack {
            let still_valid = self.soko_packs.get(p_idx).is_some_and(|pack| l_idx < pack.levels.len());
            if !still_valid {
                self.soko_active_pack = None;
            }
        }
    }

    pub(super) fn handle_soko_next_level(&mut self) {
        if let Some((pack_idx, lvl_idx)) = self.soko_active_pack {
            if self
                .soko_packs
                .get(pack_idx)
                .is_some_and(|pack| lvl_idx + 1 < pack.levels.len())
            {
                self.handle_soko_select_pack_level(pack_idx, lvl_idx + 1);
            }
            return;
        }
        if let Some(next_key) = next_soko_level_key(self.sokoban.level_key()) {
            self.handle_soko_select_level(next_key);
        }
    }

    fn has_soko_next_level(&self) -> bool {
        if let Some((pack_idx, lvl_idx)) = self.soko_active_pack {
            self.soko_packs
                .get(pack_idx)
                .is_some_and(|pack| lvl_idx + 1 < pack.levels.len())
        } else {
            next_soko_level_key(self.sokoban.level_key()).is_some()
        }
    }

    fn current_soko_level_title(&self) -> String {
        let lang = &self.meta.language;
        if let Some((pack_idx, lvl_idx)) = self.soko_active_pack {
            if let Some(pack) = self.soko_packs.get(pack_idx) {
                let pack_label = if pack_idx == 0 && pack.source_path.is_none() {
                    match lang {
                        Language::Chinese => "工坊附赠",
                        Language::English => "Bonus",
                    }
                } else {
                    pack.name.as_str()
                };
                return format!("{pack_label} {}/{}", lvl_idx + 1, pack.levels.len());
            }
        }
        format_soko_level_title(lang, self.sokoban.level_key())
    }

    pub(super) fn handle_soko_move(&mut self, dir: Direction) {
        let outcome = self.sokoban.move_player(dir);
        match outcome {
            MoveOutcome::Moved | MoveOutcome::Pushed if self.meta.sound_enabled => {
                sound::play(SoundEffect::Step);
            }
            MoveOutcome::Blocked if self.meta.sound_enabled => {
                sound::play(SoundEffect::Error);
            }
            MoveOutcome::Won => {
                self.complete_sokoban_level();
            }
            _ => {}
        }
    }

    pub(super) fn handle_soko_line_move(&mut self, dir: Direction, steps: usize) {
        let start_player = self.sokoban.player;
        let mut moved_any = false;
        let mut won = false;
        for _ in 0..steps {
            match self.sokoban.move_player(dir) {
                MoveOutcome::Moved | MoveOutcome::Pushed => {
                    moved_any = true;
                }
                MoveOutcome::Won => {
                    moved_any = true;
                    won = true;
                    break;
                }
                MoveOutcome::Blocked => break,
            }
        }
        if moved_any {
            // Interpolate smoothly across the full walked segment (P4).
            if let Some(ref mut anim) = self.sokoban.slide_anim {
                anim.player_from = start_player;
                anim.progress = 0.0;
            }
            if won {
                self.complete_sokoban_level();
            } else if self.meta.sound_enabled {
                sound::play(SoundEffect::Step);
            }
        }
    }

    pub(super) fn tick_sokoban(&mut self) {
        if !self.on_home
            && !self.on_collection
            && self.active_game == crate::core::GameKind::Sokoban
            && self.soko_phase == SokoShellPhase::InGame
        {
            self.sokoban.tick_slide(1.0 / 60.0);
        }
    }

    pub(super) fn handle_soko_undo(&mut self) {
        self.sokoban.undo();
    }

    pub(super) fn handle_soko_redo(&mut self) {
        let was_won = self.sokoban.phase == SokobanPhase::Won;
        self.sokoban.redo();
        if !was_won && self.sokoban.phase == SokobanPhase::Won {
            self.complete_sokoban_level();
        }
    }

    pub(super) fn handle_soko_reset(&mut self) {
        self.sokoban.reset();
        self.soko_start_time = Some(Instant::now());
        self.last_meta_delta = None;
    }

    /// Execute a free progressive Sokoban hint (L1 -> L2 -> L3).
    /// Zero coin deduction; `Tier::Master` disables L3 (no-spoiler mode).
    pub(super) fn handle_soko_hint(&mut self) {
        if self.sokoban.phase == SokobanPhase::Won || self.sokoban.hint_level >= 3 {
            return;
        }
        let lang = self.meta.language;
        let requested = match self.sokoban.hint_level + 1 {
            1 => HintLevel::L1,
            2 => HintLevel::L2,
            _ => HintLevel::L3,
        };
        let Some(resolved) = resolve_hint(requested, self.meta.tier, self.meta.profile.coins) else {
            self.sokoban.status_message = Some(I18n::t(&lang, I18nKey::HintDisabled).to_string());
            return;
        };

        let provider = SokobanHintProvider::new();
        match resolved {
            HintLevel::L1 => match provider.key_decision_points(&self.sokoban) {
                HintResult::Ok(boxes) => {
                    let Some(&target_box) = boxes.first() else {
                        self.sokoban.clear_active_hint();
                        self.sokoban.status_message = Some(SokoI18n::t(&lang, SokoI18nKey::HintDeadEnd).to_string());
                        return;
                    };
                    let charged = self.meta.charge_hint(resolved, self.meta.tier);
                    debug_assert_eq!(charged, Some(resolved), "resolve_hint and charge_hint disagreed");
                    self.sokoban.hint_count = self.sokoban.hint_count.saturating_add(1);
                    self.sokoban.record_hint_used(HintLevel::L1);
                    self.sokoban.hint_box = Some(target_box);
                    self.sokoban.hint_dir = None;
                    self.sokoban.hint_level = 1;
                    self.sokoban.status_message = Some(SokoI18n::t(&lang, SokoI18nKey::HintL1).to_string());
                }
                HintResult::DeadEnd => {
                    self.sokoban.clear_active_hint();
                    self.sokoban.status_message = Some(SokoI18n::t(&lang, SokoI18nKey::HintDeadEnd).to_string());
                }
            },
            HintLevel::L2 => match provider.direction_hint(&self.sokoban) {
                HintResult::Ok((target_box, push_dir)) => {
                    let charged = self.meta.charge_hint(resolved, self.meta.tier);
                    debug_assert_eq!(charged, Some(resolved), "resolve_hint and charge_hint disagreed");
                    self.sokoban.hint_count = self.sokoban.hint_count.saturating_add(1);
                    self.sokoban.record_hint_used(HintLevel::L2);
                    self.sokoban.hint_box = Some(target_box);
                    self.sokoban.hint_dir = Some(push_dir);
                    self.sokoban.hint_level = 2;
                    self.sokoban.status_message = Some(format!(
                        "{} ({})",
                        SokoI18n::t(&lang, SokoI18nKey::HintL2),
                        SokoI18n::direction(&lang, push_dir),
                    ));
                }
                HintResult::DeadEnd => {
                    self.sokoban.clear_active_hint();
                    self.sokoban.status_message = Some(SokoI18n::t(&lang, SokoI18nKey::HintDeadEnd).to_string());
                }
            },
            HintLevel::L3 => match provider.exact_hint(&self.sokoban) {
                HintResult::Ok(next_move) => {
                    let target_box = self
                        .sokoban
                        .hint_box
                        .or_else(|| match provider.l1_nudge(&self.sokoban) {
                            HintResult::Ok(boxes) => boxes.first().copied(),
                            HintResult::DeadEnd => None,
                        });
                    let charged = self.meta.charge_hint(resolved, self.meta.tier);
                    debug_assert_eq!(charged, Some(resolved), "resolve_hint and charge_hint disagreed");
                    self.sokoban.hint_count = self.sokoban.hint_count.saturating_add(1);
                    self.sokoban.record_hint_used(HintLevel::L3);
                    self.sokoban.hint_box = target_box;
                    self.sokoban.hint_dir = Some(next_move);
                    self.sokoban.hint_level = 3;
                    self.sokoban.status_message = Some(format!(
                        "{} ({})",
                        SokoI18n::t(&lang, SokoI18nKey::HintL3),
                        SokoI18n::direction(&lang, next_move),
                    ));
                }
                HintResult::DeadEnd => {
                    self.sokoban.clear_active_hint();
                    self.sokoban.status_message = Some(SokoI18n::t(&lang, SokoI18nKey::HintDeadEnd).to_string());
                }
            },
            HintLevel::L4 => {}
        }
    }

    /// Execute one free L4 auto-solve step along the shortest winning path
    /// (disabled on `Tier::Master`).
    pub(super) fn handle_soko_auto_step(&mut self) {
        if self.sokoban.phase == SokobanPhase::Won {
            return;
        }
        let lang = self.meta.language;
        if resolve_hint(HintLevel::L4, self.meta.tier, self.meta.profile.coins).is_none() {
            self.sokoban.status_message = Some(I18n::t(&lang, I18nKey::HintDisabled).to_string());
            return;
        }
        let provider = SokobanHintProvider::new();
        match provider.full_solution(&self.sokoban) {
            HintResult::Ok(moves) => {
                let Some(&first_dir) = moves.first() else {
                    return;
                };
                let charged = self.meta.charge_hint(HintLevel::L4, self.meta.tier);
                debug_assert_eq!(charged, Some(HintLevel::L4), "resolve_hint and charge_hint disagreed");
                self.sokoban.record_hint_used(HintLevel::L4);
                self.handle_soko_move(first_dir);
            }
            HintResult::DeadEnd => {
                self.sokoban.clear_active_hint();
                self.sokoban.status_message = Some(SokoI18n::t(&lang, SokoI18nKey::HintDeadEnd).to_string());
            }
        }
    }

    pub(super) fn handle_soko_back_to_levels(&mut self) {
        self.soko_phase = SokoShellPhase::LevelSelection;
        self.last_meta_delta = None;
    }

    /// Record a Sokoban completion into both `best_steps` (excluding L4 auto-solve)
    /// and `MetaState::complete_level`, capturing `MetaDelta` for the victory ceremony.
    fn complete_sokoban_level(&mut self) {
        let elapsed_secs = self
            .soko_start_time
            .map(|start| start.elapsed().as_secs_f64())
            .unwrap_or(0.0);
        let key = self.sokoban.level_key().to_string();
        if self.sokoban.max_hint_used != Some(HintLevel::L4) {
            self.meta.record_steps(&key, self.sokoban.steps);
        }
        let report = CompletionReport {
            level_key: key,
            elapsed_secs,
            hint_count: self.sokoban.hint_count,
            hint_max: self.sokoban.max_hint_used,
            tier: self.meta.tier,
        };
        let delta = self.meta.complete_level(report);
        self.last_meta_delta = Some(delta);
        if self.meta.sound_enabled {
            sound::play(SoundEffect::Win);
        }
    }

    pub(super) fn view_sokoban_level_select(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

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
                .on_press(Message::BackToHome),
                text(SokoI18n::t(lang, SokoI18nKey::Title))
                    .size(ts.h2)
                    .color(p.ink_primary),
                horizontal_space(),
                self.view_global_controls(false),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding([10, 16])
        .style(theme::toolbar_strip_style_mat(mat));

        // 5-Tab Bar: 4 built-in chapters with stamp progress + Custom Packs tab.
        let mut tab_row = row![].spacing(8).align_y(Alignment::Center);
        for diff in SokoDifficulty::all() {
            let ch_levels = diff.levels_in();
            let ch_stamped = ch_levels.iter().filter(|l| self.meta.profile.has_stamp(&l.key)).count();
            let active = self.soko_select_tab == SokoSelectTab::Chapter(diff);
            let label = format!(
                "{} ({ch_stamped}/{})",
                localized_soko_difficulty(lang, diff),
                ch_levels.len()
            );
            let btn = if active {
                button(text(label).size(ts.caption + 1.0))
                    .padding([8, 14])
                    .style(theme::active_pill_button_mat(mat))
                    .on_press(Message::SokoSelectTab(SokoSelectTab::Chapter(diff)))
            } else {
                button(text(label).size(ts.caption + 1.0))
                    .padding([8, 14])
                    .style(theme::secondary_button_mat(mat))
                    .on_press(Message::SokoSelectTab(SokoSelectTab::Chapter(diff)))
            };
            tab_row = tab_row.push(btn);
        }

        let pack_level_count: usize = self.soko_packs.iter().map(|pk| pk.levels.len()).sum();
        let packs_tab_label = format!("{} ({pack_level_count})", SokoI18n::t(lang, SokoI18nKey::CustomPacks));
        let packs_active = self.soko_select_tab == SokoSelectTab::CustomPacks;
        let packs_tab_btn = if packs_active {
            button(text(packs_tab_label).size(ts.caption + 1.0))
                .padding([8, 14])
                .style(theme::active_pill_button_mat(mat))
                .on_press(Message::SokoSelectTab(SokoSelectTab::CustomPacks))
        } else {
            button(text(packs_tab_label).size(ts.caption + 1.0))
                .padding([8, 14])
                .style(theme::secondary_button_mat(mat))
                .on_press(Message::SokoSelectTab(SokoSelectTab::CustomPacks))
        };
        tab_row = tab_row.push(packs_tab_btn);

        let tab_body: Element<'_, Message> = match self.soko_select_tab {
            SokoSelectTab::Chapter(diff) => {
                let levels = diff.levels_in();
                let chapter_total = levels.len();
                let tier_name = localized_soko_difficulty(lang, diff);
                let mut grid = column![].spacing(12).align_x(Alignment::Center);

                for (chunk_idx, chunk) in levels.chunks(3).enumerate() {
                    let mut row_w = row![].spacing(12).width(Length::Fill);
                    for (offset, level) in chunk.iter().enumerate() {
                        let idx = chunk_idx * 3 + offset + 1;
                        let title = format!("{tier_name} {idx}/{chapter_total}");
                        let par_opt = level.par();
                        let best_opt = self.meta.best_steps(&level.key);
                        let stamped = self.meta.profile.has_stamp(&level.key);
                        let stars = self.meta.profile.stars.get(&level.key).copied();
                        let met_par = matches!((par_opt, best_opt), (Some(par), Some(best)) if best <= par);

                        let par_str = par_opt
                            .map(|par| format!("{}: {par}", SokoI18n::t(lang, SokoI18nKey::Par)))
                            .unwrap_or_default();
                        let best_str = best_opt
                            .map(|b| format!(" \u{00B7} {}: {b}", SokoI18n::t(lang, SokoI18nKey::Best)))
                            .unwrap_or_default();
                        let detail = format!("{par_str}{best_str}");

                        let mut top_line = row![].spacing(6).align_y(Alignment::Center);
                        if stamped {
                            top_line = top_line.push(themed_icon(
                                UiIcon::Stamp,
                                15.0,
                                if met_par { p.accent_sage } else { p.accent_gold },
                            ));
                        }
                        top_line = top_line
                            .push(text(title).size(ts.body).color(p.ink_primary))
                            .push(horizontal_space());
                        if let Some(s) = stars {
                            top_line = top_line.push(text(format_stars(s)).size(ts.caption + 1.0).color(p.accent_gold));
                        }

                        let card = button(
                            column![
                                top_line,
                                text(detail).size(ts.caption).color(if met_par {
                                    p.accent_sage
                                } else {
                                    p.ink_secondary
                                }),
                            ]
                            .spacing(5)
                            .width(Length::Fill),
                        )
                        .width(Length::FillPortion(1))
                        .height(Length::Fixed(74.0))
                        .padding([10, 14])
                        .style(theme::card_button_mat(mat))
                        .on_press(Message::SokoSelectLevel(level.key.clone()));

                        row_w = row_w.push(card);
                    }
                    for _ in chunk.len()..3 {
                        row_w = row_w.push(Space::new(Length::FillPortion(1), Length::Shrink));
                    }
                    grid = grid.push(row_w);
                }

                container(grid)
                    .max_width(880.0)
                    .width(Length::Fill)
                    .padding(16)
                    .style(theme::recessed_well_style_mat(mat))
                    .into()
            }
            SokoSelectTab::CustomPacks => {
                let (folder_line, format_line) = format_soko_pack_hint_lines(lang, self.meta.data_dir.as_deref());

                let refresh_bar = row![
                    button(text(SokoI18n::t(lang, SokoI18nKey::RefreshPacks)).size(ts.caption + 1.0))
                        .padding([7, 16])
                        .style(theme::secondary_button_mat(mat))
                        .on_press(Message::SokoRefreshPacks),
                    column![
                        text(folder_line).size(ts.caption).color(p.ink_secondary),
                        text(format_line).size(ts.caption).color(p.ink_secondary),
                    ]
                    .spacing(2),
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .width(Length::Fill);

                let mut packs_col = column![refresh_bar].spacing(14).width(Length::Fill);

                for err in &self.soko_pack_errors {
                    let banner = container(
                        text(format!("{}: {err}", SokoI18n::t(lang, SokoI18nKey::PackError)))
                            .size(ts.caption)
                            .color(p.ink_primary),
                    )
                    .width(Length::Fill)
                    .padding([8, 14])
                    .style(theme::alert_banner_style_mat(mat));
                    packs_col = packs_col.push(banner);
                }

                for (pack_idx, pack) in self.soko_packs.iter().enumerate() {
                    let pack_heading = if pack_idx == 0 && pack.source_path.is_none() {
                        format!(
                            "{} ({} {})",
                            SokoI18n::t(lang, SokoI18nKey::BonusPack),
                            pack.levels.len(),
                            I18n::t(lang, I18nKey::Levels)
                        )
                    } else {
                        format!(
                            "{} ({} {})",
                            pack.name,
                            pack.levels.len(),
                            I18n::t(lang, I18nKey::Levels)
                        )
                    };

                    let mut pack_grid = column![text(pack_heading).size(ts.h2).color(p.ink_primary)].spacing(10);

                    for (chunk_idx, chunk) in pack.levels.chunks(2).enumerate() {
                        let mut r = row![].spacing(12).width(Length::Fill);
                        for (offset, level) in chunk.iter().enumerate() {
                            let lvl_idx = chunk_idx * 2 + offset;
                            let par_opt = level.par();
                            let best_opt = self.meta.best_steps(&level.key);
                            let stamped = self.meta.profile.has_stamp(&level.key);
                            let stars = self.meta.profile.stars.get(&level.key).copied();
                            let met_par = matches!((par_opt, best_opt), (Some(par), Some(best)) if best <= par);

                            let title = format!("{}/{} \u{00B7} {}", lvl_idx + 1, pack.levels.len(), level.name);
                            let par_str = par_opt
                                .map(|par| format!("{}: {par}", SokoI18n::t(lang, SokoI18nKey::Par)))
                                .unwrap_or_default();
                            let best_str = best_opt
                                .map(|b| format!(" \u{00B7} {}: {b}", SokoI18n::t(lang, SokoI18nKey::Best)))
                                .unwrap_or_default();

                            let mut top_line = row![].spacing(6).align_y(Alignment::Center);
                            if stamped {
                                top_line = top_line.push(themed_icon(
                                    UiIcon::Stamp,
                                    15.0,
                                    if met_par { p.accent_sage } else { p.accent_gold },
                                ));
                            }
                            top_line = top_line
                                .push(text(title).size(ts.body).color(p.ink_primary))
                                .push(horizontal_space());
                            if let Some(s) = stars {
                                top_line =
                                    top_line.push(text(format_stars(s)).size(ts.caption + 1.0).color(p.accent_gold));
                            }

                            let card = button(
                                column![
                                    top_line,
                                    text(format!("{par_str}{best_str}")).size(ts.caption).color(if met_par {
                                        p.accent_sage
                                    } else {
                                        p.ink_secondary
                                    }),
                                ]
                                .spacing(4)
                                .width(Length::Fill),
                            )
                            .width(Length::FillPortion(1))
                            .height(Length::Fixed(72.0))
                            .padding([10, 16])
                            .style(theme::card_button_mat(mat))
                            .on_press(Message::SokoSelectPackLevel(pack_idx, lvl_idx));

                            r = r.push(card);
                        }
                        if chunk.len() == 1 {
                            r = r.push(Space::new(Length::FillPortion(1), Length::Shrink));
                        }
                        pack_grid = pack_grid.push(r);
                    }

                    packs_col = packs_col.push(
                        container(pack_grid)
                            .width(Length::Fill)
                            .padding(14)
                            .style(theme::recessed_well_style_mat(mat)),
                    );
                }

                container(packs_col).max_width(880.0).width(Length::Fill).into()
            }
        };

        let center = column![tab_row, tab_body]
            .spacing(14)
            .align_x(Alignment::Center)
            .width(Length::Fill);

        let body = scrollable(
            container(center)
                .width(Length::Fill)
                .padding([6, 12])
                .align_x(iced::alignment::Horizontal::Center),
        )
        .height(Length::Fill);

        let page = column![top_bar, body]
            .spacing(10)
            .padding([12, 16])
            .width(Length::Fill)
            .height(Length::Fill);

        container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::tabletop_page_style_mat(mat))
            .into()
    }

    pub(super) fn view_sokoban_playing(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

        let level_title = self.current_soko_level_title();
        let best_part = self
            .meta
            .best_steps(self.sokoban.level_key())
            .map(|b| format!(" \u{00B7} {} {b}", SokoI18n::t(lang, SokoI18nKey::Best)))
            .unwrap_or_default();
        let stats = format!(
            "{} {} \u{00B7} {} {}{}",
            SokoI18n::t(lang, SokoI18nKey::Steps),
            self.sokoban.steps,
            SokoI18n::t(lang, SokoI18nKey::Par),
            self.sokoban.par().unwrap_or(0),
            best_part,
        );

        let (hint_label, solve_label, _undo_label, _redo_label, _reset_label, _back_label) = soko_toolbar_labels(lang);
        let can_hint = self.sokoban.phase == SokobanPhase::Playing;
        let can_solve =
            self.sokoban.phase == SokobanPhase::Playing && hint_cost(HintLevel::L4, self.meta.tier).is_some();

        let btn_back = button(
            row![
                themed_icon(UiIcon::Back, 16.0, p.ink_primary),
                text(SokoI18n::t(lang, SokoI18nKey::BackToLevels))
                    .size(ts.toolbar)
                    .color(p.ink_primary),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding([6, 10])
        .style(theme::secondary_button_mat(mat))
        .on_press(Message::SokoBackToLevels);

        let btn_hint = button(
            row![
                themed_icon(UiIcon::Hint, 16.0, p.accent_gold),
                text(hint_label).size(ts.toolbar).color(p.ink_primary),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding([6, 10])
        .style(theme::secondary_button_mat(mat))
        .on_press_maybe(if can_hint { Some(Message::SokoHint) } else { None });

        let btn_solve = button(text(solve_label).size(ts.toolbar))
            .padding([6, 9])
            .style(theme::ghost_button_mat(mat))
            .on_press_maybe(if can_solve { Some(Message::SokoAutoStep) } else { None });

        let btn_undo = button(themed_icon(UiIcon::Undo, 18.0, p.ink_primary))
            .padding([6, 8])
            .style(theme::ghost_button_mat(mat))
            .on_press(Message::SokoUndo);

        let btn_redo = button(themed_icon(UiIcon::Redo, 18.0, p.ink_primary))
            .padding([6, 8])
            .style(theme::ghost_button_mat(mat))
            .on_press(Message::SokoRedo);

        let btn_reset = button(themed_icon(UiIcon::Reset, 18.0, p.accent_alert))
            .padding([6, 8])
            .style(theme::alert_button_mat(mat))
            .on_press(Message::SokoReset);

        // Single-line playing toolbar with current chapter/pack level title (`入门 1/12` / `Intro 1/12`).
        let header = container(
            row![
                btn_back,
                text(level_title).size(ts.toolbar + 1.0).color(p.ink_primary),
                text(stats).size(ts.toolbar).color(p.ink_secondary),
                horizontal_space(),
                btn_hint,
                btn_solve,
                btn_undo,
                btn_redo,
                btn_reset,
                self.view_global_controls(false),
            ]
            .spacing(5)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding([8, 10])
        .style(theme::toolbar_strip_style_mat(mat));

        // Centered full-viewport responsive canvas (`Length::Fill` × `Length::Fill`).
        let game_canvas: Canvas<&PuzzleApp, Message> =
            canvas(self as &PuzzleApp).width(Length::Fill).height(Length::Fill);

        let controls = container(
            text(SokoI18n::t(lang, SokoI18nKey::Controls))
                .size(ts.caption)
                .color(p.ink_secondary),
        )
        .width(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center);

        let mut content = column![header]
            .spacing(8)
            .padding(12)
            .width(Length::Fill)
            .height(Length::Fill);

        // Render deadlock/status banners in the vertical flow above `game_canvas`
        // so the centered responsive warehouse auto-fits underneath with zero overlap.
        if !self.sokoban.deadlocked_boxes().is_empty() {
            let banner = container(
                container(
                    row![
                        text(format_soko_deadlock_banner(lang))
                            .size(ts.caption + 1.0)
                            .color(p.ink_primary),
                        button(
                            row![
                                themed_icon(UiIcon::Undo, 15.0, p.accent_alert),
                                text(I18n::t(lang, I18nKey::Undo))
                                    .size(ts.caption + 1.0)
                                    .color(p.accent_alert),
                            ]
                            .spacing(4)
                            .align_y(Alignment::Center),
                        )
                        .padding([5, 12])
                        .style(theme::alert_button_mat(mat))
                        .on_press(Message::SokoUndo),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                )
                .padding([6, 16])
                .style(theme::alert_banner_style_mat(mat)),
            )
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center);
            content = content.push(banner);
        } else if let Some(ref msg) = self.sokoban.status_message {
            let notice_box = if self.sokoban.hint_level > 0 {
                container(text(msg.as_str()).size(ts.caption + 1.0).color(p.ink_primary))
                    .padding([6, 16])
                    .style(theme::stamp_badge_style_mat(mat))
            } else {
                container(text(msg.as_str()).size(ts.caption + 1.0).color(p.ink_primary))
                    .padding([6, 16])
                    .style(theme::alert_banner_style_mat(mat))
            };
            let banner = container(notice_box)
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center);
            content = content.push(banner);
        }

        content = content.push(game_canvas).push(controls);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::tabletop_page_style_mat(mat))
            .into()
    }

    pub(super) fn view_sokoban_won(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

        let game_canvas: Canvas<&PuzzleApp, Message> =
            canvas(self as &PuzzleApp).width(Length::Fill).height(Length::Fill);

        let level_title = self.current_soko_level_title();
        let par_opt = self.sokoban.par();
        let met_par = par_opt.is_some_and(|par| self.sokoban.steps <= par);
        let best_part = self
            .meta
            .best_steps(self.sokoban.level_key())
            .map(|b| format!("  \u{00B7}  {}: {b}", SokoI18n::t(lang, SokoI18nKey::Best)))
            .unwrap_or_default();
        let steps_str = format!(
            "{}: {}  \u{00B7}  {}: {}{}",
            SokoI18n::t(lang, SokoI18nKey::Steps),
            self.sokoban.steps,
            SokoI18n::t(lang, SokoI18nKey::Par),
            par_opt.unwrap_or(0),
            best_part,
        );
        let stars = if self.sokoban.is_won() {
            star_from_hint_max(self.sokoban.max_hint_used)
        } else {
            0
        };

        let mut modal_col = column![
            text(SokoI18n::t(lang, SokoI18nKey::Won))
                .size(ts.h1)
                .color(p.accent_sage),
            text(level_title).size(ts.caption + 1.0).color(p.ink_secondary),
            text(format_stars(stars)).size(38).color(p.accent_gold),
            text(steps_str).size(ts.body).color(p.ink_primary),
        ]
        .spacing(12)
        .align_x(Alignment::Center);

        if met_par {
            let par_badge = container(
                row![
                    themed_icon(UiIcon::Stamp, 18.0, p.accent_sage),
                    text(SokoI18n::t(lang, SokoI18nKey::ParMasterStamp))
                        .size(ts.caption + 1.0)
                        .color(p.accent_sage),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([6, 16])
            .style(theme::stamp_badge_style_mat(mat));
            modal_col = modal_col.push(par_badge);
        }

        if let Some(ceremony) = self.view_victory_ceremony_badges() {
            modal_col = modal_col.push(ceremony);
        }

        let has_next = self.has_soko_next_level();
        let replay_label = match lang {
            Language::Chinese => "再玩一次",
            Language::English => "Play Again",
        };

        let mut primary_row = row![].spacing(12).align_y(Alignment::Center);
        if has_next {
            primary_row = primary_row.push(
                button(text(SokoI18n::t(lang, SokoI18nKey::NextLevel)).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 28])
                    .style(theme::primary_button_mat(mat))
                    .on_press(Message::SokoNextLevel),
            );
            primary_row = primary_row.push(
                button(text(replay_label).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 22])
                    .style(theme::secondary_button_mat(mat))
                    .on_press(Message::SokoReset),
            );
        } else {
            primary_row = primary_row.push(
                button(text(replay_label).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 28])
                    .style(theme::primary_button_mat(mat))
                    .on_press(Message::SokoReset),
            );
        }

        let secondary_row = row![
            button(text(SokoI18n::t(lang, SokoI18nKey::SelectLevel)).size(ts.caption + 1.0))
                .padding([8, 18])
                .style(theme::secondary_button_mat(mat))
                .on_press(Message::SokoBackToLevels),
            button(text(I18n::t(lang, I18nKey::BackToHome)).size(ts.caption + 1.0))
                .padding([8, 18])
                .style(theme::ghost_button_mat(mat))
                .on_press(Message::BackToHome),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        modal_col = modal_col.push(primary_row).push(secondary_row);

        let card = container(modal_col)
            .padding([26, 36])
            .style(theme::wooden_modal_style_mat(mat));

        let overlay = container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(theme::scrim_overlay_style_mat(mat));

        let base = container(game_canvas)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::tabletop_page_style_mat(mat));

        stack![base, overlay].into()
    }
}

fn localized_soko_difficulty(lang: &Language, diff: SokoDifficulty) -> &'static str {
    SokoI18n::difficulty(lang, diff)
}

/// Format the current built-in Sokoban level title per chapter
/// (e.g. `入门 1/12`, `初级 3/14`, `中级 1/14`, `高级 14/14` or `Intro 1/12`).
pub(super) fn format_soko_level_title(lang: &Language, level_key: &str) -> String {
    let levels = sokoban::level::library();
    if let Some(level) = levels.iter().find(|l| l.key == level_key) {
        let chapter_levels = level.difficulty.levels_in();
        let chapter_total = chapter_levels.len();
        let chapter_idx = chapter_levels.iter().position(|l| l.key == level_key).unwrap_or(0) + 1;
        let tier = localized_soko_difficulty(lang, level.difficulty);
        format!("{tier} {chapter_idx}/{chapter_total}")
    } else {
        SokoI18n::t(lang, SokoI18nKey::Title).to_string()
    }
}

/// Return the next level key in `sokoban::level::library()` after `current_key`, if any.
pub(super) fn next_soko_level_key(current_key: &str) -> Option<String> {
    let levels = sokoban::level::library();
    let idx = levels.iter().position(|l| l.key == current_key)?;
    levels.get(idx + 1).map(|l| l.key.clone())
}

/// Compact, single-line Sokoban playing toolbar labels
/// `(hint, solve, undo, redo, reset, back)` with no tofu icons or redundant shortcut suffixes.
pub(super) fn soko_toolbar_labels(
    lang: &Language,
) -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
) {
    let back = match lang {
        Language::Chinese => "\u{2190} 选关",
        Language::English => "\u{2190} Levels",
    };
    (
        SokoI18n::t(lang, SokoI18nKey::Hint),
        SokoI18n::t(lang, SokoI18nKey::SolveStep),
        I18n::t(lang, I18nKey::Undo),
        I18n::t(lang, I18nKey::Redo),
        I18n::t(lang, I18nKey::Reset),
        back,
    )
}

/// Format the two stacked metadata lines for the Sokoban External Packs tab
/// (eliminating long single-line Chinese mid-word wrapping).
pub(super) fn format_soko_pack_hint_lines(lang: &Language, data_dir: Option<&Path>) -> (String, String) {
    match (lang, data_dir) {
        (Language::Chinese, Some(dir)) => (
            format!("关卡包目录: {}", dir.join("packs").display()),
            "支持格式: .xsb / .txt / .json".to_string(),
        ),
        (Language::English, Some(dir)) => (
            format!("Pack folder: {}", dir.join("packs").display()),
            "Supported: .xsb / .txt / .json".to_string(),
        ),
        (Language::Chinese, None) => (
            "关卡包目录: packs/".to_string(),
            "支持格式: .xsb / .txt / .json".to_string(),
        ),
        (Language::English, None) => (
            "Pack folder: packs/".to_string(),
            "Supported: .xsb / .txt / .json".to_string(),
        ),
    }
}

/// Localized Sokoban deadlock warning text (plain text, zero tofu glyphs).
pub(super) fn format_soko_deadlock_banner(lang: &Language) -> &'static str {
    SokoI18n::t(lang, SokoI18nKey::DeadlockWarn)
}

pub(super) fn sokoban_message_to_ui(msg: sokoban::SokobanMessage) -> Message {
    match msg {
        sokoban::SokobanMessage::Move(d) | sokoban::SokobanMessage::ClickMove(d) => Message::SokoMove(d),
        sokoban::SokobanMessage::ClickLineMove(d, steps) => Message::SokoLineMove(d, steps),
        sokoban::SokobanMessage::Undo => Message::SokoUndo,
        sokoban::SokobanMessage::Redo => Message::SokoRedo,
        sokoban::SokobanMessage::Reset => Message::SokoReset,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::fresh_app;
    use super::*;
    use crate::core::{GameKind, Tier};
    use crate::meta::ThemeMode;

    #[test]
    fn soko_select_level_loads_state_and_enters_game() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::LevelSelection;
        let _ = app.update(Message::SokoSelectLevel("sokoban_beginner_1".into()));
        assert_eq!(app.soko_phase, SokoShellPhase::InGame);
        assert_eq!(app.sokoban.level_key(), "sokoban_beginner_1");
    }

    #[test]
    fn soko_move_wins_records_steps_par_and_meta_delta() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        // Intro 1 solution: R, U, L(push) wins in 3 steps (<= par!).
        let _ = app.update(Message::SokoMove(Direction::Right));
        let _ = app.update(Message::SokoMove(Direction::Up));
        let _ = app.update(Message::SokoMove(Direction::Left));
        assert_eq!(app.sokoban.phase, SokobanPhase::Won);
        assert_eq!(app.meta.best_steps("sokoban_intro_1"), Some(3));
        assert!(app.sokoban.par().is_some_and(|par| app.sokoban.steps <= par));
        let delta = app.last_meta_delta.as_ref().expect("victory captures MetaDelta");
        assert!(delta.is_new_stamp);
        assert!(delta.best_stars_improved);
        assert_eq!(delta.new_stars, 3);

        // Smoke-render Victory screen with Par Efficiency Stamp & Next Level in both themes & languages.
        for theme_mode in [ThemeMode::Sunlit, ThemeMode::Walnut] {
            app.meta.theme = theme_mode;
            for lang in [Language::Chinese, Language::English] {
                app.meta.language = lang;
                drop(app.view());
            }
        }
    }

    #[test]
    fn soko_next_level_advances_and_stops_cleanly_at_last_level() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        assert_eq!(app.sokoban.level_key(), "sokoban_intro_1");

        let _ = app.update(Message::SokoNextLevel);
        assert_eq!(app.sokoban.level_key(), "sokoban_intro_2");
        assert_eq!(app.soko_phase, SokoShellPhase::InGame);
        assert!(app.last_meta_delta.is_none());

        // Last level in library has no next level; SokoNextLevel is a safe no-op.
        let last_key = sokoban::level::library().last().unwrap().key.clone();
        let _ = app.update(Message::SokoSelectLevel(last_key.clone()));
        assert_eq!(next_soko_level_key(&last_key), None);
        let _ = app.update(Message::SokoNextLevel);
        assert_eq!(app.sokoban.level_key(), last_key);
    }

    #[test]
    fn soko_back_to_levels_from_playing_and_won_then_home() {
        let mut app = fresh_app();
        app.on_home = false;
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        let _ = app.update(Message::SokoBackToLevels);
        assert!(!app.on_home, "Back from playing returns to Sokoban Level Selection");
        assert_eq!(app.soko_phase, SokoShellPhase::LevelSelection);

        app.soko_phase = SokoShellPhase::InGame;
        app.sokoban.phase = SokobanPhase::Won;
        let _ = app.update(Message::SokoBackToLevels);
        assert_eq!(app.soko_phase, SokoShellPhase::LevelSelection);

        let _ = app.update(Message::BackToHome);
        assert!(app.on_home, "Back from Level Selection returns Home");
    }

    #[test]
    fn sokoban_win_and_redo_record_progression_without_double_stamp() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;

        // Solve intro 1: R, U, L(push).
        let _ = app.update(Message::SokoMove(Direction::Right));
        let _ = app.update(Message::SokoMove(Direction::Up));
        let _ = app.update(Message::SokoMove(Direction::Left));

        assert_eq!(app.sokoban.phase, SokobanPhase::Won);
        assert_eq!(app.meta.best_steps("sokoban_intro_1"), Some(3));
        assert!(app.meta.profile.cleared.contains("sokoban_intro_1"));
        assert_eq!(app.meta.profile.stars.get("sokoban_intro_1"), Some(&3));
        assert!(app.last_meta_delta.as_ref().is_some_and(|d| d.is_new_stamp));
        let stamps_after_win = app.meta.profile.total_stamps();

        // Undo then Redo back into Won: no duplicate stamp or double award.
        let _ = app.update(Message::SokoUndo);
        assert_eq!(app.sokoban.phase, SokobanPhase::Playing);
        let _ = app.update(Message::SokoRedo);
        assert_eq!(app.sokoban.phase, SokobanPhase::Won);
        assert_eq!(app.meta.profile.total_stamps(), stamps_after_win);
        assert!(app.last_meta_delta.as_ref().is_some_and(|d| !d.is_new_stamp));
    }

    // Craft Meta (v0.3): free progressive hints L1→L2→L3 with zero coin deduction,
    // still accurately tracking max_hint_used into star rating.
    #[test]
    fn soko_hints_escalate_l1_l2_l3_freely_and_track_stars() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        app.meta.tier = Tier::Artisan;
        app.meta.profile.coins = 5;

        // L1 (free): highlights box (2,2), no direction yet.
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 1);
        assert_eq!(app.sokoban.hint_box, Some((2, 2)));
        assert_eq!(app.sokoban.hint_dir, None);
        assert_eq!(app.sokoban.max_hint_used, Some(HintLevel::L1));
        assert_eq!(app.sokoban.hint_count, 1);
        assert_eq!(app.meta.profile.coins, 5);

        // L2 (free at Artisan): highlights box (2,2) + push Left.
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 2);
        assert_eq!(app.sokoban.hint_box, Some((2, 2)));
        assert_eq!(app.sokoban.hint_dir, Some(Direction::Left));
        assert_eq!(app.sokoban.max_hint_used, Some(HintLevel::L2));
        assert_eq!(app.sokoban.hint_count, 2);
        assert_eq!(app.meta.profile.coins, 5, "L2 is free under Craft Meta");

        // L3 (free at Artisan): exact next player move Right.
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 3);
        assert_eq!(app.sokoban.hint_dir, Some(Direction::Right));
        assert_eq!(app.sokoban.max_hint_used, Some(HintLevel::L3));
        assert_eq!(app.sokoban.hint_count, 3);
        assert_eq!(app.meta.profile.coins, 5, "L3 is free under Craft Meta");

        // Extra press at L3 is a no-op.
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_count, 3);

        // Solve intro 1 manually after using L3 -> earns 1 star (unified hint formula).
        let _ = app.update(Message::SokoMove(Direction::Right));
        assert_eq!(app.sokoban.hint_level, 0, "moving clears active hint");
        let _ = app.update(Message::SokoMove(Direction::Up));
        let _ = app.update(Message::SokoMove(Direction::Left));
        assert_eq!(app.sokoban.phase, SokobanPhase::Won);
        assert_eq!(app.meta.profile.stars.get("sokoban_intro_1"), Some(&1));
    }

    #[test]
    fn soko_hints_respect_master_tier_disabling_l3_and_l4() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        app.meta.tier = Tier::Master;
        app.meta.profile.coins = 10;

        // L1 free on Master.
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 1);
        assert_eq!(app.meta.profile.coins, 10);

        // L2 free on Master.
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 2);
        assert_eq!(app.meta.profile.coins, 10);

        // L3 disabled on Master -> HintDisabled.
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 2);
        assert_eq!(
            app.sokoban.status_message.as_deref(),
            Some(I18n::t(&app.meta.language, I18nKey::HintDisabled))
        );

        // L4 auto-step disabled on Master -> player does not move, max_hint_used stays L2.
        let player_before = app.sokoban.player;
        let _ = app.update(Message::SokoAutoStep);
        assert_eq!(app.sokoban.player, player_before);
        assert_eq!(app.sokoban.max_hint_used, Some(HintLevel::L2));
        assert_eq!(
            app.sokoban.status_message.as_deref(),
            Some(I18n::t(&app.meta.language, I18nKey::HintDisabled))
        );

        // Solving now yields 2 stars (max_hint_used == L2).
        let _ = app.update(Message::SokoMove(Direction::Right));
        let _ = app.update(Message::SokoMove(Direction::Up));
        let _ = app.update(Message::SokoMove(Direction::Left));
        assert_eq!(app.sokoban.phase, SokobanPhase::Won);
        assert_eq!(app.meta.profile.stars.get("sokoban_intro_1"), Some(&2));
    }

    // Craft Meta (v0.3): zero coins never blocks or downgrades Sokoban progressive hints.
    #[test]
    fn soko_hints_work_freely_even_with_zero_coins() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        app.meta.tier = Tier::Artisan;
        app.meta.profile.coins = 0;

        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 1);
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 2);
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 3);
        assert_eq!(app.meta.profile.coins, 0);
        assert_eq!(app.sokoban.max_hint_used, Some(HintLevel::L3));
    }

    #[test]
    fn soko_auto_step_solves_level_with_zero_stars_and_no_best_steps() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        app.meta.tier = Tier::Artisan;

        let _ = app.update(Message::SokoAutoStep);
        assert_eq!(app.sokoban.steps, 1);
        assert_eq!(app.sokoban.max_hint_used, Some(HintLevel::L4));
        let _ = app.update(Message::SokoAutoStep);
        assert_eq!(app.sokoban.steps, 2);
        let _ = app.update(Message::SokoAutoStep);

        assert_eq!(app.sokoban.phase, SokobanPhase::Won);
        assert!(app.meta.profile.cleared.contains("sokoban_intro_1"));
        assert!(
            !app.meta.profile.stars.contains_key("sokoban_intro_1"),
            "L4 clear awards 0 stars"
        );
        assert_eq!(
            app.meta.best_steps("sokoban_intro_1"),
            None,
            "L4 auto-solve must not record human best_steps"
        );
    }

    #[test]
    fn soko_hint_on_deadlocked_board_reports_dead_end() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        app.meta.tier = Tier::Artisan;

        let _ = app.update(Message::SokoMove(Direction::Up));
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 0);
        assert_eq!(app.sokoban.hint_box, None);
        assert_eq!(app.sokoban.max_hint_used, None);
        assert_eq!(app.sokoban.hint_count, 0);
        assert_eq!(
            app.sokoban.status_message.as_deref(),
            Some(SokoI18n::t(&app.meta.language, SokoI18nKey::HintDeadEnd))
        );

        let player_before = app.sokoban.player;
        let _ = app.update(Message::SokoAutoStep);
        assert_eq!(app.sokoban.player, player_before);
        assert_eq!(app.sokoban.max_hint_used, None);
        assert_eq!(
            app.sokoban.status_message.as_deref(),
            Some(SokoI18n::t(&app.meta.language, SokoI18nKey::HintDeadEnd))
        );
    }

    #[test]
    fn soko_playing_toolbar_labels_and_level_title_are_compact_for_single_line_layout() {
        let (hint_en, solve_en, undo_en, redo_en, reset_en, back_en) = soko_toolbar_labels(&Language::English);
        assert_eq!(hint_en, "Hint");
        assert_eq!(solve_en, "Solve Step");
        assert_eq!(undo_en, "Undo");
        assert_eq!(redo_en, "Redo");
        assert_eq!(reset_en, "Reset");
        assert_eq!(back_en, "\u{2190} Levels");
        let en_total_chars: usize = [hint_en, solve_en, undo_en, redo_en, reset_en, back_en]
            .iter()
            .map(|s| s.chars().count())
            .sum();
        assert!(
            en_total_chars <= 42,
            "English Sokoban toolbar button text ({en_total_chars} chars) should stay compact for 900px min width"
        );

        assert_eq!(
            format_soko_level_title(&Language::Chinese, "sokoban_intro_1"),
            "入门 1/12"
        );
        assert_eq!(
            format_soko_level_title(&Language::English, "sokoban_intro_1"),
            "Intro 1/12"
        );

        let (hint_zh, solve_zh, undo_zh, redo_zh, reset_zh, back_zh) = soko_toolbar_labels(&Language::Chinese);
        assert_eq!(hint_zh, "提示");
        assert_eq!(solve_zh, "单步解法");
        assert_eq!(undo_zh, "撤销");
        assert_eq!(redo_zh, "重做");
        assert_eq!(reset_zh, "重置");
        assert_eq!(back_zh, "\u{2190} 选关");

        // Smoke-render Sokoban playing & level-select views across both themes & languages.
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        app.meta.record_steps(app.sokoban.level_key(), 14);
        for theme_mode in [ThemeMode::Sunlit, ThemeMode::Walnut] {
            app.meta.theme = theme_mode;
            for lang in [Language::English, Language::Chinese] {
                app.meta.language = lang;
                app.soko_phase = SokoShellPhase::LevelSelection;
                drop(app.view());
                app.soko_phase = SokoShellPhase::InGame;
                drop(app.view());
            }
        }
    }

    #[test]
    fn soko_deadlock_banner_renders_cleanly_and_clears_on_undo() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;

        // Intro 1: U, L, U, R pushes box into top-right corner deadlock.
        for dir in [Direction::Up, Direction::Left, Direction::Up, Direction::Right] {
            let _ = app.update(Message::SokoMove(dir));
        }
        assert!(!app.sokoban.deadlocked_boxes().is_empty());
        for theme_mode in [ThemeMode::Sunlit, ThemeMode::Walnut] {
            app.meta.theme = theme_mode;
            for lang in [Language::Chinese, Language::English] {
                app.meta.language = lang;
                drop(app.view());
            }
        }

        let _ = app.update(Message::SokoUndo);
        assert!(app.sokoban.deadlocked_boxes().is_empty());
        drop(app.view());
    }

    #[test]
    fn v04_sokoban_54_chapter_tabs_and_bonus_pack_progression() {
        use super::super::tests::TempTestDir;
        use crate::meta::DesktopMaterial;

        // Per-chapter title formatting across all 4 chapters (54 levels total).
        assert_eq!(sokoban::level::library().len(), 54);
        assert_eq!(
            format_soko_level_title(&Language::Chinese, "sokoban_intro_12"),
            "入门 12/12"
        );
        assert_eq!(
            format_soko_level_title(&Language::Chinese, "sokoban_beginner_3"),
            "初级 3/14"
        );
        assert_eq!(
            format_soko_level_title(&Language::English, "sokoban_intermediate_1"),
            "Intermediate 1/14"
        );
        assert_eq!(
            format_soko_level_title(&Language::English, "sokoban_advanced_14"),
            "Advanced 14/14"
        );

        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.on_home = false;
        app.soko_phase = SokoShellPhase::LevelSelection;

        // Bundled bonus pack is always loaded at index 0 with 4 levels, even when data_dir is None.
        assert_eq!(app.soko_packs.len(), 1);
        assert_eq!(app.soko_packs[0].levels.len(), 4);
        assert!(app.soko_pack_errors.is_empty());

        // Switch across all 5 tabs and render cleanly across all 4 materials.
        let tabs = [
            SokoSelectTab::Chapter(SokoDifficulty::Intro),
            SokoSelectTab::Chapter(SokoDifficulty::Beginner),
            SokoSelectTab::Chapter(SokoDifficulty::Intermediate),
            SokoSelectTab::Chapter(SokoDifficulty::Advanced),
            SokoSelectTab::CustomPacks,
        ];
        for tab in tabs {
            let _ = app.update(Message::SokoSelectTab(tab));
            assert_eq!(app.soko_select_tab, tab);
            drop(app.view());
        }

        // Launch bundled bonus pack level 0 and verify next-level advances within pack and stops at end.
        let _ = app.update(Message::SokoSelectPackLevel(0, 0));
        assert_eq!(app.soko_phase, SokoShellPhase::InGame);
        assert_eq!(app.soko_active_pack, Some((0, 0)));
        assert_eq!(app.sokoban.level_key(), "pack_workshop_bonus_1");
        assert!(app.has_soko_next_level());

        let _ = app.update(Message::SokoNextLevel);
        assert_eq!(app.soko_active_pack, Some((0, 1)));
        assert_eq!(app.sokoban.level_key(), "pack_workshop_bonus_2");

        let _ = app.update(Message::SokoSelectPackLevel(0, 3));
        assert!(!app.has_soko_next_level());
        let _ = app.update(Message::SokoNextLevel);
        assert_eq!(app.soko_active_pack, Some((0, 3)));

        // Selecting a built-in level clears soko_active_pack.
        let _ = app.update(Message::SokoSelectLevel("sokoban_advanced_1".into()));
        assert_eq!(app.soko_active_pack, None);
        assert_eq!(app.soko_select_tab, SokoSelectTab::Chapter(SokoDifficulty::Advanced));

        // Temp-dir pack discovery loads valid custom packs and surfaces invalid ones as error banners.
        let dir = TempTestDir::new("soko-packs-ui");
        let packs_dir = dir.path().join("packs");
        std::fs::create_dir_all(&packs_dir).unwrap();
        std::fs::write(packs_dir.join("mini.xsb"), "; Title: Mini Push\n#####\n#@$.#\n#####\n").unwrap();
        std::fs::write(packs_dir.join("broken.json"), "{ not valid json").unwrap();

        let (packs, errors) = reload_soko_packs(Some(&dir.path()));
        assert_eq!(packs.len(), 2, "bundled bonus + valid mini.xsb");
        assert_eq!(errors.len(), 1, "broken.json must report a clean error");

        app.meta.data_dir = Some(dir.path());
        let _ = app.update(Message::SokoRefreshPacks);
        assert_eq!(app.soko_packs.len(), 2);
        assert_eq!(app.soko_pack_errors.len(), 1);
        let _ = app.update(Message::SokoSelectTab(SokoSelectTab::CustomPacks));
        app.soko_phase = SokoShellPhase::LevelSelection;
        for mat in DesktopMaterial::all() {
            app.meta.material = mat;
            app.meta.theme = mat.theme_mode();
            for lang in [Language::Chinese, Language::English] {
                app.meta.language = lang;
                drop(app.view());
            }
        }
    }
}
