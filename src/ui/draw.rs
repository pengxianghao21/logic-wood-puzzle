// UI draw submodule: v0.4 "Sunlit Craft Workshop" procedural 2D wood & felt canvas renderer.
//
// Driven by `src/ui/theme.rs` tokens for all four craft desktop materials (`SunlitBirch`,
// `WarmWalnut`, `SageFelt`, `HoneyCedar`) with full legacy `ThemeMode` delegation.
// Uses a consistent top-left 315° natural light model, true Bezier-rounded carved panels,
// matte Morandi water-based wood stains, carved inlaid wooden obstacle pegs (`Board.blocked`),
// recessed tray slots, centered adaptive layouts, and an illustrated carved wooden Sokoban artisan.

use iced::widget::canvas;
use iced::{Color, Point, Size, Vector};

use crate::games::memory::{Card, CardState, MemoryState, PlayerTurn};
use crate::games::sokoban::input as soko_input;
use crate::games::sokoban::level::{Cell, Direction};
use crate::games::sokoban::state::SokobanState;
use crate::games::sudoku::input::compute_sudoku_board_layout;
use crate::games::sudoku::{SudokuBoardLayout, SudokuPhase, SudokuState};
use crate::games::tiling::animation::{
    ParticleKind, WinAnimation, WinPhase, BREATHE_END, PARTICLE_END, WIN_TOTAL_FRAMES,
};
use crate::games::tiling::compute_tray_layout;
use crate::games::tiling::{
    Block, Board, CreativePattern, DragState, GrainDirection, HintHighlight, I18n, I18nKey, NotchPos, PlaceAnimation,
    TextureSig, TilingCanvasState, TilingState,
};
use crate::games::tiling::{
    BOARD_OFFSET_X, BOARD_OFFSET_Y, CELL_SIZE, INVALID_FLASH_FRAMES, TRAY_CELL_SIZE, TRAY_COLUMNS, TRAY_COL_WIDTH,
    TRAY_OFFSET_X,
};
use crate::meta::{DesktopMaterial, MetaState, ThemeMode};

use super::cjk_font;
use super::theme::{
    blend_color, darken, lighten, material_for_theme_mode, morandi_block_color, palette_for_material,
    shadow_tint_for_material, with_alpha,
};

// === Internal Zero-Overhead Canvas Abstraction (Enables Headless Render Tests) ===

/// Minimal drawing surface trait statically monomorphized over `canvas::Frame` in production
/// and an in-memory recording frame in headless unit tests.
trait CanvasTarget {
    fn size(&self) -> Size;
    fn fill(&mut self, path: &canvas::Path, fill: impl Into<canvas::Fill>);
    fn fill_rectangle(&mut self, top_left: Point, size: Size, fill: impl Into<canvas::Fill>);
    fn stroke<'a>(&mut self, path: &canvas::Path, stroke: impl Into<canvas::Stroke<'a>>);
    fn fill_text(&mut self, text: impl Into<canvas::Text>);
    fn translate(&mut self, translation: Vector);
    fn scale(&mut self, scale: f32);
    fn with_save(&mut self, f: impl FnOnce(&mut Self));
}

impl CanvasTarget for canvas::Frame {
    #[inline]
    fn size(&self) -> Size {
        canvas::Frame::size(self)
    }

    #[inline]
    fn fill(&mut self, path: &canvas::Path, fill: impl Into<canvas::Fill>) {
        canvas::Frame::fill(self, path, fill);
    }

    #[inline]
    fn fill_rectangle(&mut self, top_left: Point, size: Size, fill: impl Into<canvas::Fill>) {
        canvas::Frame::fill_rectangle(self, top_left, size, fill);
    }

    #[inline]
    fn stroke<'a>(&mut self, path: &canvas::Path, stroke: impl Into<canvas::Stroke<'a>>) {
        canvas::Frame::stroke(self, path, stroke);
    }

    #[inline]
    fn fill_text(&mut self, text: impl Into<canvas::Text>) {
        canvas::Frame::fill_text(self, text);
    }

    #[inline]
    fn translate(&mut self, translation: Vector) {
        canvas::Frame::translate(self, translation);
    }

    #[inline]
    fn scale(&mut self, scale: f32) {
        canvas::Frame::scale(self, scale);
    }

    #[inline]
    fn with_save(&mut self, f: impl FnOnce(&mut Self)) {
        canvas::Frame::with_save(self, f);
    }
}

// === Geometric Helpers ===

/// Build a smooth Bezier-rounded rectangle path with independent per-corner radii.
#[allow(clippy::too_many_arguments)]
fn rounded_rect_corners_path(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r_tl: f32,
    r_tr: f32,
    r_br: f32,
    r_bl: f32,
) -> canvas::Path {
    let w = w.max(0.0);
    let h = h.max(0.0);
    let max_r = (w * 0.5).min(h * 0.5);
    let tl = r_tl.clamp(0.0, max_r);
    let tr = r_tr.clamp(0.0, max_r);
    let br = r_br.clamp(0.0, max_r);
    let bl = r_bl.clamp(0.0, max_r);
    if tl <= 0.01 && tr <= 0.01 && br <= 0.01 && bl <= 0.01 {
        return canvas::Path::rectangle(Point::new(x, y), Size::new(w, h));
    }
    const KAPPA: f32 = 0.552_284_8;
    canvas::Path::new(|b| {
        b.move_to(Point::new(x + tl, y));
        b.line_to(Point::new(x + w - tr, y));
        if tr > 0.01 {
            let k = tr * KAPPA;
            b.bezier_curve_to(
                Point::new(x + w - tr + k, y),
                Point::new(x + w, y + tr - k),
                Point::new(x + w, y + tr),
            );
        }
        b.line_to(Point::new(x + w, y + h - br));
        if br > 0.01 {
            let k = br * KAPPA;
            b.bezier_curve_to(
                Point::new(x + w, y + h - br + k),
                Point::new(x + w - br + k, y + h),
                Point::new(x + w - br, y + h),
            );
        }
        b.line_to(Point::new(x + bl, y + h));
        if bl > 0.01 {
            let k = bl * KAPPA;
            b.bezier_curve_to(
                Point::new(x + bl - k, y + h),
                Point::new(x, y + h - bl + k),
                Point::new(x, y + h - bl),
            );
        }
        b.line_to(Point::new(x, y + tl));
        if tl > 0.01 {
            let k = tl * KAPPA;
            b.bezier_curve_to(
                Point::new(x, y + tl - k),
                Point::new(x + tl - k, y),
                Point::new(x + tl, y),
            );
        }
        b.close();
    })
}

/// Build a smooth Bezier-rounded rectangle path (`radius` safely clamped to half min-extent).
fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> canvas::Path {
    rounded_rect_corners_path(x, y, w, h, radius, radius, radius, radius)
}

/// Build an axis-aligned ellipse path centered at `(cx, cy)` with radii `(rx, ry)`.
fn ellipse_path(cx: f32, cy: f32, rx: f32, ry: f32) -> canvas::Path {
    let kx = rx * 0.552_284_8;
    let ky = ry * 0.552_284_8;
    canvas::Path::new(|b| {
        b.move_to(Point::new(cx, cy - ry));
        b.bezier_curve_to(
            Point::new(cx + kx, cy - ry),
            Point::new(cx + rx, cy - ky),
            Point::new(cx + rx, cy),
        );
        b.bezier_curve_to(
            Point::new(cx + rx, cy + ky),
            Point::new(cx + kx, cy + ry),
            Point::new(cx, cy + ry),
        );
        b.bezier_curve_to(
            Point::new(cx - kx, cy + ry),
            Point::new(cx - rx, cy + ky),
            Point::new(cx - rx, cy),
        );
        b.bezier_curve_to(
            Point::new(cx - rx, cy - ky),
            Point::new(cx - kx, cy - ry),
            Point::new(cx, cy - ry),
        );
        b.close();
    })
}

// === Tabletop Background & Carved Wood Panels ===

/// Draw the ambient edge vignette around the tabletop viewport.
fn draw_tabletop_vignette<F: CanvasTarget>(
    frame: &mut F,
    width: f32,
    height: f32,
    mat: DesktopMaterial,
    base_alpha: f32,
) {
    let vig_size = (width.min(height) * 0.08).clamp(18.0, 48.0);
    let vig_steps = 4;
    for s in 0..vig_steps {
        let frac = 1.0 - (s as f32 / vig_steps as f32);
        let strip = vig_size * frac / vig_steps as f32;
        let offset = (s as f32 / vig_steps as f32) * vig_size;
        let col = shadow_tint_for_material(mat, base_alpha * frac);
        frame.fill_rectangle(Point::new(0.0, offset), Size::new(width, strip + 1.0), col);
        frame.fill_rectangle(
            Point::new(0.0, (height - offset - strip).max(0.0)),
            Size::new(width, strip + 1.0),
            col,
        );
        frame.fill_rectangle(Point::new(offset, 0.0), Size::new(strip + 1.0, height), col);
        frame.fill_rectangle(
            Point::new((width - offset - strip).max(0.0), 0.0),
            Size::new(strip + 1.0, height),
            col,
        );
    }
}

/// Internal material-aware tabletop background renderer (zero dust/dead-pixel specks).
fn draw_wood_background_impl<F: CanvasTarget>(frame: &mut F, width: f32, height: f32, mat: DesktopMaterial) {
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    let p = palette_for_material(mat);

    // Subtle top-left-lit tabletop gradient across 24 smooth bands.
    let (top_color, bottom_color) = match mat {
        DesktopMaterial::SunlitBirch => (lighten(p.tabletop_bg, 0.025), darken(p.tabletop_bg, 0.035)),
        DesktopMaterial::WarmWalnut => (lighten(p.tabletop_bg, 0.04), darken(p.tabletop_bg, 0.06)),
        DesktopMaterial::SageFelt => (lighten(p.tabletop_bg, 0.024), darken(p.tabletop_bg, 0.032)),
        DesktopMaterial::HoneyCedar => (lighten(p.tabletop_bg, 0.030), darken(p.tabletop_bg, 0.045)),
    };
    let bands = 24;
    let band_h = height.max(1.0) / bands as f32;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let col = blend_color(top_color, bottom_color, t);
        frame.fill_rectangle(Point::new(0.0, i as f32 * band_h), Size::new(width, band_h + 1.0), col);
    }

    match mat {
        DesktopMaterial::SunlitBirch | DesktopMaterial::WarmWalnut => {
            // Subtle horizontal tabletop wood plank seams with staggered joinery.
            let plank_h = 88.0_f32;
            let seam_stroke = canvas::Stroke::default()
                .with_color(with_alpha(p.tabletop_seam, 0.72))
                .with_width(1.1);
            let highlight_stroke = canvas::Stroke::default()
                .with_color(with_alpha(lighten(p.tabletop_bg, 0.12), 0.35))
                .with_width(0.9);
            let joint_stroke = canvas::Stroke::default()
                .with_color(with_alpha(p.tabletop_seam, 0.42))
                .with_width(1.0);

            let mut row_idx = 0usize;
            let mut y = plank_h;
            while y < height {
                frame.stroke(
                    &canvas::Path::line(Point::new(0.0, y), Point::new(width, y)),
                    seam_stroke,
                );
                frame.stroke(
                    &canvas::Path::line(Point::new(0.0, y + 1.1), Point::new(width, y + 1.1)),
                    highlight_stroke,
                );

                // Staggered delicate end-joint seam every ~340px.
                let joint_offset = ((row_idx * 137 + 90) % 280) as f32 + 70.0;
                let mut x = joint_offset;
                while x < width - 40.0 {
                    frame.stroke(
                        &canvas::Path::line(Point::new(x, y - plank_h), Point::new(x, y)),
                        joint_stroke,
                    );
                    x += 340.0;
                }
                row_idx += 1;
                y += plank_h;
            }

            let base_alpha = if mat.is_dark() { 0.14 } else { 0.032 };
            draw_tabletop_vignette(frame, width, height, mat, base_alpha);
        }

        DesktopMaterial::SageFelt => {
            // Botanical woven baize felt tabletop: subtle orthogonal micro-weave grid +
            // soft twill diagonals at low opacity + warm birch desk edge trim (ZERO specks).
            let weave_step = 16.0_f32;
            let ortho_stroke = canvas::Stroke::default()
                .with_color(with_alpha(p.tabletop_seam, 0.30))
                .with_width(0.75);

            let mut y = weave_step;
            while y < height {
                frame.stroke(
                    &canvas::Path::line(Point::new(0.0, y), Point::new(width, y)),
                    ortho_stroke,
                );
                y += weave_step;
            }
            let mut x = weave_step;
            while x < width {
                frame.stroke(
                    &canvas::Path::line(Point::new(x, 0.0), Point::new(x, height)),
                    ortho_stroke,
                );
                x += weave_step;
            }

            // Soft botanical twill diagonal sheen lines.
            let diag_light = canvas::Stroke::default()
                .with_color(with_alpha(lighten(p.tabletop_bg, 0.16), 0.20))
                .with_width(0.7);
            let diag_step = 36.0_f32;
            let mut d = -height;
            while d < width {
                frame.stroke(
                    &canvas::Path::line(Point::new(d, 0.0), Point::new(d + height, height)),
                    diag_light,
                );
                d += diag_step;
            }

            let diag_dark = canvas::Stroke::default()
                .with_color(with_alpha(p.tabletop_seam, 0.16))
                .with_width(0.65);
            let mut d2 = 0.0_f32;
            while d2 < width + height {
                frame.stroke(
                    &canvas::Path::line(Point::new(d2, 0.0), Point::new(d2 - height, height)),
                    diag_dark,
                );
                d2 += diag_step * 2.0;
            }

            draw_tabletop_vignette(frame, width, height, mat, 0.036);

            // Warm birch edge trim framing the felt mat.
            let trim = 4.0_f32;
            frame.fill_rectangle(Point::new(0.0, 0.0), Size::new(width, trim), p.board_frame);
            frame.fill_rectangle(
                Point::new(0.0, (height - trim).max(0.0)),
                Size::new(width, trim),
                p.board_frame,
            );
            frame.fill_rectangle(Point::new(0.0, 0.0), Size::new(trim, height), p.board_frame);
            frame.fill_rectangle(
                Point::new((width - trim).max(0.0), 0.0),
                Size::new(trim, height),
                p.board_frame,
            );

            let inner_trim = canvas::Stroke::default()
                .with_color(with_alpha(p.board_frame_edge, 0.62))
                .with_width(1.2);
            if width > trim * 2.0 && height > trim * 2.0 {
                frame.stroke(
                    &rounded_rect_path(trim, trim, width - trim * 2.0, height - trim * 2.0, 4.0),
                    inner_trim,
                );
            }
        }

        DesktopMaterial::HoneyCedar => {
            // Warm amber honey-cedar planks with richer alternating plank tint +
            // subtle curved cedar grain waves (ZERO dust specks).
            let plank_h = 82.0_f32;
            let light_wash = with_alpha(lighten(p.tabletop_bg, 0.08), 0.28);
            let amber_wash = with_alpha(p.tabletop_seam, 0.30);
            let seam_stroke = canvas::Stroke::default()
                .with_color(with_alpha(p.tabletop_seam, 0.82))
                .with_width(1.15);
            let highlight_stroke = canvas::Stroke::default()
                .with_color(with_alpha(lighten(p.tabletop_bg, 0.18), 0.42))
                .with_width(0.95);
            let joint_stroke = canvas::Stroke::default()
                .with_color(with_alpha(p.board_frame_edge, 0.30))
                .with_width(1.0);
            let grain_dark = canvas::Stroke::default()
                .with_color(with_alpha(p.board_frame_edge, 0.16))
                .with_width(1.05)
                .with_line_cap(canvas::LineCap::Round);
            let grain_light = canvas::Stroke::default()
                .with_color(with_alpha(lighten(p.tabletop_bg, 0.22), 0.20))
                .with_width(0.9)
                .with_line_cap(canvas::LineCap::Round);

            let mut row_idx = 0usize;
            let mut y_top = 0.0_f32;
            while y_top < height {
                let wash = if row_idx % 2 == 0 { light_wash } else { amber_wash };
                frame.fill_rectangle(Point::new(0.0, y_top), Size::new(width, plank_h), wash);

                // Subtle curved cedar grain waves spanning across each plank.
                let span = 240.0_f32;
                let phase_sign = if row_idx % 2 == 0 { 1.0_f32 } else { -1.0_f32 };
                let g1_y = y_top + plank_h * 0.32;
                let g2_y = y_top + plank_h * 0.68;

                let wave1 = canvas::Path::new(|b| {
                    b.move_to(Point::new(0.0, g1_y));
                    let mut x = 0.0_f32;
                    let mut seg = 0usize;
                    while x < width {
                        let next_x = (x + span).min(width);
                        let mid_x = (x + next_x) * 0.5;
                        let amp = if seg % 2 == 0 { 2.4 } else { -2.4 } * phase_sign;
                        b.quadratic_curve_to(Point::new(mid_x, g1_y + amp), Point::new(next_x, g1_y));
                        x = next_x;
                        seg += 1;
                    }
                });
                let wave2 = canvas::Path::new(|b| {
                    b.move_to(Point::new(0.0, g2_y));
                    let mut x = 0.0_f32;
                    let mut seg = 0usize;
                    while x < width {
                        let next_x = (x + span).min(width);
                        let mid_x = (x + next_x) * 0.5;
                        let amp = if seg % 2 == 0 { -1.8 } else { 1.8 } * phase_sign;
                        b.quadratic_curve_to(Point::new(mid_x, g2_y + amp), Point::new(next_x, g2_y));
                        x = next_x;
                        seg += 1;
                    }
                });
                frame.stroke(&wave1, grain_dark);
                frame.stroke(&wave2, grain_light);

                let y_bot = y_top + plank_h;
                if y_bot < height {
                    frame.stroke(
                        &canvas::Path::line(Point::new(0.0, y_bot), Point::new(width, y_bot)),
                        seam_stroke,
                    );
                    frame.stroke(
                        &canvas::Path::line(Point::new(0.0, y_bot + 1.15), Point::new(width, y_bot + 1.15)),
                        highlight_stroke,
                    );
                }

                // Staggered cedar end-joint seam every ~320px.
                let joint_offset = ((row_idx * 149 + 76) % 260) as f32 + 64.0;
                let mut jx = joint_offset;
                while jx < width - 36.0 {
                    frame.stroke(
                        &canvas::Path::line(Point::new(jx, y_top), Point::new(jx, y_bot.min(height))),
                        joint_stroke,
                    );
                    jx += 320.0;
                }

                row_idx += 1;
                y_top = y_bot;
            }

            draw_tabletop_vignette(frame, width, height, mat, 0.040);
        }
    }
}

/// Draw the craft tabletop background for any `DesktopMaterial`:
/// - `SunlitBirch` / `WarmWalnut`: warm horizontal wooden plank seams
/// - `SageFelt`: botanical woven baize felt micro-weave + warm birch edge trim
/// - `HoneyCedar`: warm amber cedar planks with alternating tint + curved grain waves
pub fn draw_wood_background_material(frame: &mut canvas::Frame, width: f32, height: f32, mat: DesktopMaterial) {
    draw_wood_background_impl(frame, width, height, mat);
}

/// Draw the sunlit linen or warm walnut tabletop background with subtle horizontal plank seams
/// and gentle ambient edge vignette (zero dust/dead-pixel specks).
pub fn draw_wood_background_themed(frame: &mut canvas::Frame, width: f32, height: f32, mode: ThemeMode) {
    draw_wood_background_material(frame, width, height, material_for_theme_mode(mode));
}

/// Default `Sunlit` tabletop background (delegates to `draw_wood_background_themed`).
pub fn draw_wood_background(frame: &mut canvas::Frame, width: f32, height: f32) {
    draw_wood_background_themed(frame, width, height, ThemeMode::Sunlit);
}

/// Internal material-aware rounded carved wooden frame + soft drop shadow + recessed inner well.
fn draw_wood_panel_impl<F: CanvasTarget>(frame: &mut F, x: f32, y: f32, w: f32, h: f32, mat: DesktopMaterial) {
    let p = palette_for_material(mat);
    let pad = 10.0;
    let outer_x = x - pad;
    let outer_y = y - pad;
    let outer_w = w + pad * 2.0;
    let outer_h = h + pad * 2.0;
    let outer_r = 12.0;
    let inner_r = 6.0;

    // Soft 3-layer drop shadow shifted down-right under 315° top-left natural light.
    let shadow_layers: [(f32, f32, f32); 3] = if mat.is_dark() {
        [(2.0, 4.0, 0.30), (3.0, 9.0, 0.16), (4.0, 14.0, 0.08)]
    } else {
        [(1.5, 4.0, 0.14), (2.5, 8.0, 0.08), (3.5, 13.0, 0.04)]
    };
    for (ox, oy, alpha) in shadow_layers {
        frame.fill(
            &rounded_rect_path(outer_x + ox, outer_y + oy, outer_w, outer_h, outer_r),
            shadow_tint_for_material(mat, alpha),
        );
    }

    // Outer wooden frame body.
    let frame_path = rounded_rect_path(outer_x, outer_y, outer_w, outer_h, outer_r);
    frame.fill(&frame_path, p.board_frame);

    // Subtle sunlit top chamfer along outer frame.
    let top_bevel = canvas::Stroke::default()
        .with_color(with_alpha(lighten(p.board_frame, 0.34), 0.65))
        .with_width(2.0)
        .with_line_cap(canvas::LineCap::Round);
    frame.stroke(
        &canvas::Path::line(
            Point::new(outer_x + outer_r, outer_y + 1.5),
            Point::new(outer_x + outer_w - outer_r, outer_y + 1.5),
        ),
        top_bevel,
    );
    frame.stroke(
        &canvas::Path::line(
            Point::new(outer_x + 1.5, outer_y + outer_r),
            Point::new(outer_x + 1.5, outer_y + outer_h - outer_r),
        ),
        canvas::Stroke::default()
            .with_color(with_alpha(lighten(p.board_frame, 0.25), 0.45))
            .with_width(1.6)
            .with_line_cap(canvas::LineCap::Round),
    );

    // Delicate wood grain stroke along top and bottom frame rails.
    let rail_grain = canvas::Stroke::default()
        .with_color(with_alpha(p.board_frame_edge, 0.30))
        .with_width(1.2)
        .with_line_cap(canvas::LineCap::Round);
    let top_rail_y = outer_y + pad * 0.55;
    let bot_rail_y = outer_y + outer_h - pad * 0.45;
    frame.stroke(
        &canvas::Path::new(|b| {
            b.move_to(Point::new(outer_x + outer_r + 6.0, top_rail_y));
            b.quadratic_curve_to(
                Point::new(outer_x + outer_w * 0.5, top_rail_y - 1.2),
                Point::new(outer_x + outer_w - outer_r - 6.0, top_rail_y + 0.5),
            );
        }),
        rail_grain,
    );
    frame.stroke(
        &canvas::Path::new(|b| {
            b.move_to(Point::new(outer_x + outer_r + 6.0, bot_rail_y));
            b.quadratic_curve_to(
                Point::new(outer_x + outer_w * 0.5, bot_rail_y + 1.2),
                Point::new(outer_x + outer_w - outer_r - 6.0, bot_rail_y - 0.5),
            );
        }),
        rail_grain,
    );

    // Crisp outer frame border.
    frame.stroke(
        &frame_path,
        canvas::Stroke::default().with_color(p.board_frame_edge).with_width(1.8),
    );

    // Recessed inner play well.
    let well_path = rounded_rect_path(x - 1.0, y - 1.0, w + 2.0, h + 2.0, inner_r);
    frame.fill(&well_path, p.board_recess);

    // Inner recessed lip shadow (top & left) + gentle bounce light (bottom & right).
    let inner_shadow = canvas::Stroke::default()
        .with_color(shadow_tint_for_material(mat, if mat.is_dark() { 0.45 } else { 0.22 }))
        .with_width(1.8)
        .with_line_cap(canvas::LineCap::Round);
    frame.stroke(
        &canvas::Path::line(Point::new(x + inner_r * 0.5, y), Point::new(x + w - inner_r * 0.5, y)),
        inner_shadow,
    );
    frame.stroke(
        &canvas::Path::line(Point::new(x, y + inner_r * 0.5), Point::new(x, y + h - inner_r * 0.5)),
        inner_shadow,
    );

    let inner_bounce = canvas::Stroke::default()
        .with_color(with_alpha(lighten(p.board_recess, 0.28), 0.50))
        .with_width(1.2)
        .with_line_cap(canvas::LineCap::Round);
    frame.stroke(
        &canvas::Path::line(
            Point::new(x + inner_r * 0.5, y + h + 0.5),
            Point::new(x + w - inner_r * 0.5, y + h + 0.5),
        ),
        inner_bounce,
    );
    frame.stroke(
        &canvas::Path::line(
            Point::new(x + w + 0.5, y + inner_r * 0.5),
            Point::new(x + w + 0.5, y + h - inner_r * 0.5),
        ),
        inner_bounce,
    );
}

/// Rounded carved wooden frame + soft drop shadow + recessed inner play well parameterized by `DesktopMaterial`.
pub fn draw_wood_panel_material(frame: &mut canvas::Frame, x: f32, y: f32, w: f32, h: f32, mat: DesktopMaterial) {
    draw_wood_panel_impl(frame, x, y, w, h, mat);
}

/// Rounded carved wooden frame + soft drop shadow + recessed inner play well.
pub fn draw_wood_panel_themed(frame: &mut canvas::Frame, x: f32, y: f32, w: f32, h: f32, mode: ThemeMode) {
    draw_wood_panel_material(frame, x, y, w, h, material_for_theme_mode(mode));
}

/// Default `Sunlit` rounded wood panel (delegates to `draw_wood_panel_themed`).
pub fn draw_wood_panel(frame: &mut canvas::Frame, x: f32, y: f32, w: f32, h: f32) {
    draw_wood_panel_themed(frame, x, y, w, h, ThemeMode::Sunlit);
}

// === Matte Morandi Wooden Block Cell ===

/// Adjacent same-piece edge connectivity flags (P3 Gestalt fusion + outer recessed seams).
#[derive(Clone, Copy, Debug, Default)]
struct CellJoins {
    top: bool,
    right: bool,
    bottom: bool,
    left: bool,
}

fn board_cell_joins(board: &Board, r: usize, c: usize, block_id: usize) -> CellJoins {
    CellJoins {
        top: r > 0 && board.grid[r - 1][c] == Some(block_id),
        bottom: r + 1 < board.rows && board.grid[r + 1][c] == Some(block_id),
        left: c > 0 && board.grid[r][c - 1] == Some(block_id),
        right: c + 1 < board.active_cols && board.grid[r][c + 1] == Some(block_id),
    }
}

fn block_cell_joins(cells: &[(i8, i8)], r: i8, c: i8) -> CellJoins {
    CellJoins {
        top: cells.contains(&(r - 1, c)),
        bottom: cells.contains(&(r + 1, c)),
        left: cells.contains(&(r, c - 1)),
        right: cells.contains(&(r, c + 1)),
    }
}

/// Internal zero-allocation wood cell renderer with optional intra-piece edge fusion (P3).
fn draw_wood_cell_joined_impl<F: CanvasTarget>(
    frame: &mut F,
    x: f32,
    y: f32,
    size: f32,
    base_color: Color,
    texture_sig: TextureSig,
    joins: CellJoins,
) {
    let outer_inset = (size * 0.048).clamp(1.1, 2.3);
    let fuse_overlap = -0.35_f32;
    let il = if joins.left { fuse_overlap } else { outer_inset };
    let ir = if joins.right { fuse_overlap } else { outer_inset };
    let it = if joins.top { fuse_overlap } else { outer_inset };
    let ib = if joins.bottom { fuse_overlap } else { outer_inset };
    let ix = x + il;
    let iy = y + it;
    let iw = (size - il - ir).max(4.0);
    let ih = (size - it - ib).max(4.0);
    let is = (size - outer_inset * 2.0).max(4.0);
    let radius = (is * 0.16).clamp(2.5, 6.5);
    let r_tl = if joins.top || joins.left { 0.0 } else { radius };
    let r_tr = if joins.top || joins.right { 0.0 } else { radius };
    let r_br = if joins.bottom || joins.right { 0.0 } else { radius };
    let r_bl = if joins.bottom || joins.left { 0.0 } else { radius };
    let depth = (size * 0.04).clamp(1.0, 2.2);

    // Subtle bottom depth lip on exposed bottom edges (gives each block tactile wooden thickness).
    if !joins.bottom {
        let edge_dark = darken(base_color, 0.28);
        frame.fill(
            &rounded_rect_corners_path(ix, iy + depth, iw, ih, r_tl, r_tr, r_br, r_bl),
            edge_dark,
        );
    }

    // Main matte wood stain body.
    let body_path = rounded_rect_corners_path(ix, iy, iw, ih, r_tl, r_tr, r_br, r_bl);
    frame.fill(&body_path, base_color);

    // Soft top-left matte light bevel on outer exposed faces only.
    let hl_stroke = canvas::Stroke::default()
        .with_color(with_alpha(lighten(base_color, 0.34), 0.58 * base_color.a))
        .with_width((size * 0.042).clamp(1.1, 2.0))
        .with_line_cap(canvas::LineCap::Round);
    if !joins.top {
        let x0 = ix + r_tl * 0.85;
        let x1 = ix + iw - r_tr * 0.85;
        if x1 > x0 + 2.0 {
            frame.stroke(
                &canvas::Path::line(Point::new(x0, iy + 1.2), Point::new(x1, iy + 1.2)),
                hl_stroke,
            );
        }
    }
    if !joins.left {
        let y0 = iy + r_tl * 0.85;
        let y1 = iy + ih - r_bl * 0.85;
        if y1 > y0 + 2.0 {
            frame.stroke(
                &canvas::Path::line(Point::new(ix + 1.2, y0), Point::new(ix + 1.2, y1)),
                canvas::Stroke::default()
                    .with_color(with_alpha(lighten(base_color, 0.26), 0.42 * base_color.a))
                    .with_width((size * 0.032).clamp(1.0, 1.6))
                    .with_line_cap(canvas::LineCap::Round),
            );
        }
    }

    // Crisp matte joinery border along exposed outer perimeter edges only (fuses internal seams).
    let border_stroke = canvas::Stroke::default()
        .with_color(with_alpha(darken(base_color, 0.30), 0.78 * base_color.a))
        .with_width(1.15)
        .with_line_cap(canvas::LineCap::Round);
    if !joins.top && !joins.right && !joins.bottom && !joins.left {
        frame.stroke(&body_path, border_stroke);
    } else {
        if !joins.top {
            frame.stroke(
                &canvas::Path::line(
                    Point::new(ix + r_tl * 0.5, iy + 0.55),
                    Point::new(ix + iw - r_tr * 0.5, iy + 0.55),
                ),
                border_stroke,
            );
        }
        if !joins.bottom {
            frame.stroke(
                &canvas::Path::line(
                    Point::new(ix + r_bl * 0.5, iy + ih - 0.55),
                    Point::new(ix + iw - r_br * 0.5, iy + ih - 0.55),
                ),
                border_stroke,
            );
        }
        if !joins.left {
            frame.stroke(
                &canvas::Path::line(
                    Point::new(ix + 0.55, iy + r_tl * 0.5),
                    Point::new(ix + 0.55, iy + ih - r_bl * 0.5),
                ),
                border_stroke,
            );
        }
        if !joins.right {
            frame.stroke(
                &canvas::Path::line(
                    Point::new(ix + iw - 0.55, iy + r_tr * 0.5),
                    Point::new(ix + iw - 0.55, iy + ih - r_br * 0.5),
                ),
                border_stroke,
            );
        }
    }

    // Anchor decorative wood grain & tactile marks to cell-centered coordinates so fused
    // cells keep consistent texture spacing.
    let gx = x + outer_inset;
    let gy = y + outer_inset;
    let ix = gx;
    let iy = gy;

    // Delicate organic wood grain fibers (direction encodes `texture_sig.grain`).
    let grain_warm = canvas::Stroke::default()
        .with_color(with_alpha(lighten(base_color, 0.36), 0.28 * base_color.a))
        .with_width((size * 0.040).clamp(1.0, 1.8))
        .with_line_cap(canvas::LineCap::Round);
    let grain_dark = canvas::Stroke::default()
        .with_color(with_alpha(darken(base_color, 0.35), 0.22 * base_color.a))
        .with_width((size * 0.030).clamp(0.9, 1.4))
        .with_line_cap(canvas::LineCap::Round);
    let pad = (is * 0.14).clamp(2.5, 6.0);
    let wave = (is * 0.045).clamp(0.8, 2.0);
    let (g1, g2) = match texture_sig.grain {
        GrainDirection::Horizontal => {
            let gy1 = iy + is * 0.34;
            let gy2 = iy + is * 0.67;
            (
                canvas::Path::new(|b| {
                    b.move_to(Point::new(ix + pad, gy1));
                    b.quadratic_curve_to(Point::new(ix + is * 0.5, gy1 - wave), Point::new(ix + is - pad, gy1));
                }),
                canvas::Path::new(|b| {
                    b.move_to(Point::new(ix + pad, gy2));
                    b.quadratic_curve_to(Point::new(ix + is * 0.5, gy2 + wave), Point::new(ix + is - pad, gy2));
                }),
            )
        }
        GrainDirection::Vertical => {
            let gx1 = ix + is * 0.34;
            let gx2 = ix + is * 0.67;
            (
                canvas::Path::new(|b| {
                    b.move_to(Point::new(gx1, iy + pad));
                    b.quadratic_curve_to(Point::new(gx1 - wave, iy + is * 0.5), Point::new(gx1, iy + is - pad));
                }),
                canvas::Path::new(|b| {
                    b.move_to(Point::new(gx2, iy + pad));
                    b.quadratic_curve_to(Point::new(gx2 + wave, iy + is * 0.5), Point::new(gx2, iy + is - pad));
                }),
            )
        }
        GrainDirection::Diagonal => (
            canvas::Path::new(|b| {
                b.move_to(Point::new(ix + pad, iy + is * 0.34));
                b.quadratic_curve_to(
                    Point::new(ix + is * 0.5, iy + is * 0.48),
                    Point::new(ix + is - pad, iy + is * 0.67),
                );
            }),
            canvas::Path::new(|b| {
                b.move_to(Point::new(ix + pad, iy + is * 0.66));
                b.quadratic_curve_to(
                    Point::new(ix + is * 0.45, iy + is * 0.80),
                    Point::new(ix + is - pad, iy + is - pad),
                );
            }),
        ),
    };
    frame.stroke(&g1, grain_warm);
    frame.stroke(&g2, grain_dark);

    // Carved wood knot dots on the primary grain fiber (color-blind redundancy).
    if texture_sig.knots > 0 {
        let knot_outer = with_alpha(darken(base_color, 0.42), 0.36 * base_color.a);
        let knot_inner = with_alpha(lighten(base_color, 0.28), 0.32 * base_color.a);
        let knot_radius = (is * 0.068).clamp(1.6, 2.8);
        let n = texture_sig.knots as f32;
        for k in 0..texture_sig.knots {
            let t = (k as f32 + 1.0) / (n + 1.0);
            let kp = match texture_sig.grain {
                GrainDirection::Horizontal => Point::new(ix + is * t, iy + is * 0.34),
                GrainDirection::Vertical => Point::new(ix + is * 0.34, iy + is * t),
                GrainDirection::Diagonal => Point::new(ix + pad + (is - pad * 2.0) * t, iy + is * (0.34 + 0.33 * t)),
            };
            frame.fill(&canvas::Path::circle(kp, knot_radius), knot_outer);
            frame.fill(&canvas::Path::circle(kp, knot_radius * 0.45), knot_inner);
        }
    }

    // Carved corner notch mark (color-blind redundancy for J and Filler).
    if texture_sig.notch != NotchPos::None {
        let notch_stroke = canvas::Stroke::default()
            .with_color(with_alpha(darken(base_color, 0.52), 0.68 * base_color.a))
            .with_width((size * 0.042).clamp(1.3, 2.0))
            .with_line_cap(canvas::LineCap::Round);
        let n = (is * 0.24).clamp(4.0, 9.0);
        match texture_sig.notch {
            NotchPos::None => {}
            NotchPos::TopLeft => {
                frame.stroke(
                    &canvas::Path::line(Point::new(ix + 3.0, iy + n), Point::new(ix + n, iy + 3.0)),
                    notch_stroke,
                );
            }
            NotchPos::BottomRight => {
                frame.stroke(
                    &canvas::Path::line(
                        Point::new(ix + is - n, iy + is - 3.0),
                        Point::new(ix + is - 3.0, iy + is - n),
                    ),
                    notch_stroke,
                );
            }
        }
    }
}

/// Internal single-cell matte wood renderer (isolated cell with all 4 outer seams).
fn draw_wood_cell_impl<F: CanvasTarget>(
    frame: &mut F,
    x: f32,
    y: f32,
    size: f32,
    base_color: Color,
    texture_sig: TextureSig,
) {
    draw_wood_cell_joined_impl(frame, x, y, size, base_color, texture_sig, CellJoins::default());
}

/// Rounded matte wood block cell with top-left chamfer highlight, subtle bottom depth edge,
/// organic curved wood grain, knots, and corner notch (preserving triple color-blind redundancy
/// with zero harsh plastic horizontal split and zero heap allocations per frame).
pub fn draw_wood_cell(
    frame: &mut canvas::Frame,
    x: f32,
    y: f32,
    size: f32,
    base_color: Color,
    texture_sig: TextureSig,
) {
    draw_wood_cell_impl(frame, x, y, size, base_color, texture_sig);
}

/// Draw a tactile carved dark-wood inlaid obstacle plug (`Board.blocked`) with a
/// rounded chamfered body, crisp 315° top-left highlight bevel, recessed inlay groove,
/// and centered brass/hardwood dowel dot — unmistakably non-playable vs empty slots
/// and distinct from colorful Morandi pieces.
fn draw_blocked_cell<F: CanvasTarget>(frame: &mut F, x: f32, y: f32, size: f32, mat: DesktopMaterial) {
    let p = palette_for_material(mat);
    let inset = (size * 0.035).clamp(1.2, 2.0);
    let ix = x + inset;
    let iy = y + inset;
    let is = (size - inset * 2.0).max(4.0);
    let rad = (is * 0.14).clamp(2.5, 5.5);
    let depth = (size * 0.038).clamp(1.0, 2.0);

    let (plug_fill, recess_fill, border_col, bevel_col, dowel_ring, dowel_fill, dowel_glint) = if mat.is_dark() {
        (
            darken(p.board_frame_edge, 0.42),
            darken(p.board_frame_edge, 0.56),
            with_alpha(p.board_frame, 0.72),
            with_alpha(lighten(p.board_frame, 0.22), 0.50),
            darken(p.board_frame_edge, 0.70),
            blend_color(p.accent_gold, p.board_frame, 0.30),
            with_alpha(lighten(p.accent_gold, 0.42), 0.65),
        )
    } else {
        (
            darken(p.board_frame_edge, 0.22),
            darken(p.board_frame_edge, 0.34),
            darken(p.board_frame_edge, 0.46),
            with_alpha(lighten(p.board_frame, 0.36), 0.58),
            darken(p.board_frame_edge, 0.54),
            blend_color(p.accent_gold, p.board_frame, 0.42),
            with_alpha(lighten(p.accent_gold, 0.48), 0.72),
        )
    };

    // Subtle bottom depth shadow lip.
    frame.fill(
        &rounded_rect_path(ix, iy + depth, is, is, rad),
        shadow_tint_for_material(mat, if mat.is_dark() { 0.48 } else { 0.26 }),
    );

    // Main carved dark-wood inlaid plug body.
    let plug_path = rounded_rect_path(ix, iy, is, is, rad);
    frame.fill(&plug_path, plug_fill);

    // Crisp top-left 315° highlight bevel along outer rim.
    let r_pad = rad * 0.85;
    if is > r_pad * 2.2 {
        frame.stroke(
            &canvas::Path::line(Point::new(ix + r_pad, iy + 1.2), Point::new(ix + is - r_pad, iy + 1.2)),
            canvas::Stroke::default()
                .with_color(bevel_col)
                .with_width(1.6)
                .with_line_cap(canvas::LineCap::Round),
        );
        frame.stroke(
            &canvas::Path::line(Point::new(ix + 1.2, iy + r_pad), Point::new(ix + 1.2, iy + is - r_pad)),
            canvas::Stroke::default()
                .with_color(with_alpha(bevel_col, bevel_col.a * 0.75))
                .with_width(1.3)
                .with_line_cap(canvas::LineCap::Round),
        );
    }

    // Outer chamfer border.
    frame.stroke(
        &plug_path,
        canvas::Stroke::default().with_color(border_col).with_width(1.3),
    );

    // Inner chamfered recessed wooden inlay bevel.
    let inner_inset = (is * 0.14).clamp(3.0, 6.0);
    let inner_s = (is - inner_inset * 2.0).max(2.0);
    let inner_path = rounded_rect_path(
        ix + inner_inset,
        iy + inner_inset,
        inner_s,
        inner_s,
        (rad * 0.6).max(1.5),
    );
    frame.fill(&inner_path, recess_fill);
    frame.stroke(
        &inner_path,
        canvas::Stroke::default()
            .with_color(with_alpha(border_col, 0.72))
            .with_width(1.0),
    );

    // Centered brass / hardwood dowel peg dot.
    let center = Point::new(ix + is * 0.5, iy + is * 0.5);
    let peg_r = (is * 0.115).clamp(2.4, 4.6);
    frame.fill(&canvas::Path::circle(center, peg_r + 1.0), dowel_ring);
    frame.fill(&canvas::Path::circle(center, peg_r), dowel_fill);
    frame.fill(
        &canvas::Path::circle(
            Point::new(center.x - peg_r * 0.28, center.y - peg_r * 0.28),
            (peg_r * 0.34).max(0.9),
        ),
        dowel_glint,
    );
}

// === Tiling Puzzle Centered Layout & Scene Rendering ===

/// Resolved centered transform mapping canonical Tiling space (`BOARD_OFFSET_X`, `CELL_SIZE`,
/// `tray_start_x`) into the live canvas viewport without clipping or dead voids.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(dead_code)] // Exported for Wave 2B (`ui-screens-ux-v04`) centered tiling canvas & hit-testing.
pub struct TilingSceneLayout {
    pub scale: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub board_origin: Point,
    pub board_size: Size,
    pub tray_origin: Point,
    pub tray_size: Size,
}

#[allow(dead_code)] // Exported for Wave 2B (`ui-screens-ux-v04`) centered tiling input transform.
impl TilingSceneLayout {
    /// Convert a canvas-local pixel coordinate into canonical Tiling coordinate space.
    pub fn canvas_to_tiling(&self, p: Point) -> Point {
        Point::new((p.x - self.offset_x) / self.scale, (p.y - self.offset_y) / self.scale)
    }

    /// Convert a canonical Tiling coordinate into canvas-local pixel space.
    pub fn tiling_to_canvas(&self, p: Point) -> Point {
        Point::new(p.x * self.scale + self.offset_x, p.y * self.scale + self.offset_y)
    }
}

/// Compute a centered, balanced workbench layout for Tiling's board + recessed tray inside `bounds`.
#[allow(dead_code)] // Exported for Wave 2B (`ui-screens-ux-v04`) centered tiling scene & hit-testing.
pub fn compute_tiling_scene_layout(board: &Board, tray_blocks: &[(usize, Block)], bounds: Size) -> TilingSceneLayout {
    let board_w = board.active_cols.max(1) as f32 * CELL_SIZE;
    let board_h = board.rows.max(1) as f32 * CELL_SIZE;
    let tray_x = BOARD_OFFSET_X + board_w + TRAY_OFFSET_X;
    let tray_w = TRAY_COL_WIDTH * TRAY_COLUMNS as f32;
    let layout = compute_tray_layout(tray_blocks, tray_x);
    let min_tray_h = board_h + 20.0;
    let tray_h = compute_tray_panel_height(&layout, tray_blocks, min_tray_h);

    let panel_pad = 12.0;
    let min_x = BOARD_OFFSET_X - panel_pad;
    let max_x = tray_x + tray_w + panel_pad;
    let min_y = BOARD_OFFSET_Y - panel_pad;
    let max_y = (BOARD_OFFSET_Y + board_h + panel_pad).max(BOARD_OFFSET_Y - 10.0 + tray_h + panel_pad);
    let content_w = (max_x - min_x).max(1.0);
    let content_h = (max_y - min_y).max(1.0);

    let margin_x = (bounds.width * 0.03).clamp(8.0, 24.0);
    let margin_y = (bounds.height * 0.03).clamp(8.0, 24.0);
    let avail_w = (bounds.width - margin_x * 2.0).max(64.0);
    let avail_h = (bounds.height - margin_y * 2.0).max(64.0);

    let scale = (avail_w / content_w).min(avail_h / content_h).clamp(0.45, 1.0);
    let scaled_w = content_w * scale;
    let scaled_h = content_h * scale;
    let target_left = (bounds.width - scaled_w) * 0.5;
    let target_top = (bounds.height - scaled_h) * 0.5;
    let offset_x = target_left - min_x * scale;
    let offset_y = target_top - min_y * scale;

    TilingSceneLayout {
        scale,
        offset_x,
        offset_y,
        board_origin: Point::new(BOARD_OFFSET_X * scale + offset_x, BOARD_OFFSET_Y * scale + offset_y),
        board_size: Size::new(board_w * scale, board_h * scale),
        tray_origin: Point::new(tray_x * scale + offset_x, (BOARD_OFFSET_Y - 10.0) * scale + offset_y),
        tray_size: Size::new(tray_w * scale, tray_h * scale),
    }
}

/// Internal material-aware Tiling workbench renderer shared across all public entrypoints.
#[allow(clippy::too_many_arguments)]
fn draw_tiling_scene_impl<F: CanvasTarget>(
    frame: &mut F,
    board: &Board,
    tray_blocks: &[(usize, Block)],
    state: &TilingCanvasState,
    dragging: Option<&DragState>,
    hint: Option<&HintHighlight>,
    creative: Option<&CreativePattern>,
    custom_target_cells: Option<&[(usize, usize)]>,
    place_anim: Option<&PlaceAnimation>,
    win_anim: Option<&WinAnimation>,
    starter_guide: Option<&[(usize, usize)]>,
    selected_block: Option<usize>,
    tray_label: Option<(&str, iced::Font)>,
    elapsed_secs: f64,
    mat: DesktopMaterial,
) -> TilingSceneLayout {
    let layout = compute_tiling_scene_layout(board, tray_blocks, frame.size());
    let board_w = board.active_cols as f32 * CELL_SIZE;
    let board_h = board.rows as f32 * CELL_SIZE;
    let tray_x = BOARD_OFFSET_X + board_w + TRAY_OFFSET_X;

    frame.with_save(|frame| {
        frame.translate(Vector::new(layout.offset_x, layout.offset_y));
        frame.scale(layout.scale);

        draw_wood_panel_impl(frame, BOARD_OFFSET_X, BOARD_OFFSET_Y, board_w, board_h, mat);
        draw_board_cells_impl(frame, board, mat);
        if creative.is_some() {
            draw_creative_pattern_impl(frame, board, creative, mat);
        } else if let Some(target_cells) = custom_target_cells {
            draw_target_cells_overlay_impl(frame, target_cells, Some(board), mat);
        }
        draw_grid_lines_impl(frame, board, mat);

        if let Some(ghost_cells) = starter_guide {
            draw_starter_guide_overlay(frame, ghost_cells, board, elapsed_secs, mat);
        }

        draw_invalid_flash_impl(frame, state, board, mat);
        draw_place_animation_impl(frame, board, place_anim, mat);

        if let Some(hint) = hint {
            draw_hint_highlight_impl(frame, hint, mat);
        }

        if let Some(sel_id) = selected_block {
            draw_selected_board_block_halo(frame, board, sel_id, mat);
        }

        draw_tray_impl(frame, board, tray_blocks, hint, tray_label, tray_x, selected_block, mat);
        let selected_tray_block =
            selected_block.and_then(|sid| tray_blocks.iter().find(|(bid, _)| *bid == sid).map(|(_, blk)| blk));
        draw_drag_preview_impl(frame, board, dragging, state.hover_pos, selected_tray_block, mat);
        draw_win_feedback_impl(frame, board, win_anim, mat);
    });

    layout
}

/// Draw the complete centered Tiling workbench parameterized by `DesktopMaterial` and explicit
/// scene components (supports obstacle boards, creative patterns, hints, animations, and starter guides).
#[allow(dead_code, clippy::too_many_arguments)]
pub fn draw_tiling_scene_material(
    frame: &mut canvas::Frame,
    board: &Board,
    tray_blocks: &[(usize, Block)],
    state: &TilingCanvasState,
    dragging: Option<&DragState>,
    hint: Option<&HintHighlight>,
    creative: Option<&CreativePattern>,
    place_anim: Option<&PlaceAnimation>,
    win_anim: Option<&WinAnimation>,
    starter_guide: Option<&[(usize, usize)]>,
    selected_block: Option<usize>,
    mat: DesktopMaterial,
) -> TilingSceneLayout {
    draw_tiling_scene_impl(
        frame,
        board,
        tray_blocks,
        state,
        dragging,
        hint,
        creative,
        None,
        place_anim,
        win_anim,
        starter_guide,
        selected_block,
        None,
        0.55,
        mat,
    )
}

/// Internal `CanvasTarget` implementation backing `draw_tiling_scene_for_material`
/// so headless tests exercise custom blueprint silhouette overlays directly.
fn draw_tiling_scene_for_material_impl<F: CanvasTarget>(
    frame: &mut F,
    tiling: &TilingState,
    canvas_state: &TilingCanvasState,
    meta: &MetaState,
    mat: DesktopMaterial,
    starter_ghost: Option<&[(usize, usize)]>,
    selected_block: Option<usize>,
) -> TilingSceneLayout {
    let label = I18n::t(&meta.language, I18nKey::Tray);
    let font = cjk_font(meta.cjk_available);
    let custom_targets = if tiling.creative_pattern.is_none() {
        tiling.custom_blueprint.as_ref().map(|bp| bp.cells.as_slice())
    } else {
        None
    };
    draw_tiling_scene_impl(
        frame,
        &tiling.board,
        &tiling.tray_blocks,
        canvas_state,
        tiling.dragging.as_ref(),
        tiling.hint_highlight.as_ref(),
        tiling.creative_pattern.as_ref(),
        custom_targets,
        tiling.place_anim.as_ref(),
        tiling.win_anim.as_ref(),
        starter_ghost,
        selected_block,
        Some((label, font)),
        tiling.elapsed_secs,
        mat,
    )
}

/// Draw the complete centered Tiling workbench from `&TilingState` and `&MetaState` with
/// localized Tray header, live starter-guide pulse, and custom blueprint silhouette
/// target overlay, parameterized by `DesktopMaterial`.
#[allow(dead_code)]
pub fn draw_tiling_scene_for_material(
    frame: &mut canvas::Frame,
    tiling: &TilingState,
    canvas_state: &TilingCanvasState,
    meta: &MetaState,
    mat: DesktopMaterial,
    starter_ghost: Option<&[(usize, usize)]>,
    selected_block: Option<usize>,
) -> TilingSceneLayout {
    draw_tiling_scene_for_material_impl(frame, tiling, canvas_state, meta, mat, starter_ghost, selected_block)
}

/// Draw the complete centered Tiling workbench in legacy `ThemeMode` (`Sunlit` / `Walnut`).
#[allow(dead_code)] // Exported for Wave 2B (`ui-screens-ux-v04`) Tiling screen.
pub fn draw_tiling_scene_themed(
    frame: &mut canvas::Frame,
    tiling: &TilingState,
    canvas_state: &TilingCanvasState,
    meta: &MetaState,
    mode: ThemeMode,
    starter_ghost: Option<&[(usize, usize)]>,
    selected_block: Option<usize>,
) -> TilingSceneLayout {
    draw_tiling_scene_for_material(
        frame,
        tiling,
        canvas_state,
        meta,
        material_for_theme_mode(mode),
        starter_ghost,
        selected_block,
    )
}

/// Draw a gentle pulsing golden dashed outline on the board showing where the first piece fits
/// (zero-text self-teaching starter cue). Cleanly skips permanent obstacle cells (`Board.blocked`).
fn draw_starter_guide_overlay<F: CanvasTarget>(
    frame: &mut F,
    cells: &[(usize, usize)],
    board: &Board,
    elapsed_secs: f64,
    mat: DesktopMaterial,
) {
    if cells.is_empty() {
        return;
    }
    let p = palette_for_material(mat);
    let pulse = 0.72 + 0.28 * (elapsed_secs as f32 * 2.8).sin().abs();
    let fill = with_alpha(p.accent_gold, 0.16 * pulse);
    let dash_stroke = canvas::Stroke {
        style: canvas::Style::Solid(with_alpha(p.accent_gold, 0.88 * pulse)),
        width: 2.3,
        line_cap: canvas::LineCap::Round,
        line_join: canvas::LineJoin::Round,
        line_dash: canvas::LineDash {
            segments: &[6.0, 4.0],
            offset: 0,
        },
    };
    let dot_color = with_alpha(p.accent_gold, 0.65 * pulse);

    for &(r, c) in cells {
        if r >= board.rows || c >= board.active_cols || board.is_blocked(r, c) || board.grid[r][c].is_some() {
            continue;
        }
        let x = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
        let y = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
        let cell_path = rounded_rect_path(x + 3.0, y + 3.0, CELL_SIZE - 6.0, CELL_SIZE - 6.0, 6.0);
        frame.fill(&cell_path, fill);
        frame.stroke(&cell_path, dash_stroke);
        frame.fill(
            &canvas::Path::circle(Point::new(x + CELL_SIZE * 0.5, y + CELL_SIZE * 0.5), 3.0),
            dot_color,
        );
    }
}

/// Draw a warm golden selection halo around a placed board block when it is selected for Rotate/Flip.
fn draw_selected_board_block_halo<F: CanvasTarget>(
    frame: &mut F,
    board: &Board,
    block_id: usize,
    mat: DesktopMaterial,
) {
    let Some(pb) = board.placed_blocks.iter().find(|pb| pb.block_id == block_id) else {
        return;
    };
    let p = palette_for_material(mat);
    let glow = with_alpha(p.accent_gold, 0.22);
    let ring = canvas::Stroke::default()
        .with_color(with_alpha(p.accent_gold, 0.92))
        .with_width(2.5)
        .with_line_join(canvas::LineJoin::Round);
    for &(dr, dc) in &pb.block.cells {
        let r = pb.origin.row as i8 + dr;
        let c = pb.origin.col as i8 + dc;
        if r >= 0 && c >= 0 {
            let x = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
            let y = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
            let halo = rounded_rect_path(x + 1.5, y + 1.5, CELL_SIZE - 3.0, CELL_SIZE - 3.0, 6.0);
            frame.fill(&halo, glow);
            frame.stroke(&halo, ring);
        }
    }
}

/// Internal material-aware board cell renderer (carved obstacle pegs, placed Morandi wood
/// pieces, and hand-milled recessed empty slots).
fn draw_board_cells_impl<F: CanvasTarget>(frame: &mut F, board: &Board, mat: DesktopMaterial) {
    let p = palette_for_material(mat);
    let groove_shadow = canvas::Stroke::default()
        .with_color(shadow_tint_for_material(mat, if mat.is_dark() { 0.34 } else { 0.14 }))
        .with_width(1.1)
        .with_line_cap(canvas::LineCap::Round);
    let groove_light = canvas::Stroke::default()
        .with_color(with_alpha(lighten(p.cell_slot, 0.24), 0.42))
        .with_width(1.0)
        .with_line_cap(canvas::LineCap::Round);

    for r in 0..board.rows {
        for c in 0..board.active_cols {
            let x = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
            let y = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
            if board.is_blocked(r, c) {
                draw_blocked_cell(frame, x, y, CELL_SIZE, mat);
                continue;
            }
            match board.grid[r][c] {
                Some(block_id) => {
                    if let Some(pb) = board.placed_blocks.iter().find(|pb| pb.block_id == block_id) {
                        let color = morandi_block_color(pb.block.block_type);
                        let joins = board_cell_joins(board, r, c, block_id);
                        draw_wood_cell_joined_impl(
                            frame,
                            x,
                            y,
                            CELL_SIZE,
                            color,
                            Block::texture_sig(pb.block.block_type),
                            joins,
                        );
                    }
                }
                None => {
                    // Subtle carved recessed slot groove.
                    let pad = 2.0;
                    let slot_s = CELL_SIZE - pad * 2.0;
                    let slot = rounded_rect_path(x + pad, y + pad, slot_s, slot_s, 4.5);
                    frame.fill(&slot, p.cell_slot);
                    frame.stroke(
                        &canvas::Path::line(
                            Point::new(x + pad + 4.0, y + pad + 0.8),
                            Point::new(x + pad + slot_s - 4.0, y + pad + 0.8),
                        ),
                        groove_shadow,
                    );
                    frame.stroke(
                        &canvas::Path::line(
                            Point::new(x + pad + 4.0, y + pad + slot_s - 0.8),
                            Point::new(x + pad + slot_s - 4.0, y + pad + slot_s - 0.8),
                        ),
                        groove_light,
                    );
                }
            }
        }
    }
}

/// Draw board cells (carved inlaid wooden obstacle pegs, matte Morandi wooden blocks,
/// and hand-milled recessed empty slots) parameterized by `DesktopMaterial`.
pub fn draw_board_cells_material(frame: &mut canvas::Frame, board: &Board, mat: DesktopMaterial) {
    draw_board_cells_impl(frame, board, mat);
}

/// Draw board cells in legacy `ThemeMode`.
pub fn draw_board_cells_themed(frame: &mut canvas::Frame, board: &Board, mode: ThemeMode) {
    draw_board_cells_material(frame, board, material_for_theme_mode(mode));
}

/// Default `Sunlit` board cell renderer.
pub fn draw_board_cells(frame: &mut canvas::Frame, board: &Board) {
    draw_board_cells_themed(frame, board, ThemeMode::Sunlit);
}

/// Internal material-aware grid divider groove renderer (cleanly skips dividers adjacent to
/// carved obstacle cells so blocked plugs sit flush in the board).
fn draw_grid_lines_impl<F: CanvasTarget>(frame: &mut F, board: &Board, mat: DesktopMaterial) {
    let p = palette_for_material(mat);
    let stroke = canvas::Stroke::default()
        .with_color(with_alpha(p.board_frame_edge, if mat.is_dark() { 0.36 } else { 0.24 }))
        .with_width(0.75);

    for r in 1..board.rows {
        let y = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
        for c in 0..board.active_cols {
            if board.is_blocked(r - 1, c) || board.is_blocked(r, c) {
                continue;
            }
            // Skip internal dividers inside the same placed polyomino (P3 Gestalt continuity).
            if board.grid[r - 1][c].is_some() && board.grid[r - 1][c] == board.grid[r][c] {
                continue;
            }
            let x0 = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
            frame.stroke(
                &canvas::Path::line(Point::new(x0, y), Point::new(x0 + CELL_SIZE, y)),
                stroke,
            );
        }
    }

    for c in 1..board.active_cols {
        let x = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
        for r in 0..board.rows {
            if board.is_blocked(r, c - 1) || board.is_blocked(r, c) {
                continue;
            }
            if board.grid[r][c - 1].is_some() && board.grid[r][c - 1] == board.grid[r][c] {
                continue;
            }
            let y0 = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
            frame.stroke(
                &canvas::Path::line(Point::new(x, y0), Point::new(x, y0 + CELL_SIZE)),
                stroke,
            );
        }
    }
}

/// Draw subtle recessed grid divider grooves across playable board cells parameterized by `DesktopMaterial`.
pub fn draw_grid_lines_material(frame: &mut canvas::Frame, board: &Board, mat: DesktopMaterial) {
    draw_grid_lines_impl(frame, board, mat);
}

/// Draw subtle recessed grid divider grooves across the active board area.
pub fn draw_grid_lines_themed(frame: &mut canvas::Frame, board: &Board, mode: ThemeMode) {
    draw_grid_lines_material(frame, board, material_for_theme_mode(mode));
}

/// Default `Sunlit` board grid lines.
pub fn draw_grid_lines(frame: &mut canvas::Frame, board: &Board) {
    draw_grid_lines_themed(frame, board, ThemeMode::Sunlit);
}

/// Internal transient terracotta flash over invalid placement cells.
fn draw_invalid_flash_impl<F: CanvasTarget>(
    frame: &mut F,
    state: &TilingCanvasState,
    board: &Board,
    mat: DesktopMaterial,
) {
    if state.invalid_flash_remaining > 0 {
        let p = palette_for_material(mat);
        let alpha = (state.invalid_flash_remaining as f32 / INVALID_FLASH_FRAMES as f32) * 0.42;
        let flash_color = with_alpha(p.accent_alert, alpha);
        let border = canvas::Stroke::default()
            .with_color(with_alpha(p.accent_alert, (alpha * 1.8).min(0.90)))
            .with_width(2.0);
        for &(r, c) in &state.invalid_cells {
            if r < board.rows && c < board.active_cols {
                let x = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
                let y = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
                let cell = rounded_rect_path(x + 2.0, y + 2.0, CELL_SIZE - 4.0, CELL_SIZE - 4.0, 5.0);
                frame.fill(&cell, flash_color);
                frame.stroke(&cell, border);
            }
        }
    }
}

/// Draw transient terracotta flash over invalid placement cells.
pub fn draw_invalid_flash_themed(frame: &mut canvas::Frame, state: &TilingCanvasState, board: &Board, mode: ThemeMode) {
    draw_invalid_flash_impl(frame, state, board, material_for_theme_mode(mode));
}

/// Default `Sunlit` invalid placement flash.
pub fn draw_invalid_flash(frame: &mut canvas::Frame, state: &TilingCanvasState, board: &Board) {
    draw_invalid_flash_themed(frame, state, board, ThemeMode::Sunlit);
}

/// Internal tiered hint highlight renderer on the board.
fn draw_hint_highlight_impl<F: CanvasTarget>(frame: &mut F, hint: &HintHighlight, mat: DesktopMaterial) {
    let p = palette_for_material(mat);
    match hint {
        HintHighlight::Nudge { cells } => {
            let fill = with_alpha(p.accent_gold, 0.24);
            let border = canvas::Stroke::default()
                .with_color(with_alpha(p.accent_gold, 0.88))
                .with_width(2.2);
            for cell in cells {
                let x = BOARD_OFFSET_X + cell.col as f32 * CELL_SIZE;
                let y = BOARD_OFFSET_Y + cell.row as f32 * CELL_SIZE;
                let rect = rounded_rect_path(x + 2.0, y + 2.0, CELL_SIZE - 4.0, CELL_SIZE - 4.0, 6.0);
                frame.fill(&rect, fill);
                frame.stroke(&rect, border);
            }
        }
        HintHighlight::Direction { .. } => {
            // Highlighted in `draw_tray_impl`.
        }
        HintHighlight::Exact { block, origin, .. } => {
            let base_color = morandi_block_color(block.block_type);
            let hint_color = with_alpha(base_color, 0.50);
            let hint_border = canvas::Stroke::default()
                .with_color(with_alpha(p.accent_sage, 0.92))
                .with_width(2.4);
            for &(dr, dc) in &block.cells {
                let r = origin.row as i8 + dr;
                let c = origin.col as i8 + dc;
                if r >= 0 && c >= 0 {
                    let x = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
                    let y = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
                    let rect = rounded_rect_path(x + 2.0, y + 2.0, CELL_SIZE - 4.0, CELL_SIZE - 4.0, 5.5);
                    frame.fill(&rect, hint_color);
                    frame.stroke(&rect, hint_border);
                }
            }
        }
    }
}

/// Draw tiered hint highlights on the board (L1 warm gold region glow, L3 exact Morandi preview).
pub fn draw_hint_highlight_themed(frame: &mut canvas::Frame, hint: &HintHighlight, mode: ThemeMode) {
    draw_hint_highlight_impl(frame, hint, material_for_theme_mode(mode));
}

/// Default `Sunlit` hint highlight.
pub fn draw_hint_highlight(frame: &mut canvas::Frame, hint: &HintHighlight) {
    draw_hint_highlight_themed(frame, hint, ThemeMode::Sunlit);
}

/// Draw a clamped board snap silhouette with explicit terracotta `×` collision markers (P3).
fn draw_snap_silhouette_impl<F: CanvasTarget>(
    frame: &mut F,
    board: &Board,
    block: &Block,
    origin: crate::games::tiling::BoardPos,
    valid: bool,
    mat: DesktopMaterial,
) {
    let p = palette_for_material(mat);
    let base_color = morandi_block_color(block.block_type);
    let valid_fill = with_alpha(base_color, 0.36);
    let valid_stroke = canvas::Stroke::default()
        .with_color(with_alpha(p.accent_sage, 0.88))
        .with_width(1.9);
    let invalid_clear_fill = with_alpha(p.accent_alert, 0.18);
    let invalid_hit_fill = with_alpha(p.accent_alert, 0.36);
    let invalid_stroke = canvas::Stroke::default()
        .with_color(with_alpha(p.accent_alert, 0.86))
        .with_width(1.9);
    let cross_stroke = canvas::Stroke::default()
        .with_color(with_alpha(p.accent_alert, 0.96))
        .with_width(2.4)
        .with_line_cap(canvas::LineCap::Round);

    for &(dr, dc) in &block.cells {
        let r = origin.row as i32 + dr as i32;
        let c = origin.col as i32 + dc as i32;
        if r < 0 || c < 0 || r >= board.rows as i32 || c >= board.active_cols as i32 {
            continue;
        }
        let (ru, cu) = (r as usize, c as usize);
        let x = BOARD_OFFSET_X + cu as f32 * CELL_SIZE;
        let y = BOARD_OFFSET_Y + ru as f32 * CELL_SIZE;
        let cell = rounded_rect_path(x + 2.0, y + 2.0, CELL_SIZE - 4.0, CELL_SIZE - 4.0, 5.5);
        if valid {
            frame.fill(&cell, valid_fill);
            frame.stroke(&cell, valid_stroke);
        } else {
            let collides = board.is_blocked(ru, cu) || board.grid[ru][cu].is_some();
            frame.fill(&cell, if collides { invalid_hit_fill } else { invalid_clear_fill });
            frame.stroke(&cell, invalid_stroke);
            if collides {
                let m = CELL_SIZE * 0.28;
                frame.stroke(
                    &canvas::Path::line(
                        Point::new(x + m, y + m),
                        Point::new(x + CELL_SIZE - m, y + CELL_SIZE - m),
                    ),
                    cross_stroke,
                );
                frame.stroke(
                    &canvas::Path::line(
                        Point::new(x + CELL_SIZE - m, y + m),
                        Point::new(x + m, y + CELL_SIZE - m),
                    ),
                    cross_stroke,
                );
            }
        }
    }
}

/// Internal board snap preview (active drag OR selected-piece board hover) and dragged matte
/// Morandi block following cursor.
fn draw_drag_preview_impl<F: CanvasTarget>(
    frame: &mut F,
    board: &Board,
    dragging: Option<&DragState>,
    hover_pos: Option<(f32, f32)>,
    selected_tray_block: Option<&Block>,
    mat: DesktopMaterial,
) {
    if let Some(drag) = dragging {
        if let Some(snap) = drag.snap_pos {
            let valid = board.is_valid_placement(&drag.block, snap);
            draw_snap_silhouette_impl(frame, board, &drag.block, snap, valid, mat);
        }

        // Lifted wooden block following cursor with deeper soft tabletop shadow and fused joins.
        let block_color = morandi_block_color(drag.block.block_type);
        let drag_color = with_alpha(block_color, 0.90);
        let min_r = drag.block.cells.iter().map(|c| c.0).min().unwrap_or(0) as f32;
        let max_r = drag.block.cells.iter().map(|c| c.0).max().unwrap_or(0) as f32;
        let min_c = drag.block.cells.iter().map(|c| c.1).min().unwrap_or(0) as f32;
        let max_c = drag.block.cells.iter().map(|c| c.1).max().unwrap_or(0) as f32;
        let bw = (max_c - min_c + 1.0) * CELL_SIZE;
        let bh = (max_r - min_r + 1.0) * CELL_SIZE;
        let base_x = drag.cursor_pos.0 - bw / 2.0;
        let base_y = drag.cursor_pos.1 - bh / 2.0;

        let shadow_color = shadow_tint_for_material(mat, if mat.is_dark() { 0.40 } else { 0.22 });
        for &(dr, dc) in &drag.block.cells {
            let x = base_x + (dc as f32 - min_c) * CELL_SIZE + 4.0;
            let y = base_y + (dr as f32 - min_r) * CELL_SIZE + 6.0;
            frame.fill(
                &rounded_rect_path(x + 1.5, y + 1.5, CELL_SIZE - 3.0, CELL_SIZE - 3.0, 6.0),
                shadow_color,
            );
        }
        let sig = Block::texture_sig(drag.block.block_type);
        for &(dr, dc) in &drag.block.cells {
            let x = base_x + (dc as f32 - min_c) * CELL_SIZE;
            let y = base_y + (dr as f32 - min_r) * CELL_SIZE;
            let joins = block_cell_joins(&drag.block.cells, dr, dc);
            draw_wood_cell_joined_impl(frame, x, y, CELL_SIZE, drag_color, sig, joins);
        }
    } else if let (Some(block), Some((hx, hy))) = (selected_tray_block, hover_pos) {
        let bx = hx - BOARD_OFFSET_X;
        let by = hy - BOARD_OFFSET_Y;
        let board_w = board.active_cols as f32 * CELL_SIZE;
        let board_h = board.rows as f32 * CELL_SIZE;
        if bx >= 0.0 && by >= 0.0 && bx < board_w && by < board_h {
            let tc = (bx / CELL_SIZE) as usize;
            let tr = (by / CELL_SIZE) as usize;
            if tr < board.rows && tc < board.active_cols {
                let snap = board.resolve_magnetic_snap(block, tr, tc, true);
                draw_snap_silhouette_impl(frame, board, block, snap.origin, snap.valid, mat);
            }
        }
    }
}

/// Draw the board snap preview and dragged matte Morandi block following the cursor.
pub fn draw_drag_preview_themed(frame: &mut canvas::Frame, tiling: &TilingState, mode: ThemeMode) {
    draw_drag_preview_impl(
        frame,
        &tiling.board,
        tiling.dragging.as_ref(),
        None,
        None,
        material_for_theme_mode(mode),
    );
}

/// Default `Sunlit` drag preview.
pub fn draw_drag_preview(frame: &mut canvas::Frame, tiling: &TilingState) {
    draw_drag_preview_themed(frame, tiling, ThemeMode::Sunlit);
}

/// Compute the tray wood panel height dynamically from laid-out tray blocks
/// so all blocks (including rotated tall pieces) stay inside the tray frame.
fn compute_tray_panel_height(layout: &[(usize, f32, f32)], tray_blocks: &[(usize, Block)], min_height: f32) -> f32 {
    let panel_y = BOARD_OFFSET_Y - 10.0;
    let bottom_pad = 14.0;
    let content_bottom = layout
        .iter()
        .filter_map(|(id, _bx, by)| {
            tray_blocks.iter().find(|(bid, _)| bid == id).map(|(_, block)| {
                let max_row = block.cells.iter().map(|c| c.0).max().unwrap_or(0) as f32;
                by + (max_row + 1.0) * TRAY_CELL_SIZE
            })
        })
        .fold(panel_y + min_height, |acc, b| acc.max(b + bottom_pad));
    (content_bottom - panel_y).max(min_height)
}

/// Internal multi-column recessed wooden piece tray renderer.
#[allow(clippy::too_many_arguments)]
fn draw_tray_impl<F: CanvasTarget>(
    frame: &mut F,
    board: &Board,
    tray_blocks: &[(usize, Block)],
    hint: Option<&HintHighlight>,
    tray_label: Option<(&str, iced::Font)>,
    tray_start_x: f32,
    selected_block: Option<usize>,
    mat: DesktopMaterial,
) {
    let p = palette_for_material(mat);
    let layout = compute_tray_layout(tray_blocks, tray_start_x);
    let tray_w = TRAY_COL_WIDTH * TRAY_COLUMNS as f32;
    let min_tray_h = board.rows as f32 * CELL_SIZE + 20.0;
    let tray_h = compute_tray_panel_height(&layout, tray_blocks, min_tray_h);

    // Carved rounded wooden tray well.
    draw_wood_panel_impl(
        frame,
        tray_start_x - 4.0,
        BOARD_OFFSET_Y - 6.0,
        tray_w + 8.0,
        tray_h - 4.0,
        mat,
    );

    // Tray header label (or carved wooden grip rail when rendered without MetaState).
    if let Some((label, font)) = tray_label {
        frame.fill_text(canvas::Text {
            content: label.to_string(),
            position: Point::new(tray_start_x + 4.0, BOARD_OFFSET_Y - 1.0),
            color: p.ink_secondary,
            size: iced::Pixels(13.0),
            font,
            ..canvas::Text::default()
        });
    } else {
        let grip_w = 56.0;
        let grip_x = tray_start_x + (tray_w - grip_w) * 0.5;
        let grip_y = BOARD_OFFSET_Y + 4.0;
        frame.fill(
            &rounded_rect_path(grip_x, grip_y, grip_w, 4.5, 2.2),
            with_alpha(p.board_frame_edge, 0.36),
        );
        frame.fill(
            &canvas::Path::circle(Point::new(tray_start_x + tray_w * 0.5, grip_y + 2.25), 1.6),
            with_alpha(p.accent_gold, 0.65),
        );
    }

    let dir_target = match hint {
        Some(HintHighlight::Direction { block_id, .. }) => Some(*block_id),
        _ => None,
    };

    for (id, bx, by) in &layout {
        if let Some((_, block)) = tray_blocks.iter().find(|(bid, _)| bid == id) {
            let min_r = block.cells.iter().map(|c| c.0).min().unwrap_or(0) as f32;
            let max_r = block.cells.iter().map(|c| c.0).max().unwrap_or(0) as f32;
            let min_c = block.cells.iter().map(|c| c.1).min().unwrap_or(0) as f32;
            let max_c = block.cells.iter().map(|c| c.1).max().unwrap_or(0) as f32;
            let rx = bx + min_c * TRAY_CELL_SIZE - 4.0;
            let ry = by + min_r * TRAY_CELL_SIZE - 4.0;
            let rw = (max_c - min_c + 1.0) * TRAY_CELL_SIZE + 8.0;
            let rh = (max_r - min_r + 1.0) * TRAY_CELL_SIZE + 8.0;

            // Recessed wooden resting pad beneath each tray piece.
            let slot_path = rounded_rect_path(rx, ry, rw, rh, 6.0);
            frame.fill(&slot_path, with_alpha(p.cell_slot, 0.72));
            frame.stroke(
                &slot_path,
                canvas::Stroke::default()
                    .with_color(with_alpha(p.board_frame_edge, 0.28))
                    .with_width(1.0),
            );

            // Warm amber selection halo when this piece is targeted by Rotate/Flip buttons.
            if selected_block == Some(*id) {
                let halo_path = rounded_rect_path(rx - 2.5, ry - 2.5, rw + 5.0, rh + 5.0, 8.0);
                frame.fill(&halo_path, with_alpha(p.accent_gold, 0.22));
                frame.stroke(
                    &halo_path,
                    canvas::Stroke::default()
                        .with_color(with_alpha(p.accent_gold, 0.95))
                        .with_width(2.4),
                );
            }

            let color = morandi_block_color(block.block_type);
            let sig = Block::texture_sig(block.block_type);
            for &(r, c) in &block.cells {
                let x = bx + c as f32 * TRAY_CELL_SIZE;
                let y = by + r as f32 * TRAY_CELL_SIZE;
                let joins = block_cell_joins(&block.cells, r, c);
                draw_wood_cell_joined_impl(frame, x, y, TRAY_CELL_SIZE, color, sig, joins);
            }

            if Some(*id) == dir_target {
                let ring_path = rounded_rect_path(rx - 1.5, ry - 1.5, rw + 3.0, rh + 3.0, 7.5);
                let ring = canvas::Stroke::default().with_color(p.accent_gold).with_width(2.6);
                frame.stroke(&ring_path, ring);
            }
        }
    }
}

/// Draw the multi-column recessed wooden piece tray with individual slot grooves,
/// L2 direction hint ring, and warm amber halo around `selected_block`.
pub fn draw_tray_themed(
    frame: &mut canvas::Frame,
    tiling: &TilingState,
    meta: &MetaState,
    tray_start_x: f32,
    selected_block: Option<usize>,
    mode: ThemeMode,
) {
    let label = I18n::t(&meta.language, I18nKey::Tray);
    let font = cjk_font(meta.cjk_available);
    draw_tray_impl(
        frame,
        &tiling.board,
        &tiling.tray_blocks,
        tiling.hint_highlight.as_ref(),
        Some((label, font)),
        tray_start_x,
        selected_block,
        material_for_theme_mode(mode),
    );
}

/// Default `Sunlit` tray renderer.
pub fn draw_tray(frame: &mut canvas::Frame, tiling: &TilingState, meta: &MetaState, tray_start_x: f32) {
    draw_tray_themed(frame, tiling, meta, tray_start_x, None, ThemeMode::Sunlit);
}

/// Internal target cell outline renderer for the active creative pattern.
fn draw_creative_pattern_impl<F: CanvasTarget>(
    frame: &mut F,
    board: &Board,
    creative: Option<&CreativePattern>,
    mat: DesktopMaterial,
) {
    let p = palette_for_material(mat);
    if let Some(pattern) = creative {
        let targets = pattern.target_cells();
        let fill_color = with_alpha(p.accent_sage, 0.24);
        let border_stroke = canvas::Stroke::default()
            .with_color(with_alpha(p.accent_sage, 0.68))
            .with_width(1.6);
        for &(r, c) in &targets {
            if r < board.rows && c < board.active_cols && !board.is_blocked(r, c) && board.grid[r][c].is_none() {
                let x = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
                let y = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
                let cell = rounded_rect_path(x + 2.5, y + 2.5, CELL_SIZE - 5.0, CELL_SIZE - 5.0, 5.0);
                frame.fill(&cell, fill_color);
                frame.stroke(&cell, border_stroke);
            }
        }
    }
}

/// Draw target cell outlines for the active creative pattern.
pub fn draw_creative_pattern_themed(frame: &mut canvas::Frame, tiling: &TilingState, mode: ThemeMode) {
    draw_creative_pattern_impl(
        frame,
        &tiling.board,
        tiling.creative_pattern.as_ref(),
        material_for_theme_mode(mode),
    );
}

/// Default `Sunlit` creative pattern target overlay.
pub fn draw_creative_pattern(frame: &mut canvas::Frame, tiling: &TilingState) {
    draw_creative_pattern_themed(frame, tiling, ThemeMode::Sunlit);
}

/// Internal golden silhouette target cell overlay renderer (e.g. user-authored
/// `CustomBlueprint`). Skips out-of-bounds, permanently blocked, and already-filled
/// cells when `board` is provided.
fn draw_target_cells_overlay_impl<F: CanvasTarget>(
    frame: &mut F,
    cells: &[(usize, usize)],
    board: Option<&Board>,
    mat: DesktopMaterial,
) {
    if cells.is_empty() {
        return;
    }
    let p = palette_for_material(mat);
    let fill_color = with_alpha(p.accent_gold, if mat.is_dark() { 0.24 } else { 0.22 });
    let border_stroke = canvas::Stroke::default()
        .with_color(with_alpha(p.accent_gold, 0.78))
        .with_width(1.8);
    let perimeter_stroke = canvas::Stroke::default()
        .with_color(with_alpha(p.accent_gold, 0.95))
        .with_width(2.4)
        .with_line_cap(canvas::LineCap::Round);

    let is_active_target = |tr: usize, tc: usize| -> bool {
        if !cells.contains(&(tr, tc)) {
            return false;
        }
        match board {
            Some(b) => tr < b.rows && tc < b.active_cols && !b.is_blocked(tr, tc),
            None => true,
        }
    };

    for &(r, c) in cells {
        if let Some(b) = board {
            if r >= b.rows || c >= b.active_cols || b.is_blocked(r, c) || b.grid[r][c].is_some() {
                continue;
            }
        }
        let x = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
        let y = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
        let cell = rounded_rect_path(x + 2.5, y + 2.5, CELL_SIZE - 5.0, CELL_SIZE - 5.0, 5.0);
        frame.fill(&cell, fill_color);
        frame.stroke(&cell, border_stroke);

        // Crisp golden outer silhouette perimeter edges along exposed target boundaries.
        let has_top = r > 0 && is_active_target(r - 1, c);
        let has_bottom = r.checked_add(1).is_some_and(|nr| is_active_target(nr, c));
        let has_left = c > 0 && is_active_target(r, c - 1);
        let has_right = c.checked_add(1).is_some_and(|nc| is_active_target(r, nc));
        let inset = 1.2;
        if !has_top {
            frame.stroke(
                &canvas::Path::line(
                    Point::new(x + inset, y + inset),
                    Point::new(x + CELL_SIZE - inset, y + inset),
                ),
                perimeter_stroke,
            );
        }
        if !has_bottom {
            frame.stroke(
                &canvas::Path::line(
                    Point::new(x + inset, y + CELL_SIZE - inset),
                    Point::new(x + CELL_SIZE - inset, y + CELL_SIZE - inset),
                ),
                perimeter_stroke,
            );
        }
        if !has_left {
            frame.stroke(
                &canvas::Path::line(
                    Point::new(x + inset, y + inset),
                    Point::new(x + inset, y + CELL_SIZE - inset),
                ),
                perimeter_stroke,
            );
        }
        if !has_right {
            frame.stroke(
                &canvas::Path::line(
                    Point::new(x + CELL_SIZE - inset, y + inset),
                    Point::new(x + CELL_SIZE - inset, y + CELL_SIZE - inset),
                ),
                perimeter_stroke,
            );
        }
    }
}

/// Draw a golden silhouette target overlay for a slice of `(row, col)` cells on the
/// canonical Tiling board grid, harmonized with `DesktopMaterial`.
#[allow(dead_code)] // Exported for Wave 2B (`ui-screens-ux-v05`) Blueprint playback & preview.
pub fn draw_target_cells_overlay_material(frame: &mut canvas::Frame, cells: &[(usize, usize)], mat: DesktopMaterial) {
    draw_target_cells_overlay_impl(frame, cells, None, mat);
}

/// Internal bounce-glow animation when a block snaps onto the board.
fn draw_place_animation_impl<F: CanvasTarget>(
    frame: &mut F,
    board: &Board,
    place_anim: Option<&PlaceAnimation>,
    mat: DesktopMaterial,
) {
    let p = palette_for_material(mat);
    if let Some(anim) = place_anim {
        if let Some(pb) = board.placed_blocks.iter().find(|pb| pb.block_id == anim.block_id) {
            let progress = 1.0 - (anim.frames_remaining as f32 / 8.0);
            let scale = 1.0 + 0.08 * (1.0 - progress) * (std::f32::consts::PI * progress).sin();
            let glow_alpha = 0.28 * (1.0 - progress);
            let color = blend_color(morandi_block_color(pb.block.block_type), p.accent_gold, 0.35);
            let glow = with_alpha(color, glow_alpha);

            for &(dr, dc) in &pb.block.cells {
                let r = pb.origin.row as i8 + dr;
                let c = pb.origin.col as i8 + dc;
                if r >= 0 && c >= 0 {
                    let cx = BOARD_OFFSET_X + c as f32 * CELL_SIZE + CELL_SIZE / 2.0;
                    let cy = BOARD_OFFSET_Y + r as f32 * CELL_SIZE + CELL_SIZE / 2.0;
                    let s = CELL_SIZE * scale;
                    let x = cx - s / 2.0;
                    let y = cy - s / 2.0;
                    frame.fill(&rounded_rect_path(x - 1.5, y - 1.5, s + 3.0, s + 3.0, 7.0), glow);
                }
            }
        }
    }
}

/// Draw the short bounce-glow animation when a block snaps onto the board.
pub fn draw_place_animation_themed(frame: &mut canvas::Frame, tiling: &TilingState, mode: ThemeMode) {
    draw_place_animation_impl(
        frame,
        &tiling.board,
        tiling.place_anim.as_ref(),
        material_for_theme_mode(mode),
    );
}

/// Default `Sunlit` block-placement glow animation.
pub fn draw_place_animation(frame: &mut canvas::Frame, tiling: &TilingState) {
    draw_place_animation_themed(frame, tiling, ThemeMode::Sunlit);
}

/// Internal three-phase win feedback renderer.
fn draw_win_feedback_impl<F: CanvasTarget>(
    frame: &mut F,
    board: &Board,
    win_anim: Option<&WinAnimation>,
    mat: DesktopMaterial,
) {
    let p = palette_for_material(mat);
    let board_w = board.active_cols as f32 * CELL_SIZE;
    let board_h = board.rows as f32 * CELL_SIZE;

    let gleam_alpha = creature_eye_alpha(win_anim);
    draw_corner_medallions(
        frame,
        BOARD_OFFSET_X,
        BOARD_OFFSET_Y,
        board_w,
        board_h,
        gleam_alpha,
        mat,
    );

    if let Some(anim) = win_anim {
        match anim.phase() {
            WinPhase::Breathe => {
                let t = anim.frame as f32 / BREATHE_END as f32;
                let alpha = 0.24 * (std::f32::consts::PI * t).sin();
                let overlay = with_alpha(p.accent_gold, alpha);
                frame.fill(
                    &rounded_rect_path(BOARD_OFFSET_X, BOARD_OFFSET_Y, board_w, board_h, 6.0),
                    overlay,
                );
            }
            WinPhase::Particles => {
                for particle in &anim.particles {
                    let alpha = particle.life.clamp(0.0, 1.0);
                    if alpha <= 0.0 {
                        continue;
                    }
                    let color = with_alpha(particle.color, alpha);
                    match particle.kind {
                        ParticleKind::WoodShaving => {
                            let (hw, hh) = (2.4_f32, 1.2_f32);
                            let cos = particle.rotation.cos();
                            let sin = particle.rotation.sin();
                            let corners = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)];
                            let path = canvas::Path::new(|b| {
                                for (k, &(dx, dy)) in corners.iter().enumerate() {
                                    let rx = particle.x + dx * cos - dy * sin;
                                    let ry = particle.y + dx * sin + dy * cos;
                                    if k == 0 {
                                        b.move_to(Point::new(rx, ry));
                                    } else {
                                        b.line_to(Point::new(rx, ry));
                                    }
                                }
                                b.close();
                            });
                            frame.fill(&path, color);
                        }
                        ParticleKind::Sparkle => {
                            let twinkle = 0.6 + 0.4 * (anim.frame as f32 * 0.8).sin();
                            let sparkle_color = with_alpha(p.accent_gold, (alpha * twinkle).clamp(0.0, 1.0));
                            frame.fill(
                                &canvas::Path::circle(Point::new(particle.x, particle.y), 2.0),
                                sparkle_color,
                            );
                        }
                    }
                }
            }
            WinPhase::Awaken => {}
        }
    }
}

/// Draw the three-phase win feedback: warm golden breathing overlay → wood-shaving/sparkle
/// particles → glowing corner wood medallions (replacing murky dark corner blobs).
pub fn draw_win_feedback_themed(frame: &mut canvas::Frame, tiling: &TilingState, mode: ThemeMode) {
    draw_win_feedback_impl(
        frame,
        &tiling.board,
        tiling.win_anim.as_ref(),
        material_for_theme_mode(mode),
    );
}

/// Default `Sunlit` win feedback renderer.
pub fn draw_win_feedback(frame: &mut canvas::Frame, tiling: &TilingState) {
    draw_win_feedback_themed(frame, tiling, ThemeMode::Sunlit);
}

/// Corner awaken gleam alpha derived from win animation state.
/// Returns 0.0 when dormant or during Breathe/Particles; during Awaken follows
/// fade-in → blink dip → fade-out cleanly before `win_anim` clears.
fn creature_eye_alpha(win_anim: Option<&WinAnimation>) -> f32 {
    let Some(anim) = win_anim else {
        return 0.0;
    };
    if anim.phase() != WinPhase::Awaken {
        return 0.0;
    }
    let t = (anim.frame - PARTICLE_END) as f32 / (WIN_TOTAL_FRAMES - PARTICLE_END) as f32;
    let t = t.clamp(0.0, 1.0);
    let fade_in = (t / 0.4).clamp(0.0, 1.0);
    let blink_dip = (-((t - 0.5).powi(2)) / 0.01).exp();
    let fade_out = if t > 0.6 { 1.0 - (t - 0.6) / 0.4 } else { 1.0 };
    (fade_in * (1.0 - blink_dip) * fade_out).clamp(0.0, 1.0)
}

/// Draw crisp carved wooden corner brass/leaf inlays at the 4 board frame corners,
/// gleaming warmly with stamp gold during `WinPhase::Awaken`.
fn draw_corner_medallions<F: CanvasTarget>(
    frame: &mut F,
    ox: f32,
    oy: f32,
    w: f32,
    h: f32,
    gleam_alpha: f32,
    mat: DesktopMaterial,
) {
    let p = palette_for_material(mat);
    let inset = 4.5;
    let corners = [
        Point::new(ox - inset, oy - inset),
        Point::new(ox + w + inset, oy - inset),
        Point::new(ox - inset, oy + h + inset),
        Point::new(ox + w + inset, oy + h + inset),
    ];
    let disc_fill = blend_color(p.board_frame, p.board_frame_edge, 0.35);
    let disc_ring = canvas::Stroke::default()
        .with_color(with_alpha(p.board_frame_edge, 0.85))
        .with_width(1.2);
    let inlay_color = with_alpha(lighten(p.board_frame, 0.32), 0.78);

    for center in corners {
        let r = 4.2;
        frame.fill(&canvas::Path::circle(center, r), disc_fill);
        frame.stroke(&canvas::Path::circle(center, r), disc_ring);
        // Tiny carved diamond inlay inside each corner wooden peg.
        let d = 2.0;
        let diamond = canvas::Path::new(|b| {
            b.move_to(Point::new(center.x, center.y - d));
            b.line_to(Point::new(center.x + d, center.y));
            b.line_to(Point::new(center.x, center.y + d));
            b.line_to(Point::new(center.x - d, center.y));
            b.close();
        });
        frame.fill(&diamond, inlay_color);

        if gleam_alpha > 0.0 {
            frame.fill(
                &canvas::Path::circle(center, r + 3.2),
                with_alpha(p.accent_gold, 0.30 * gleam_alpha),
            );
            frame.fill(
                &canvas::Path::circle(center, 2.4),
                with_alpha(p.accent_gold, gleam_alpha),
            );
        }
    }
}

// === Memory Match Canvas Fallback (Always Centered & Carved Wood Aesthetics) ===

/// Nominal card pixel size for the Memory Match fallback canvas grid.
#[allow(dead_code)]
pub const MEM_CARD_SIZE: f32 = 72.0;
/// Nominal inter-card gap for the Memory Match fallback canvas grid.
#[allow(dead_code)]
pub const MEM_CARD_GAP: f32 = 6.0;
/// Legacy nominal X margin constant retained for API compatibility.
#[allow(dead_code)]
pub const MEM_GRID_OFFSET_X: f32 = 60.0;
/// Legacy nominal Y margin constant retained for API compatibility.
#[allow(dead_code)]
pub const MEM_GRID_OFFSET_Y: f32 = 16.0;

/// Resolved centered layout metrics for the Memory Match card grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MemoryGridLayout {
    pub card_size: f32,
    pub gap: f32,
    pub offset_x: f32,
    pub offset_y: f32,
}

/// Compute Memory Match grid metrics that ALWAYS center inside `bounds` and scale cleanly
/// for every difficulty (`3×4` up to `5×6`) and viewport size. Delegates directly to
/// `crate::games::memory::compute_memory_grid_layout` for exact hit-test parity.
pub fn compute_memory_grid_layout(rows: usize, cols: usize, bounds: Size) -> Option<MemoryGridLayout> {
    let g = crate::games::memory::compute_memory_grid_layout(rows, cols, bounds)?;
    Some(MemoryGridLayout {
        card_size: g.card_size,
        gap: g.gap,
        offset_x: g.offset_x,
        offset_y: g.offset_y,
    })
}

/// 15 pairwise-distinct matte Morandi/woodland stain colors covering every Hard pair.
const MEMORY_PALETTE: [(f32, f32, f32); 15] = [
    (0.373, 0.522, 0.392), // 0: moss sage
    (0.722, 0.490, 0.294), // 1: warm caramel
    (0.580, 0.447, 0.553), // 2: muted plum
    (0.788, 0.431, 0.322), // 3: terracotta
    (0.388, 0.518, 0.604), // 4: slate teal
    (0.290, 0.455, 0.325), // 5: forest pine
    (0.435, 0.471, 0.608), // 6: twilight indigo
    (0.851, 0.643, 0.306), // 7: honey ochre
    (0.831, 0.541, 0.471), // 8: dusty coral
    (0.710, 0.396, 0.427), // 9: rosewood
    (0.245, 0.390, 0.520), // 10: fjord navy
    (0.560, 0.320, 0.380), // 11: mulberry
    (0.553, 0.604, 0.369), // 12: olive moss
    (0.765, 0.655, 0.485), // 13: warm birch
    (0.745, 0.480, 0.235), // 14: cedar amber
];

/// Distinct harmonized stain color for each `pattern_id` (0..15).
fn pattern_color(id: usize) -> Color {
    let (r, g, b) = MEMORY_PALETTE[id % MEMORY_PALETTE.len()];
    Color::from_rgb(r, g, b)
}

/// Whether a memory card should show its face (flipped up or actively peeked by L2 hint).
fn should_reveal_memory_card(card: &Card, index: usize, peek_target: Option<usize>) -> bool {
    card.state == CardState::FaceUp || (card.state == CardState::FaceDown && peek_target == Some(index))
}

/// Draw a pairwise-distinct carved nature/geometric medallion motif for `pattern_id` (0..15)
/// in the canvas fallback (clean woodcut silhouette, zero raw `X 7` debug characters).
fn draw_memory_motif<F: CanvasTarget>(frame: &mut F, cx: f32, cy: f32, r: f32, pattern_id: usize, ink: Color) {
    let stroke = canvas::Stroke::default()
        .with_color(ink)
        .with_width((r * 0.20).clamp(1.6, 3.0))
        .with_line_cap(canvas::LineCap::Round)
        .with_line_join(canvas::LineJoin::Round);

    match pattern_id % 15 {
        // 0: Carved leaf silhouette.
        0 => {
            let leaf = canvas::Path::new(|b| {
                b.move_to(Point::new(cx - r * 0.72, cy + r * 0.68));
                b.quadratic_curve_to(
                    Point::new(cx - r * 0.65, cy - r * 0.65),
                    Point::new(cx + r * 0.75, cy - r * 0.72),
                );
                b.quadratic_curve_to(
                    Point::new(cx + r * 0.62, cy + r * 0.62),
                    Point::new(cx - r * 0.72, cy + r * 0.68),
                );
                b.close();
            });
            frame.fill(&leaf, ink);
        }
        // 1: Sun ring with rays.
        1 => {
            frame.fill(&canvas::Path::circle(Point::new(cx, cy), r * 0.45), ink);
            for k in 0..8 {
                let a = (k as f32) * std::f32::consts::FRAC_PI_4;
                frame.stroke(
                    &canvas::Path::line(
                        Point::new(cx + a.cos() * r * 0.62, cy + a.sin() * r * 0.62),
                        Point::new(cx + a.cos() * r * 0.92, cy + a.sin() * r * 0.92),
                    ),
                    stroke,
                );
            }
        }
        // 2: Carved diamond rosette.
        2 => {
            let p = canvas::Path::new(|b| {
                b.move_to(Point::new(cx, cy - r * 0.92));
                b.line_to(Point::new(cx + r * 0.78, cy));
                b.line_to(Point::new(cx, cy + r * 0.92));
                b.line_to(Point::new(cx - r * 0.78, cy));
                b.close();
            });
            frame.fill(&p, ink);
        }
        // 3: Pine tree silhouette.
        3 => {
            let tree = canvas::Path::new(|b| {
                b.move_to(Point::new(cx, cy - r * 0.92));
                b.line_to(Point::new(cx + r * 0.78, cy + r * 0.52));
                b.line_to(Point::new(cx - r * 0.78, cy + r * 0.52));
                b.close();
            });
            frame.fill(&tree, ink);
            frame.fill(
                &rounded_rect_path(cx - r * 0.16, cy + r * 0.50, r * 0.32, r * 0.38, 1.5),
                ink,
            );
        }
        // 4: Mushroom cap & stem.
        4 => {
            let cap = canvas::Path::new(|b| {
                b.move_to(Point::new(cx - r * 0.85, cy + r * 0.08));
                b.quadratic_curve_to(Point::new(cx, cy - r * 1.15), Point::new(cx + r * 0.85, cy + r * 0.08));
                b.close();
            });
            frame.fill(&cap, ink);
            frame.fill(
                &rounded_rect_path(cx - r * 0.24, cy + r * 0.04, r * 0.48, r * 0.72, 3.0),
                ink,
            );
        }
        // 5: Sailboat.
        5 => {
            let sail = canvas::Path::new(|b| {
                b.move_to(Point::new(cx - r * 0.05, cy - r * 0.86));
                b.line_to(Point::new(cx + r * 0.70, cy + r * 0.20));
                b.line_to(Point::new(cx - r * 0.05, cy + r * 0.20));
                b.close();
            });
            let hull = canvas::Path::new(|b| {
                b.move_to(Point::new(cx - r * 0.80, cy + r * 0.32));
                b.line_to(Point::new(cx + r * 0.80, cy + r * 0.32));
                b.line_to(Point::new(cx + r * 0.52, cy + r * 0.76));
                b.line_to(Point::new(cx - r * 0.52, cy + r * 0.76));
                b.close();
            });
            frame.fill(&sail, ink);
            frame.fill(&hull, ink);
        }
        // 6: Crescent moon.
        6 => {
            let moon = canvas::Path::new(|b| {
                b.move_to(Point::new(cx + r * 0.35, cy - r * 0.84));
                b.bezier_curve_to(
                    Point::new(cx - r * 0.85, cy - r * 0.75),
                    Point::new(cx - r * 0.85, cy + r * 0.75),
                    Point::new(cx + r * 0.35, cy + r * 0.84),
                );
                b.bezier_curve_to(
                    Point::new(cx - r * 0.22, cy + r * 0.48),
                    Point::new(cx - r * 0.22, cy - r * 0.48),
                    Point::new(cx + r * 0.35, cy - r * 0.84),
                );
                b.close();
            });
            frame.fill(&moon, ink);
        }
        // 7: Workshop cottage.
        7 => {
            let roof = canvas::Path::new(|b| {
                b.move_to(Point::new(cx, cy - r * 0.86));
                b.line_to(Point::new(cx + r * 0.86, cy - r * 0.04));
                b.line_to(Point::new(cx - r * 0.86, cy - r * 0.04));
                b.close();
            });
            frame.fill(&roof, ink);
            frame.fill(
                &rounded_rect_path(cx - r * 0.58, cy - r * 0.06, r * 1.16, r * 0.84, 2.5),
                ink,
            );
        }
        // 8: Four-point carved star.
        8 => {
            let inner = r * 0.32;
            let outer = r * 0.94;
            let p = canvas::Path::new(|b| {
                b.move_to(Point::new(cx, cy - outer));
                b.line_to(Point::new(cx + inner, cy - inner));
                b.line_to(Point::new(cx + outer, cy));
                b.line_to(Point::new(cx + inner, cy + inner));
                b.line_to(Point::new(cx, cy + outer));
                b.line_to(Point::new(cx - inner, cy + inner));
                b.line_to(Point::new(cx - outer, cy));
                b.line_to(Point::new(cx - inner, cy - inner));
                b.close();
            });
            frame.fill(&p, ink);
        }
        // 9: Honeycomb hexagon.
        9 => {
            let p = canvas::Path::new(|b| {
                for k in 0..6 {
                    let angle = (k as f32) * std::f32::consts::FRAC_PI_3 - std::f32::consts::FRAC_PI_6;
                    let px = cx + r * 0.84 * angle.cos();
                    let py = cy + r * 0.84 * angle.sin();
                    if k == 0 {
                        b.move_to(Point::new(px, py));
                    } else {
                        b.line_to(Point::new(px, py));
                    }
                }
                b.close();
            });
            frame.fill(&p, ink);
        }
        // 10: Acorn.
        10 => {
            frame.fill(&ellipse_path(cx, cy + r * 0.22, r * 0.54, r * 0.58), ink);
            let cap = canvas::Path::new(|b| {
                b.move_to(Point::new(cx - r * 0.68, cy - r * 0.05));
                b.quadratic_curve_to(Point::new(cx, cy - r * 0.88), Point::new(cx + r * 0.68, cy - r * 0.05));
                b.close();
            });
            frame.fill(&cap, ink);
        }
        // 11: Four-petal flower blossom.
        11 => {
            let d = r * 0.42;
            let pr = r * 0.34;
            for &(dx, dy) in &[(0.0, -d), (d, 0.0), (0.0, d), (-d, 0.0)] {
                frame.fill(&canvas::Path::circle(Point::new(cx + dx, cy + dy), pr), ink);
            }
        }
        // 12: Butterfly wings.
        12 => {
            frame.fill(&ellipse_path(cx - r * 0.42, cy - r * 0.14, r * 0.40, r * 0.46), ink);
            frame.fill(&ellipse_path(cx + r * 0.42, cy - r * 0.14, r * 0.40, r * 0.46), ink);
            frame.fill(&ellipse_path(cx - r * 0.34, cy + r * 0.38, r * 0.28, r * 0.32), ink);
            frame.fill(&ellipse_path(cx + r * 0.34, cy + r * 0.38, r * 0.28, r * 0.32), ink);
        }
        // 13: Seashell fan.
        13 => {
            let fan = canvas::Path::new(|b| {
                b.move_to(Point::new(cx, cy + r * 0.72));
                b.line_to(Point::new(cx - r * 0.84, cy - r * 0.16));
                b.quadratic_curve_to(Point::new(cx, cy - r * 1.02), Point::new(cx + r * 0.84, cy - r * 0.16));
                b.close();
            });
            frame.fill(&fan, ink);
        }
        // 14: Concentric wooden ring & seed dot.
        _ => {
            frame.stroke(&canvas::Path::circle(Point::new(cx, cy), r * 0.76), stroke);
            frame.fill(&canvas::Path::circle(Point::new(cx, cy), r * 0.32), ink);
        }
    }
}

/// Draw the revealed face of a memory card (warm ivory/walnut card surface + harmonized totem medallion).
fn draw_memory_card_face<F: CanvasTarget>(
    frame: &mut F,
    x: f32,
    y: f32,
    size: f32,
    pattern_id: usize,
    mat: DesktopMaterial,
) {
    let p = palette_for_material(mat);
    let accent = pattern_color(pattern_id);
    let r = (size * 0.14).clamp(4.0, 11.0);
    let card_path = rounded_rect_path(x, y, size, size, r);
    let bg = blend_color(p.card_surface, accent, 0.10);

    frame.fill(
        &rounded_rect_path(x, y + 2.0, size, size, r),
        shadow_tint_for_material(mat, 0.16),
    );
    frame.fill(&card_path, bg);
    frame.stroke(
        &card_path,
        canvas::Stroke::default()
            .with_color(blend_color(p.card_border, accent, 0.58))
            .with_width(2.0),
    );
    // Subtle circular medallion halo behind totem.
    frame.fill(
        &canvas::Path::circle(Point::new(x + size * 0.5, y + size * 0.5), size * 0.34),
        with_alpha(accent, 0.15),
    );
    draw_memory_motif(frame, x + size * 0.5, y + size * 0.5, size * 0.28, pattern_id, accent);
}

/// Internal material-aware centered Memory Match card grid renderer.
fn draw_memory_grid_impl<F: CanvasTarget>(frame: &mut F, mem: &MemoryState, mat: DesktopMaterial) {
    let Some(layout) = compute_memory_grid_layout(mem.rows, mem.cols, frame.size()) else {
        return;
    };
    let p = palette_for_material(mat);
    let ox = layout.offset_x;
    let oy = layout.offset_y;
    let cs = layout.card_size;
    let gap = layout.gap;

    let grid_w = mem.cols as f32 * (cs + gap) - gap;
    let grid_h = mem.rows as f32 * (cs + gap) - gap;
    draw_wood_panel_impl(frame, ox - 6.0, oy - 6.0, grid_w + 12.0, grid_h + 12.0, mat);

    for (i, card) in mem.cards.iter().enumerate() {
        let row = i / mem.cols;
        let col = i % mem.cols;
        let x = ox + col as f32 * (cs + gap);
        let y = oy + row as f32 * (cs + gap);
        let revealed = should_reveal_memory_card(card, i, mem.peek_target);
        draw_memory_card(frame, x, y, cs, card, revealed, mat);

        let r = (cs * 0.14).clamp(4.0, 11.0);
        // L1: warm gold glow over the hinted pair.
        if let Some([a, b]) = mem.hint_flash {
            if i == a || i == b {
                let path = rounded_rect_path(x, y, cs, cs, r);
                frame.fill(&path, with_alpha(p.accent_gold, 0.28));
                frame.stroke(
                    &path,
                    canvas::Stroke::default().with_color(p.accent_gold).with_width(2.5),
                );
            }
        }
        // L2: stamp-gold peek ring around the revealed peek target.
        if mem.peek_target == Some(i) {
            frame.stroke(
                &rounded_rect_path(x + 1.0, y + 1.0, cs - 2.0, cs - 2.0, r),
                canvas::Stroke::default().with_color(p.accent_gold).with_width(3.0),
            );
        }
    }
}

/// Draw the full centered Memory Match card grid parameterized by `DesktopMaterial`.
#[allow(dead_code)]
pub fn draw_memory_grid_material(frame: &mut canvas::Frame, mem: &MemoryState, mat: DesktopMaterial) {
    draw_memory_grid_impl(frame, mem, mat);
}

/// Draw the full centered Memory Match card grid in legacy `ThemeMode`.
#[allow(dead_code)] // Exported for Wave 2B (`ui-screens-ux-v04`) if canvas fallback is invoked.
pub fn draw_memory_grid_themed(frame: &mut canvas::Frame, mem: &MemoryState, mode: ThemeMode) {
    draw_memory_grid_material(frame, mem, material_for_theme_mode(mode));
}

/// Default `Sunlit` centered Memory Match grid fallback.
pub fn draw_memory_grid(frame: &mut canvas::Frame, mem: &MemoryState) {
    draw_memory_grid_themed(frame, mem, ThemeMode::Sunlit);
}

/// Draw a single carved wood memory card in the canvas fallback.
fn draw_memory_card<F: CanvasTarget>(
    frame: &mut F,
    x: f32,
    y: f32,
    size: f32,
    card: &Card,
    revealed: bool,
    mat: DesktopMaterial,
) {
    if revealed {
        draw_memory_card_face(frame, x, y, size, card.pattern_id, mat);
        return;
    }
    let p = palette_for_material(mat);
    let r = (size * 0.14).clamp(4.0, 11.0);
    match card.state {
        CardState::FaceDown => {
            // Carved wooden card back with inlaid diamond rosette (never a plain `+`).
            draw_wood_cell_impl(frame, x, y, size, p.board_frame, TextureSig::plain());
            let inset = (size * 0.14).clamp(5.0, 11.0);
            let inner = rounded_rect_path(x + inset, y + inset, size - inset * 2.0, size - inset * 2.0, r * 0.55);
            frame.stroke(
                &inner,
                canvas::Stroke::default()
                    .with_color(with_alpha(p.board_frame_edge, 0.55))
                    .with_width(1.3),
            );
            let cx = x + size * 0.5;
            let cy = y + size * 0.5;
            let d = (size * 0.15).clamp(4.0, 11.0);
            let rosette = canvas::Path::new(|b| {
                b.move_to(Point::new(cx, cy - d));
                b.line_to(Point::new(cx + d * 0.8, cy));
                b.line_to(Point::new(cx, cy + d));
                b.line_to(Point::new(cx - d * 0.8, cy));
                b.close();
            });
            frame.fill(&rosette, with_alpha(p.board_frame_edge, 0.42));
            frame.fill(
                &canvas::Path::circle(Point::new(cx, cy), d * 0.28),
                with_alpha(p.accent_gold, 0.65),
            );
        }
        CardState::FaceUp => {
            draw_memory_card_face(frame, x, y, size, card.pattern_id, mat);
        }
        CardState::Matched => {
            let claim_accent = match card.matched_by {
                Some(PlayerTurn::Player1) => p.btn_primary_bg,
                Some(PlayerTurn::Player2) | None => p.accent_sage,
            };
            let matched_bg = blend_color(p.board_recess, claim_accent, 0.18);
            let card_path = rounded_rect_path(x + 2.0, y + 2.0, size - 4.0, size - 4.0, r);
            frame.fill(&card_path, matched_bg);
            frame.stroke(
                &card_path,
                canvas::Stroke::default()
                    .with_color(with_alpha(claim_accent, 0.72))
                    .with_width(1.6),
            );
            let accent = with_alpha(claim_accent, 0.58);
            draw_memory_motif(
                frame,
                x + size * 0.5,
                y + size * 0.5,
                size * 0.22,
                card.pattern_id,
                accent,
            );
        }
    }
}

// === Sokoban Centered Full-Viewport Layout & Wooden Puppet Craftsman ===

/// Resolved centered Sokoban board metrics shared between rendering and click-to-move hit-testing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SokobanBoardLayout {
    pub cell_size: f32,
    pub origin_x: f32,
    pub origin_y: f32,
    pub board_width: f32,
    pub board_height: f32,
}

impl SokobanBoardLayout {
    /// Convert a canvas-local pixel coordinate `(x, y)` into a grid `(row, col)` if inside the map.
    #[allow(dead_code)] // Exported for Wave 2B (`ui-screens-ux-v04`) centered Sokoban click-to-move.
    pub fn pixel_to_cell(&self, x: f32, y: f32, rows: usize, cols: usize) -> Option<(usize, usize)> {
        let bx = x - self.origin_x;
        let by = y - self.origin_y;
        if bx < 0.0 || by < 0.0 || self.cell_size <= 0.0 {
            return None;
        }
        let col = (bx / self.cell_size) as usize;
        let row = (by / self.cell_size) as usize;
        if row < rows && col < cols {
            Some((row, col))
        } else {
            None
        }
    }
}

/// Compute dynamic `cell_size` and centered `(origin_x, origin_y)` filling ~82% of `bounds`
/// cleanly for any Sokoban map size (`5×5` up to `10×10`). Delegates directly to
/// `crate::games::sokoban::input::compute_sokoban_board_layout` for exact click-to-move parity.
pub fn compute_sokoban_board_layout(rows: usize, cols: usize, bounds: Size) -> SokobanBoardLayout {
    let safe_rows = rows.max(1);
    let safe_cols = cols.max(1);
    if let Some(shared) = soko_input::compute_sokoban_board_layout(safe_rows, safe_cols, bounds) {
        return SokobanBoardLayout {
            cell_size: shared.cell_size,
            origin_x: shared.origin_x,
            origin_y: shared.origin_y,
            board_width: safe_cols as f32 * shared.cell_size,
            board_height: safe_rows as f32 * shared.cell_size,
        };
    }
    let fallback_cell = 44.0;
    SokobanBoardLayout {
        cell_size: fallback_cell,
        origin_x: 0.0,
        origin_y: 0.0,
        board_width: safe_cols as f32 * fallback_cell,
        board_height: safe_rows as f32 * fallback_cell,
    }
}

/// Compute the shaft start, tip, and arrowhead wing points for a Sokoban hint arrow.
fn sokoban_arrow_geometry(cx: f32, cy: f32, dir: Direction, half_len: f32) -> (Point, Point, Point, Point) {
    let (dr, dc) = dir.delta();
    let dx = dc as f32;
    let dy = dr as f32;
    let start = Point::new(cx - dx * half_len * 0.65, cy - dy * half_len * 0.65);
    let tip = Point::new(cx + dx * half_len, cy + dy * half_len);
    let head = half_len * 0.55;
    let wing_l = Point::new(tip.x - dx * head - dy * head * 0.7, tip.y - dy * head + dx * head * 0.7);
    let wing_r = Point::new(tip.x - dx * head + dy * head * 0.7, tip.y - dy * head - dx * head * 0.7);
    (start, tip, wing_l, wing_r)
}

/// Draw a directional arrow centered at `(cx, cy)` pointing in `dir`, scaled to `cell_size`.
fn draw_sokoban_direction_arrow<F: CanvasTarget>(
    frame: &mut F,
    cx: f32,
    cy: f32,
    dir: Direction,
    cell_size: f32,
    color: Color,
) {
    let (start, tip, wing_l, wing_r) = sokoban_arrow_geometry(cx, cy, dir, cell_size * 0.30);
    let width = (cell_size * 0.075).clamp(2.4, 4.8);
    // Subtle dark backing halo for crisp readability over crates and puppet.
    let halo = canvas::Stroke::default()
        .with_color(Color::from_rgba(0.14, 0.09, 0.05, 0.45))
        .with_width(width + 2.0)
        .with_line_cap(canvas::LineCap::Round);
    frame.stroke(&canvas::Path::line(start, tip), halo);
    frame.stroke(&canvas::Path::line(tip, wing_l), halo);
    frame.stroke(&canvas::Path::line(tip, wing_r), halo);

    let stroke = canvas::Stroke::default()
        .with_color(color)
        .with_width(width)
        .with_line_cap(canvas::LineCap::Round);
    frame.stroke(&canvas::Path::line(start, tip), stroke);
    frame.stroke(&canvas::Path::line(tip, wing_l), stroke);
    frame.stroke(&canvas::Path::line(tip, wing_r), stroke);
}

/// Whether `cell` is orthogonally adjacent to `player` (valid click-to-move target).
fn is_orthogonally_adjacent(player: (usize, usize), cell: (usize, usize)) -> bool {
    player.0.abs_diff(cell.0) + player.1.abs_diff(cell.1) == 1
}

/// Draw a carved timber-stone Sokoban wall block harmonized with `mat`.
fn draw_sokoban_wall<F: CanvasTarget>(frame: &mut F, x: f32, y: f32, s: f32, r: usize, c: usize, mat: DesktopMaterial) {
    let (base, mortar, highlight, grain) = match mat {
        DesktopMaterial::SunlitBirch => (
            Color::from_rgb(0.494, 0.376, 0.278), // warm roasted timber-stone #7E6047
            Color::from_rgb(0.322, 0.227, 0.157), // deep espresso mortar #523A28
            Color::from_rgba(0.75, 0.62, 0.48, 0.55),
            Color::from_rgba(0.26, 0.17, 0.11, 0.22),
        ),
        DesktopMaterial::WarmWalnut => (
            Color::from_rgb(0.245, 0.176, 0.129), // deep walnut block #3E2D21
            Color::from_rgb(0.118, 0.078, 0.055), // dark shadow mortar #1E140E
            Color::from_rgba(0.47, 0.35, 0.26, 0.45),
            Color::from_rgba(0.08, 0.05, 0.03, 0.30),
        ),
        DesktopMaterial::SageFelt => (
            Color::from_rgb(0.369, 0.420, 0.345), // botanical driftwood-sage stone #5E6B58
            Color::from_rgb(0.231, 0.275, 0.220), // deep moss-bark mortar #3B4638
            Color::from_rgba(0.68, 0.74, 0.64, 0.52),
            Color::from_rgba(0.16, 0.22, 0.16, 0.24),
        ),
        DesktopMaterial::HoneyCedar => (
            Color::from_rgb(0.486, 0.310, 0.169), // rich roasted cedar-bark stone #7C4F2B
            Color::from_rgb(0.302, 0.180, 0.086), // deep cedar mortar #4D2E16
            Color::from_rgba(0.80, 0.60, 0.38, 0.55),
            Color::from_rgba(0.25, 0.14, 0.06, 0.24),
        ),
    };

    let pad = (s * 0.025).clamp(0.6, 1.8);
    let rx = x + pad;
    let ry = y + pad;
    let rs = s - pad * 2.0;
    let rad = (s * 0.09).clamp(2.0, 5.5);

    // Mortar base fill.
    frame.fill_rectangle(Point::new(x, y), Size::new(s + 0.5, s + 0.5), mortar);
    // Raised carved stone-timber block.
    let block = rounded_rect_path(rx, ry, rs, rs, rad);
    frame.fill(&block, base);

    // Staggered horizontal brick/timber course seam.
    let mid_y = ry + rs * 0.52;
    let seam_stroke = canvas::Stroke::default()
        .with_color(mortar)
        .with_width((s * 0.03).clamp(1.0, 1.8));
    frame.stroke(
        &canvas::Path::line(Point::new(rx + 1.5, mid_y), Point::new(rx + rs - 1.5, mid_y)),
        seam_stroke,
    );
    let top_split = rx + rs * if (r + c) % 2 == 0 { 0.42 } else { 0.60 };
    let bot_split = rx + rs * if (r + c) % 2 == 0 { 0.70 } else { 0.30 };
    frame.stroke(
        &canvas::Path::line(Point::new(top_split, ry + 1.5), Point::new(top_split, mid_y)),
        seam_stroke,
    );
    frame.stroke(
        &canvas::Path::line(Point::new(bot_split, mid_y), Point::new(bot_split, ry + rs - 1.5)),
        seam_stroke,
    );

    // Top-left warm sunlit bevel + subtle grain line.
    let hl_stroke = canvas::Stroke::default()
        .with_color(highlight)
        .with_width((s * 0.035).clamp(1.2, 2.2))
        .with_line_cap(canvas::LineCap::Round);
    frame.stroke(
        &canvas::Path::line(Point::new(rx + rad, ry + 1.5), Point::new(rx + rs - rad, ry + 1.5)),
        hl_stroke,
    );
    frame.stroke(
        &canvas::Path::line(
            Point::new(rx + 4.0, ry + rs * 0.28),
            Point::new(rx + rs - 4.0, ry + rs * 0.28),
        ),
        canvas::Stroke::default().with_color(grain).with_width(1.1),
    );
}

/// Draw a recessed floor tile harmonized with `mat` (birch planks, walnut planks,
/// soft sage-linen baize, or glowing golden honey-cedar planks).
fn draw_sokoban_floor<F: CanvasTarget>(
    frame: &mut F,
    x: f32,
    y: f32,
    s: f32,
    r: usize,
    c: usize,
    mat: DesktopMaterial,
) {
    let (plank_a, plank_b, seam) = match mat {
        DesktopMaterial::SunlitBirch => (
            Color::from_rgb(0.937, 0.886, 0.796), // #EFE2CB warm birch plank
            Color::from_rgb(0.914, 0.855, 0.757), // #E9DAC1 subtle alternating tone
            Color::from_rgba(0.753, 0.631, 0.471, 0.42),
        ),
        DesktopMaterial::WarmWalnut => (
            Color::from_rgb(0.282, 0.208, 0.153), // #483527 warm honeyed walnut floor
            Color::from_rgb(0.255, 0.188, 0.137), // #413023 subtle alternating tone
            Color::from_rgba(0.145, 0.098, 0.067, 0.52),
        ),
        DesktopMaterial::SageFelt => (
            Color::from_rgb(0.863, 0.906, 0.851), // #DCE7D9 serene sage-linen baize
            Color::from_rgb(0.827, 0.878, 0.812), // #D3E0CF subtle alternating weave
            Color::from_rgba(0.580, 0.678, 0.569, 0.40),
        ),
        DesktopMaterial::HoneyCedar => (
            Color::from_rgb(0.941, 0.847, 0.690), // #F0D8B0 golden honey-cedar plank
            Color::from_rgb(0.910, 0.796, 0.627), // #E8CBA0 warm alternating cedar tone
            Color::from_rgba(0.659, 0.447, 0.220, 0.44),
        ),
    };
    let fill = if (r + c) % 2 == 0 { plank_a } else { plank_b };
    frame.fill_rectangle(Point::new(x, y), Size::new(s + 0.5, s + 0.5), fill);

    // Subtle horizontal plank / weave seam inside the tile.
    let seam_stroke = canvas::Stroke::default().with_color(seam).with_width(1.0);
    let mid_y = y + s * 0.5;
    frame.stroke(
        &canvas::Path::line(Point::new(x, mid_y), Point::new(x + s, mid_y)),
        seam_stroke,
    );
    frame.stroke(
        &canvas::Path::line(Point::new(x, y + s), Point::new(x + s, y + s)),
        canvas::Stroke::default()
            .with_color(with_alpha(seam, 0.28))
            .with_width(0.8),
    );
    // For SageFelt, add a whisper-light vertical cross-weave thread.
    if mat == DesktopMaterial::SageFelt {
        let mid_x = x + s * 0.5;
        frame.stroke(
            &canvas::Path::line(Point::new(mid_x, y), Point::new(mid_x, y + s)),
            canvas::Stroke::default()
                .with_color(with_alpha(seam, 0.24))
                .with_width(0.75),
        );
    }
}

/// Draw a moss-sage carved recessed ring target pad on a Sokoban goal cell.
fn draw_sokoban_goal<F: CanvasTarget>(frame: &mut F, x: f32, y: f32, s: f32, mat: DesktopMaterial) {
    let p = palette_for_material(mat);
    let cx = x + s * 0.5;
    let cy = y + s * 0.5;
    let outer_r = s * 0.30;
    let inner_r = s * 0.15;

    // Soft mossy well wash.
    frame.fill(
        &canvas::Path::circle(Point::new(cx, cy), outer_r),
        with_alpha(p.accent_sage, if mat.is_dark() { 0.28 } else { 0.22 }),
    );
    // Dashed carved moss-sage ring.
    let ring = canvas::Stroke {
        style: canvas::Style::Solid(p.accent_sage),
        width: (s * 0.048).clamp(1.8, 3.2),
        line_cap: canvas::LineCap::Round,
        line_join: canvas::LineJoin::Round,
        line_dash: canvas::LineDash {
            segments: &[(s * 0.10).clamp(3.0, 7.0), (s * 0.07).clamp(2.2, 5.0)],
            offset: 0,
        },
    };
    frame.stroke(&canvas::Path::circle(Point::new(cx, cy), outer_r), ring);
    // Inner moss center disk + ivory wood peg.
    frame.fill(
        &canvas::Path::circle(Point::new(cx, cy), inner_r),
        with_alpha(p.accent_sage, 0.58),
    );
    frame.fill(
        &canvas::Path::circle(Point::new(cx, cy), (s * 0.055).clamp(2.0, 4.5)),
        p.card_surface,
    );
}

/// Draw a reinforced wooden Sokoban crate with diagonal cross-brace and corner pegs.
fn draw_sokoban_crate<F: CanvasTarget>(
    frame: &mut F,
    x: f32,
    y: f32,
    s: f32,
    on_goal: bool,
    is_deadlocked: bool,
    mat: DesktopMaterial,
) {
    let p = palette_for_material(mat);
    let pad = (s * 0.09).clamp(3.0, 8.0);
    let bx = x + pad;
    let by = y + pad;
    let bs = (s - pad * 2.0).max(8.0);
    let rad = (bs * 0.16).clamp(3.0, 8.0);

    let (frame_col, panel_col, border_col, peg_col) = if is_deadlocked {
        (
            p.accent_alert,
            lighten(p.accent_alert, 0.14),
            darken(p.accent_alert, 0.36),
            p.ink_on_accent,
        )
    } else if on_goal {
        (
            p.accent_sage,
            lighten(p.accent_sage, 0.18),
            darken(p.accent_sage, 0.34),
            p.accent_gold,
        )
    } else if mat == DesktopMaterial::HoneyCedar {
        (
            Color::from_rgb(0.714, 0.455, 0.208), // #B67435 spiced oak frame (high contrast on honey floor)
            Color::from_rgb(0.800, 0.541, 0.286), // #CC8A49 warm slat
            Color::from_rgb(0.361, 0.204, 0.071), // #5C3412 outline
            Color::from_rgb(0.298, 0.169, 0.059), // #4C2B0F wood pegs
        )
    } else {
        (
            Color::from_rgb(0.788, 0.541, 0.294), // #C98A4B timber frame
            Color::from_rgb(0.867, 0.651, 0.408), // #DDA668 recessed slat
            Color::from_rgb(0.431, 0.267, 0.118), // #6E441E outline
            Color::from_rgb(0.369, 0.220, 0.094), // #5E3818 wood pegs
        )
    };

    // Soft crate contact shadow.
    frame.fill(
        &rounded_rect_path(bx + 1.5, by + 3.0, bs, bs, rad),
        shadow_tint_for_material(mat, if mat.is_dark() { 0.38 } else { 0.20 }),
    );

    // Celebratory warm gold halo when crate is settled on a goal.
    if on_goal && !is_deadlocked {
        frame.stroke(
            &rounded_rect_path(bx - 1.8, by - 1.8, bs + 3.6, bs + 3.6, rad + 1.5),
            canvas::Stroke::default()
                .with_color(with_alpha(p.accent_gold, 0.85))
                .with_width((s * 0.045).clamp(1.8, 3.0)),
        );
    }

    // Outer wooden crate body.
    let outer = rounded_rect_path(bx, by, bs, bs, rad);
    frame.fill(&outer, frame_col);
    frame.stroke(
        &outer,
        canvas::Stroke::default()
            .with_color(border_col)
            .with_width((s * 0.036).clamp(1.5, 2.4)),
    );

    // Recessed inner crate panel.
    let inset = (bs * 0.16).clamp(3.0, 9.0);
    let inner_x = bx + inset;
    let inner_y = by + inset;
    let inner_s = (bs - inset * 2.0).max(4.0);
    let inner = rounded_rect_path(inner_x, inner_y, inner_s, inner_s, (rad * 0.45).max(1.5));
    frame.fill(&inner, panel_col);
    frame.stroke(
        &inner,
        canvas::Stroke::default()
            .with_color(with_alpha(border_col, 0.72))
            .with_width((s * 0.028).clamp(1.1, 1.8)),
    );

    // Diagonal cross-brace timbers (non-hue crate identity).
    let brace_stroke = canvas::Stroke::default()
        .with_color(if is_deadlocked {
            with_alpha(p.ink_on_accent, 0.90)
        } else {
            with_alpha(border_col, 0.72)
        })
        .with_width((s * 0.052).clamp(1.8, 3.4))
        .with_line_cap(canvas::LineCap::Round);
    let b_pad = (inner_s * 0.10).max(1.5);
    frame.stroke(
        &canvas::Path::line(
            Point::new(inner_x + b_pad, inner_y + b_pad),
            Point::new(inner_x + inner_s - b_pad, inner_y + inner_s - b_pad),
        ),
        brace_stroke,
    );
    frame.stroke(
        &canvas::Path::line(
            Point::new(inner_x + inner_s - b_pad, inner_y + b_pad),
            Point::new(inner_x + b_pad, inner_y + inner_s - b_pad),
        ),
        brace_stroke,
    );

    // Top-left warm wood sheen.
    frame.stroke(
        &canvas::Path::line(Point::new(bx + rad, by + 1.8), Point::new(bx + bs - rad, by + 1.8)),
        canvas::Stroke::default()
            .with_color(with_alpha(lighten(panel_col, 0.48), 0.65))
            .with_width((s * 0.032).clamp(1.2, 2.0))
            .with_line_cap(canvas::LineCap::Round),
    );

    // Four corner wooden dowels / pegs.
    let peg_off = inset * 0.56;
    let peg_r = (s * 0.028).clamp(1.2, 2.4);
    for (px, py) in [
        (bx + peg_off, by + peg_off),
        (bx + bs - peg_off, by + peg_off),
        (bx + peg_off, by + bs - peg_off),
        (bx + bs - peg_off, by + bs - peg_off),
    ] {
        frame.fill(&canvas::Path::circle(Point::new(px, py), peg_r), peg_col);
    }

    // Extra crisp caution ring on freeze-deadlocked crate.
    if is_deadlocked {
        frame.stroke(
            &rounded_rect_path(bx - 1.5, by - 1.5, bs + 3.0, bs + 3.0, rad + 1.5),
            canvas::Stroke::default()
                .with_color(lighten(p.accent_alert, 0.20))
                .with_width((s * 0.045).clamp(2.0, 3.2)),
        );
    }
}

/// Draw the carved wooden artisan puppet player (matching `assets/svg/game_sokoban.svg`):
/// ground shadow, moss-sage workshop apron with birch pocket, reaching wooden hands,
/// turned birch head, terracotta cap with gold button, and expressive eyes oriented by `facing`.
fn draw_sokoban_puppet<F: CanvasTarget>(
    frame: &mut F,
    x: f32,
    y: f32,
    s: f32,
    facing: Option<Direction>,
    mat: DesktopMaterial,
) {
    let p = palette_for_material(mat);
    let cx = x + s * 0.5;
    let cy = y + s * 0.5;
    let dir = facing.unwrap_or(Direction::Down);

    let birch_wood = Color::from_rgb(0.949, 0.855, 0.714); // #F2DAB6 turned birch head/hands
    let birch_outline = Color::from_rgb(0.478, 0.322, 0.188); // #7A5230
    let apron_fill = Color::from_rgb(0.373, 0.522, 0.392); // #5F8564 moss sage smock
    let apron_edge = Color::from_rgb(0.208, 0.322, 0.224); // #355239
    let cap_fill = Color::from_rgb(0.722, 0.420, 0.231); // #B86B3B terracotta artisan cap
    let cap_edge = Color::from_rgb(0.431, 0.224, 0.106); // #6E391B
    let eye_ink = Color::from_rgb(0.227, 0.153, 0.094); // #3A2718
    let blush = Color::from_rgba(0.831, 0.482, 0.392, 0.52);
    let outline_w = (s * 0.032).clamp(1.2, 2.2);

    // Soft tabletop contact shadow under puppet.
    frame.fill(
        &ellipse_path(cx, cy + s * 0.34, s * 0.26, s * 0.095),
        shadow_tint_for_material(mat, if mat.is_dark() { 0.40 } else { 0.20 }),
    );

    // Rounded wooden craftsman torso / sage workshop apron.
    let body_w = s * 0.44;
    let body_h = s * 0.36;
    let body_x = cx - body_w * 0.5;
    let body_y = cy + s * 0.01;
    let body = rounded_rect_path(body_x, body_y, body_w, body_h, s * 0.14);
    frame.fill(&body, apron_fill);
    frame.stroke(
        &body,
        canvas::Stroke::default().with_color(apron_edge).with_width(outline_w),
    );

    // Birch apron pocket on the front (hidden when facing Up).
    if dir != Direction::Up {
        let pocket_shift = match dir {
            Direction::Left => -s * 0.04,
            Direction::Right => s * 0.04,
            _ => 0.0,
        };
        let pw = s * 0.16;
        let ph = s * 0.11;
        let pocket = rounded_rect_path(cx - pw * 0.5 + pocket_shift, body_y + s * 0.15, pw, ph, s * 0.04);
        frame.fill(&pocket, Color::from_rgb(0.843, 0.706, 0.537));
        frame.stroke(
            &pocket,
            canvas::Stroke::default()
                .with_color(birch_outline)
                .with_width((outline_w * 0.65).max(0.9)),
        );
    }

    // Little carved wooden hands shifted toward facing direction.
    let hand_r = (s * 0.068).clamp(2.2, 6.2);
    let hands: [(f32, f32); 2] = match dir {
        Direction::Left => [(cx - s * 0.30, cy + s * 0.13), (cx - s * 0.19, cy + s * 0.21)],
        Direction::Right => [(cx + s * 0.30, cy + s * 0.13), (cx + s * 0.19, cy + s * 0.21)],
        Direction::Up => [(cx - s * 0.25, cy + s * 0.02), (cx + s * 0.25, cy + s * 0.02)],
        Direction::Down => [(cx - s * 0.25, cy + s * 0.17), (cx + s * 0.25, cy + s * 0.17)],
    };
    for (hx, hy) in hands {
        frame.fill(&canvas::Path::circle(Point::new(hx, hy), hand_r), birch_wood);
        frame.stroke(
            &canvas::Path::circle(Point::new(hx, hy), hand_r),
            canvas::Stroke::default()
                .with_color(birch_outline)
                .with_width((outline_w * 0.8).max(1.0)),
        );
    }

    // Turned spherical birch wood head.
    let head_cy = cy - s * 0.13;
    let head_r = s * 0.22;
    let head_path = canvas::Path::circle(Point::new(cx, head_cy), head_r);
    frame.fill(&head_path, birch_wood);
    frame.stroke(
        &head_path,
        canvas::Stroke::default()
            .with_color(birch_outline)
            .with_width(outline_w),
    );
    // Gentle top-left highlight glint on the wooden head.
    frame.fill(
        &canvas::Path::circle(Point::new(cx - head_r * 0.34, head_cy - head_r * 0.22), head_r * 0.18),
        Color::from_rgba(1.0, 0.98, 0.92, 0.55),
    );

    // Terracotta artisan cap + golden wood top button.
    let cap_brim_shift = match dir {
        Direction::Left => -head_r * 0.16,
        Direction::Right => head_r * 0.16,
        _ => 0.0,
    };
    let cap_base_y = head_cy - head_r * 0.14;
    let cap = canvas::Path::new(|b| {
        b.move_to(Point::new(cx - head_r * 1.04 + cap_brim_shift * 0.5, cap_base_y));
        b.bezier_curve_to(
            Point::new(cx - head_r * 0.95, head_cy - head_r * 1.18),
            Point::new(cx + head_r * 0.95, head_cy - head_r * 1.18),
            Point::new(cx + head_r * 1.04 + cap_brim_shift * 0.5, cap_base_y),
        );
        b.close();
    });
    frame.fill(&cap, cap_fill);
    frame.stroke(
        &cap,
        canvas::Stroke::default()
            .with_color(cap_edge)
            .with_width(outline_w * 0.9),
    );

    // Cap peak/brim accent facing movement direction.
    if dir == Direction::Left || dir == Direction::Right {
        let sign = if dir == Direction::Right { 1.0 } else { -1.0 };
        frame.stroke(
            &canvas::Path::line(
                Point::new(cx + sign * head_r * 0.60, cap_base_y),
                Point::new(cx + sign * head_r * 1.24, cap_base_y + head_r * 0.08),
            ),
            canvas::Stroke::default()
                .with_color(cap_edge)
                .with_width((s * 0.045).clamp(1.6, 3.0))
                .with_line_cap(canvas::LineCap::Round),
        );
    }

    // Stamp-gold wooden cap button.
    let btn_r = (s * 0.042).clamp(1.6, 3.8);
    let btn_center = Point::new(cx, head_cy - head_r * 0.98);
    frame.fill(&canvas::Path::circle(btn_center, btn_r), p.accent_gold);
    frame.stroke(
        &canvas::Path::circle(btn_center, btn_r),
        canvas::Stroke::default()
            .with_color(cap_edge)
            .with_width((outline_w * 0.65).max(0.9)),
    );

    // Expressive face (front / left / right; Up shows neat cap back & rim).
    if dir != Direction::Up {
        let look_x = match dir {
            Direction::Left => -head_r * 0.26,
            Direction::Right => head_r * 0.26,
            _ => 0.0,
        };
        let eye_y = head_cy + head_r * 0.14;
        let eye_sep = head_r * 0.36;
        let eye_r = (s * 0.028).clamp(1.3, 3.0);

        frame.fill(
            &canvas::Path::circle(Point::new(cx + look_x - eye_sep * 0.55, eye_y), eye_r),
            eye_ink,
        );
        frame.fill(
            &canvas::Path::circle(Point::new(cx + look_x + eye_sep * 0.55, eye_y), eye_r),
            eye_ink,
        );
        // Tiny warm rosy wood blush.
        let cheek_y = eye_y + head_r * 0.22;
        frame.fill(
            &canvas::Path::circle(Point::new(cx + look_x - eye_sep * 0.85, cheek_y), eye_r * 1.05),
            blush,
        );
        frame.fill(
            &canvas::Path::circle(Point::new(cx + look_x + eye_sep * 0.85, cheek_y), eye_r * 1.05),
            blush,
        );
        // Focused craftsman smile.
        let smile_y = head_cy + head_r * 0.44;
        frame.stroke(
            &canvas::Path::new(|b| {
                b.move_to(Point::new(cx + look_x - head_r * 0.18, smile_y));
                b.quadratic_curve_to(
                    Point::new(cx + look_x, smile_y + head_r * 0.16),
                    Point::new(cx + look_x + head_r * 0.18, smile_y),
                );
            }),
            canvas::Stroke::default()
                .with_color(eye_ink)
                .with_width((s * 0.025).clamp(1.0, 2.0))
                .with_line_cap(canvas::LineCap::Round),
        );
    }
}

/// Internal material-aware centered Sokoban diorama renderer.
fn draw_sokoban_board_impl<F: CanvasTarget>(
    frame: &mut F,
    state: &SokobanState,
    hover_cell: Option<(usize, usize)>,
    facing: Option<Direction>,
    mat: DesktopMaterial,
) -> SokobanBoardLayout {
    let p = palette_for_material(mat);
    let lvl = &state.level;
    let layout = compute_sokoban_board_layout(lvl.height, lvl.width, frame.size());
    let ox = layout.origin_x;
    let oy = layout.origin_y;
    let cs = layout.cell_size;

    draw_wood_panel_impl(frame, ox, oy, layout.board_width, layout.board_height, mat);

    // Layer 1: Walls, floor planks / felt tiles, and moss-sage goal pads.
    for r in 0..lvl.height {
        for c in 0..lvl.width {
            let x = ox + c as f32 * cs;
            let y = oy + r as f32 * cs;
            match lvl.cell(r, c) {
                Cell::Wall => draw_sokoban_wall(frame, x, y, cs, r, c, mat),
                Cell::Floor => draw_sokoban_floor(frame, x, y, cs, r, c, mat),
                Cell::Goal => {
                    draw_sokoban_floor(frame, x, y, cs, r, c, mat);
                    draw_sokoban_goal(frame, x, y, cs, mat);
                }
            }
        }
    }

    // Layer 2: Cross-braced wooden crates (settled sage-gold on goals, terracotta on deadlock),
    // smoothly interpolated during active slide animation (P4).
    let slide_t = state.slide_anim.map(|a| {
        let u = a.progress.clamp(0.0, 1.0);
        1.0 - (1.0 - u) * (1.0 - u)
    });
    let deadlocked = state.deadlocked_boxes();
    for &(br, bc) in &state.boxes {
        let (draw_r, draw_c) = match (state.slide_anim.and_then(|a| a.box_move), slide_t) {
            (Some(((fr, fc), (tr, tc))), Some(t)) if (br, bc) == (tr, tc) => (
                fr as f32 + (tr as f32 - fr as f32) * t,
                fc as f32 + (tc as f32 - fc as f32) * t,
            ),
            _ => (br as f32, bc as f32),
        };
        let x = ox + draw_c * cs;
        let y = oy + draw_r * cs;
        let on_goal = lvl.is_goal(br, bc);
        let is_deadlocked = deadlocked.contains(&(br, bc));
        draw_sokoban_crate(frame, x, y, cs, on_goal, is_deadlocked, mat);
    }

    // Layer 3: Adorable carved wooden puppet craftsman facing `facing` (smoothly interpolated, P4).
    let (pr, pc) = state.player;
    let (p_draw_r, p_draw_c) = match (state.slide_anim, slide_t) {
        (Some(anim), Some(t)) if anim.player_to == (pr, pc) => (
            anim.player_from.0 as f32 + (pr as f32 - anim.player_from.0 as f32) * t,
            anim.player_from.1 as f32 + (pc as f32 - anim.player_from.1 as f32) * t,
        ),
        _ => (pr as f32, pc as f32),
    };
    let px = ox + p_draw_c * cs;
    let py = oy + p_draw_r * cs;
    let effective_facing = Some(facing.unwrap_or(state.last_dir));
    draw_sokoban_puppet(frame, px, py, cs, effective_facing, mat);

    // Layer 4: Progressive hint overlays (L1/L2 golden crate ring + arrow, L3 exact move).
    let hint_rad = (cs * 0.14).clamp(4.0, 9.0);
    if let Some((hr, hc)) = state.hint_box {
        if hr < lvl.height && hc < lvl.width {
            let hx = ox + hc as f32 * cs;
            let hy = oy + hr as f32 * cs;
            let box_rect = rounded_rect_path(hx + 2.0, hy + 2.0, cs - 4.0, cs - 4.0, hint_rad);
            frame.fill(&box_rect, with_alpha(p.accent_gold, 0.24));
            frame.stroke(
                &box_rect,
                canvas::Stroke::default()
                    .with_color(p.accent_gold)
                    .with_width((cs * 0.06).clamp(2.5, 4.0)),
            );
            if state.hint_level != 3 {
                if let Some(dir) = state.hint_dir {
                    draw_sokoban_direction_arrow(frame, hx + cs * 0.5, hy + cs * 0.5, dir, cs, p.card_surface);
                }
            }
        }
    }
    if state.hint_level >= 3 {
        if let Some(dir) = state.hint_dir {
            let (dr, dc) = dir.delta();
            if let (Some(nr), Some(nc)) = (pr.checked_add_signed(dr as isize), pc.checked_add_signed(dc as isize)) {
                if nr < lvl.height && nc < lvl.width {
                    let nx = ox + nc as f32 * cs;
                    let ny = oy + nr as f32 * cs;
                    let step_rect = rounded_rect_path(nx + 2.0, ny + 2.0, cs - 4.0, cs - 4.0, hint_rad);
                    frame.fill(&step_rect, with_alpha(p.accent_sage, 0.30));
                    frame.stroke(
                        &step_rect,
                        canvas::Stroke::default()
                            .with_color(p.accent_sage)
                            .with_width((cs * 0.055).clamp(2.2, 3.6)),
                    );
                }
            }
            draw_sokoban_direction_arrow(frame, px + cs * 0.5, py + cs * 0.5, dir, cs, p.accent_gold);
        }
    }

    // Layer 5: Actionable hover highlight (only highlight cells reachable by 1-step click
    // or clear straight-line walk — zero false affordance on blocked/diagonal cells, P2/P5).
    if let Some((hr, hc)) = hover_cell {
        if hr < lvl.height && hc < lvl.width && !lvl.is_wall(hr, hc) {
            if let Some((_, steps)) = state.straight_line_walk_steps((hr, hc)) {
                let hx = ox + hc as f32 * cs;
                let hy = oy + hr as f32 * cs;
                let adjacent = steps == 1;
                let fill = if adjacent {
                    with_alpha(p.accent_gold, 0.22)
                } else {
                    with_alpha(p.accent_gold, 0.13)
                };
                let border_color = if adjacent {
                    with_alpha(p.accent_gold, 0.85)
                } else {
                    with_alpha(p.accent_gold, 0.52)
                };
                let cell_rect = rounded_rect_path(hx + 2.0, hy + 2.0, cs - 4.0, cs - 4.0, hint_rad * 0.8);
                frame.fill(&cell_rect, fill);
                frame.stroke(
                    &cell_rect,
                    canvas::Stroke::default()
                        .with_color(border_color)
                        .with_width(if adjacent { 2.2 } else { 1.5 }),
                );
            }
        }
    }

    layout
}

/// Draw the centered, full-viewport Sokoban diorama board harmonized with `DesktopMaterial`
/// (`SunlitBirch`, `WarmWalnut`, `SageFelt`, `HoneyCedar`).
pub fn draw_sokoban_board_material(
    frame: &mut canvas::Frame,
    state: &SokobanState,
    hover_cell: Option<(usize, usize)>,
    facing: Option<Direction>,
    mat: DesktopMaterial,
) -> SokobanBoardLayout {
    draw_sokoban_board_impl(frame, state, hover_cell, facing, mat)
}

/// Draw the centered, full-viewport Sokoban diorama board in legacy `ThemeMode`.
pub fn draw_sokoban_board_themed(
    frame: &mut canvas::Frame,
    state: &SokobanState,
    hover_cell: Option<(usize, usize)>,
    facing: Option<Direction>,
    mode: ThemeMode,
) -> SokobanBoardLayout {
    draw_sokoban_board_material(frame, state, hover_cell, facing, material_for_theme_mode(mode))
}

/// Default `Sunlit` Sokoban board renderer (delegates to `draw_sokoban_board_themed`).
pub fn draw_sokoban_board(frame: &mut canvas::Frame, state: &SokobanState) {
    draw_sokoban_board_themed(frame, state, None, None, ThemeMode::Sunlit);
}

/// Default `Sunlit` Sokoban board renderer with hover highlight.
pub fn draw_sokoban_board_with_hover(
    frame: &mut canvas::Frame,
    state: &SokobanState,
    hover_cell: Option<(usize, usize)>,
) {
    draw_sokoban_board_themed(frame, state, hover_cell, None, ThemeMode::Sunlit);
}

// === Wood Sudoku Tactile Canvas Renderer (4×4, 6×6, 9×9 × 4 Materials) ===

/// Internal material-aware Wood Sudoku board renderer backed by `CanvasTarget`
/// for pixel-exact parity with `compute_sudoku_board_layout` and headless testing.
fn draw_sudoku_board_impl<F: CanvasTarget>(
    frame: &mut F,
    state: &SudokuState,
    hover_cell: Option<(usize, usize)>,
    mat: DesktopMaterial,
) -> Option<SudokuBoardLayout> {
    let dim = state.dim();
    let layout = compute_sudoku_board_layout(dim, frame.size())?;
    let p = palette_for_material(mat);
    let size = state.size();

    let box_rows = layout.box_rows;
    let box_cols = layout.box_cols;
    let box_bands = dim / box_rows;
    let box_stacks = dim / box_cols;
    let sub_w = box_cols as f32 * layout.cell_size;
    let sub_h = box_rows as f32 * layout.cell_size;

    // Layer 1: Outer carved wooden frame & corner medallions (gleaming softly when won).
    draw_wood_panel_impl(
        frame,
        layout.origin_x,
        layout.origin_y,
        layout.board_w,
        layout.board_h,
        mat,
    );
    let win_gleam = if state.phase == SudokuPhase::Won { 0.85 } else { 0.0 };
    draw_corner_medallions(
        frame,
        layout.origin_x,
        layout.origin_y,
        layout.board_w,
        layout.board_h,
        win_gleam,
        mat,
    );

    // Layer 2: Sub-box checkerboard tint trays + thick carved wood joinery divider bars.
    let box_even_bg = if mat.is_dark() {
        blend_color(p.board_recess, p.card_surface, 0.16)
    } else {
        blend_color(p.board_recess, p.card_surface, 0.28)
    };
    let box_odd_bg = if mat.is_dark() {
        blend_color(p.board_recess, p.cell_slot, 0.50)
    } else {
        blend_color(p.board_recess, p.cell_slot, 0.56)
    };
    let box_border = canvas::Stroke::default()
        .with_color(with_alpha(p.board_frame_edge, if mat.is_dark() { 0.55 } else { 0.42 }))
        .with_width(1.0);

    for band in 0..box_bands {
        for stack in 0..box_stacks {
            let bx = layout.origin_x + stack as f32 * (sub_w + layout.box_gap);
            let by = layout.origin_y + band as f32 * (sub_h + layout.box_gap);
            let box_fill = if (band + stack) % 2 == 0 {
                box_even_bg
            } else {
                box_odd_bg
            };
            let box_path = rounded_rect_path(bx, by, sub_w, sub_h, 4.0);
            frame.fill(&box_path, box_fill);
            frame.stroke(&box_path, box_border);
        }
    }

    // Thick carved wood joinery divider bars separating sub-boxes (2×2 / 2×3 / 3×3).
    let joinery_fill = if mat.is_dark() {
        darken(p.board_frame_edge, 0.28)
    } else {
        darken(p.board_frame_edge, 0.22)
    };
    let joinery_highlight = canvas::Stroke::default()
        .with_color(with_alpha(lighten(p.board_frame, 0.30), 0.48))
        .with_width(0.9)
        .with_line_cap(canvas::LineCap::Round);
    let bar_thickness = layout.box_gap.max(2.4);
    let bar_pad = (bar_thickness - layout.box_gap) * 0.5;

    for stack in 1..box_stacks {
        let div_x = layout.origin_x + stack as f32 * sub_w + (stack - 1) as f32 * layout.box_gap - bar_pad;
        frame.fill_rectangle(
            Point::new(div_x, layout.origin_y),
            Size::new(bar_thickness, layout.board_h),
            joinery_fill,
        );
        frame.stroke(
            &canvas::Path::line(
                Point::new(div_x + 0.6, layout.origin_y + 2.0),
                Point::new(div_x + 0.6, layout.origin_y + layout.board_h - 2.0),
            ),
            joinery_highlight,
        );
    }
    for band in 1..box_bands {
        let div_y = layout.origin_y + band as f32 * sub_h + (band - 1) as f32 * layout.box_gap - bar_pad;
        frame.fill_rectangle(
            Point::new(layout.origin_x, div_y),
            Size::new(layout.board_w, bar_thickness),
            joinery_fill,
        );
        frame.stroke(
            &canvas::Path::line(
                Point::new(layout.origin_x + 2.0, div_y + 0.6),
                Point::new(layout.origin_x + layout.board_w - 2.0, div_y + 0.6),
            ),
            joinery_highlight,
        );
    }
    // Subtle brass/wood mortise dowels at joinery bar crossings.
    let dowel_r = (bar_thickness * 0.45).clamp(1.2, 2.3);
    let dowel_col = with_alpha(p.accent_gold, if mat.is_dark() { 0.60 } else { 0.55 });
    for band in 1..box_bands {
        let cy = layout.origin_y + band as f32 * sub_h + (band - 1) as f32 * layout.box_gap + layout.box_gap * 0.5;
        for stack in 1..box_stacks {
            let cx =
                layout.origin_x + stack as f32 * sub_w + (stack - 1) as f32 * layout.box_gap + layout.box_gap * 0.5;
            frame.fill(&canvas::Path::circle(Point::new(cx, cy), dowel_r), dowel_col);
        }
    }

    // Precompute selection context for peer and matching-digit washes.
    let selected = state.selected;
    let selected_val = selected.map(|(sr, sc)| state.value_at(sr, sc)).unwrap_or(0);
    let selected_box = selected.map(|(sr, sc)| size.box_index(sr, sc));

    // Typography for centered digits & pencil marks (crisp sans-serif scaled to cell_size).
    let base_font = cjk_font(false);
    let clue_font = iced::Font {
        weight: iced::font::Weight::Bold,
        ..base_font
    };
    let player_font = iced::Font {
        weight: iced::font::Weight::Semibold,
        ..base_font
    };
    let note_font = iced::Font {
        weight: iced::font::Weight::Medium,
        ..base_font
    };
    let note_highlight_font = iced::Font {
        weight: iced::font::Weight::Bold,
        ..base_font
    };

    let digit_px = (layout.cell_size * 0.54).clamp(12.0, 46.0);
    let ghost_px = (layout.cell_size * 0.50).clamp(11.0, 42.0);
    let player_digit_ink = if mat.is_dark() { p.accent_gold } else { p.btn_primary_bg };
    let ghost_ink = with_alpha(
        blend_color(p.accent_sage, p.accent_gold, 0.35),
        if mat.is_dark() { 0.72 } else { 0.66 },
    );

    // Layer 3 & 4: Individual cell slots, clue plaques, highlights, digits & pencil notes.
    let cell_pad = (layout.cell_size * 0.045).clamp(1.2, 2.6);
    let plaque_depth = (layout.cell_size * 0.030).clamp(0.9, 1.8);
    let groove_shadow = canvas::Stroke::default()
        .with_color(shadow_tint_for_material(mat, if mat.is_dark() { 0.28 } else { 0.11 }))
        .with_width(0.95)
        .with_line_cap(canvas::LineCap::Round);

    for r in 0..dim {
        for c in 0..dim {
            let rect = layout.cell_rect(r, c);
            let cx = rect.x + cell_pad;
            let cy = rect.y + cell_pad;
            let cs = (rect.width - cell_pad * 2.0).max(2.0);
            let rad = (cs * 0.14).clamp(2.4, 6.2);
            let cell_path = rounded_rect_path(cx, cy, cs, cs, rad);

            let val = state.value_at(r, c);
            let is_fixed = state.is_fixed(r, c);
            let is_selected = selected == Some((r, c));
            let is_peer = !is_selected
                && selected.is_some_and(|(sr, sc)| sr == r || sc == c || selected_box == Some(size.box_index(r, c)));
            let is_same_digit = !is_selected && selected_val != 0 && val == selected_val;
            let is_hover = hover_cell == Some((r, c));
            let is_conflict = state.is_conflict(r, c);
            let is_hint = state.hint_cell == Some((r, c));
            let box_alt = ((r / box_rows) + (c / box_cols)) % 2 == 1;

            // 3a. Base cell surface: inlaid wood plaque for clues vs recessed playable slot.
            if is_fixed {
                frame.fill(
                    &rounded_rect_path(cx, cy + plaque_depth, cs, cs, rad),
                    shadow_tint_for_material(mat, if mat.is_dark() { 0.42 } else { 0.18 }),
                );
                let plaque_fill = blend_color(p.cell_slot, p.board_frame, if box_alt { 0.46 } else { 0.34 });
                frame.fill(&cell_path, plaque_fill);
                if cs > rad * 2.4 {
                    frame.stroke(
                        &canvas::Path::line(Point::new(cx + rad, cy + 1.0), Point::new(cx + cs - rad, cy + 1.0)),
                        canvas::Stroke::default()
                            .with_color(with_alpha(lighten(plaque_fill, 0.34), 0.50))
                            .with_width(1.2)
                            .with_line_cap(canvas::LineCap::Round),
                    );
                }
                frame.stroke(
                    &cell_path,
                    canvas::Stroke::default()
                        .with_color(with_alpha(p.board_frame_edge, 0.62))
                        .with_width(1.0),
                );
            } else {
                let slot_fill = if mat.is_dark() {
                    blend_color(p.card_surface, p.cell_slot, if box_alt { 0.52 } else { 0.24 })
                } else {
                    blend_color(p.card_surface, p.cell_slot, if box_alt { 0.34 } else { 0.14 })
                };
                frame.fill(&cell_path, slot_fill);
                if cs > rad * 2.4 {
                    frame.stroke(
                        &canvas::Path::line(Point::new(cx + rad, cy + 0.9), Point::new(cx + cs - rad, cy + 0.9)),
                        groove_shadow,
                    );
                }
                frame.stroke(
                    &cell_path,
                    canvas::Stroke::default()
                        .with_color(with_alpha(p.card_border, 0.68))
                        .with_width(0.85),
                );
            }

            // 3b. Subtle row / column / sub-box peer crosshair wash.
            if is_peer {
                frame.fill(
                    &cell_path,
                    with_alpha(p.accent_gold, if mat.is_dark() { 0.11 } else { 0.10 }),
                );
            }

            // 3c. Soft warm gold wash for cells sharing the selected non-zero digit.
            if is_same_digit {
                frame.fill(
                    &cell_path,
                    with_alpha(p.accent_gold, if mat.is_dark() { 0.28 } else { 0.24 }),
                );
                frame.stroke(
                    &cell_path,
                    canvas::Stroke::default()
                        .with_color(with_alpha(p.accent_gold, 0.66))
                        .with_width(1.5),
                );
            }

            // 3d. Hover cue on pointer target cell.
            if is_hover && !is_selected {
                frame.fill(&cell_path, with_alpha(p.accent_gold, 0.13));
                frame.stroke(
                    &cell_path,
                    canvas::Stroke::default()
                        .with_color(with_alpha(p.board_frame_edge, 0.78))
                        .with_width(1.4),
                );
            }

            // 3e. Terracotta conflict wash + crisp alert border.
            if is_conflict {
                frame.fill(
                    &cell_path,
                    with_alpha(p.accent_alert, if mat.is_dark() { 0.26 } else { 0.20 }),
                );
                frame.stroke(
                    &cell_path,
                    canvas::Stroke::default()
                        .with_color(p.accent_alert)
                        .with_width((layout.cell_size * 0.048).clamp(1.6, 2.6)),
                );
            }

            // 3f. Hint halo on `state.hint_cell` (+ sage-gold accent when exact hint active).
            let exact_ghost = state
                .hint_exact
                .filter(|&(hr, hc, d)| hr == r && hc == c && val == 0 && d >= 1 && (d as usize) <= dim)
                .map(|(_, _, d)| d);
            if is_hint || exact_ghost.is_some() {
                frame.fill(
                    &cell_path,
                    with_alpha(p.accent_gold, if mat.is_dark() { 0.22 } else { 0.18 }),
                );
                let halo_path = rounded_rect_path(cx - 1.2, cy - 1.2, cs + 2.4, cs + 2.4, rad + 1.2);
                frame.stroke(
                    &halo_path,
                    canvas::Stroke::default()
                        .with_color(p.accent_gold)
                        .with_width((layout.cell_size * 0.062).clamp(2.2, 3.6)),
                );
                if exact_ghost.is_some() {
                    let inner_hint = rounded_rect_path(
                        cx + 2.2,
                        cy + 2.2,
                        (cs - 4.4).max(1.0),
                        (cs - 4.4).max(1.0),
                        (rad - 1.0).max(1.5),
                    );
                    frame.stroke(
                        &inner_hint,
                        canvas::Stroke {
                            style: canvas::Style::Solid(with_alpha(p.accent_sage, 0.78)),
                            width: 1.4,
                            line_cap: canvas::LineCap::Round,
                            line_join: canvas::LineJoin::Round,
                            line_dash: canvas::LineDash {
                                segments: &[4.0, 3.0],
                                offset: 0,
                            },
                        },
                    );
                }
            }

            // 3g. Golden selection frame on `state.selected`.
            if is_selected {
                frame.fill(
                    &cell_path,
                    with_alpha(p.accent_gold, if mat.is_dark() { 0.20 } else { 0.15 }),
                );
                frame.stroke(
                    &rounded_rect_path(cx - 1.2, cy - 1.2, cs + 2.4, cs + 2.4, rad + 1.2),
                    canvas::Stroke::default()
                        .with_color(with_alpha(p.accent_gold, 0.34))
                        .with_width(2.0),
                );
                frame.stroke(
                    &cell_path,
                    canvas::Stroke::default()
                        .with_color(p.accent_gold)
                        .with_width((layout.cell_size * 0.065).clamp(2.4, 3.6)),
                );
            }

            // 4. Digits, exact-hint ghost digit, or mini pencil-note sub-grid.
            let center = Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
            if val != 0 {
                let (color, font) = if is_fixed {
                    (p.ink_primary, clue_font)
                } else if is_conflict {
                    (p.accent_alert, player_font)
                } else {
                    (player_digit_ink, player_font)
                };
                frame.fill_text(canvas::Text {
                    content: val.to_string(),
                    position: center,
                    color,
                    size: iced::Pixels(digit_px),
                    font,
                    horizontal_alignment: iced::alignment::Horizontal::Center,
                    vertical_alignment: iced::alignment::Vertical::Center,
                    ..canvas::Text::default()
                });
            } else if let Some(ghost_digit) = exact_ghost {
                frame.fill_text(canvas::Text {
                    content: ghost_digit.to_string(),
                    position: center,
                    color: ghost_ink,
                    size: iced::Pixels(ghost_px),
                    font: clue_font,
                    horizontal_alignment: iced::alignment::Horizontal::Center,
                    vertical_alignment: iced::alignment::Vertical::Center,
                    ..canvas::Text::default()
                });
            } else {
                let notes = state.notes_at(r, c);
                if notes != 0 {
                    // Mini sub-grid dimensions mirror sub-box dimensions:
                    // 2×2 for 4×4, 2×3 for 6×6, 3×3 for 9×9.
                    let note_rows = box_rows;
                    let note_cols = box_cols;
                    let inner_pad = (cs * 0.08).clamp(1.5, 4.5);
                    let inner_s = (cs - inner_pad * 2.0).max(2.0);
                    let slot_w = inner_s / note_cols as f32;
                    let slot_h = inner_s / note_rows as f32;
                    let note_px = (slot_w.min(slot_h) * 0.72).clamp(7.5, 16.0);

                    for d in 1..=dim {
                        if (notes & (1u16 << d)) != 0 {
                            let idx = d - 1;
                            let nr = idx / note_cols;
                            let nc = idx % note_cols;
                            let nx = cx + inner_pad + (nc as f32 + 0.5) * slot_w;
                            let ny = cy + inner_pad + (nr as f32 + 0.5) * slot_h;
                            let matches_sel = selected_val as usize == d;
                            let (col, fnt) = if matches_sel {
                                (player_digit_ink, note_highlight_font)
                            } else {
                                (p.ink_secondary, note_font)
                            };
                            frame.fill_text(canvas::Text {
                                content: d.to_string(),
                                position: Point::new(nx, ny),
                                color: col,
                                size: iced::Pixels(note_px),
                                font: fnt,
                                horizontal_alignment: iced::alignment::Horizontal::Center,
                                vertical_alignment: iced::alignment::Vertical::Center,
                                ..canvas::Text::default()
                            });
                        }
                    }
                }
            }
        }
    }

    Some(layout)
}

/// Draw the tactile Wood Sudoku board (4×4 / 6×6 / 9×9) harmonized with `DesktopMaterial`
/// (`SunlitBirch`, `WarmWalnut`, `SageFelt`, `HoneyCedar`). Returns the exact
/// `SudokuBoardLayout` shared with `crate::games::sudoku::input` for pixel-exact hit-testing.
#[allow(dead_code)] // Exported for Wave 2B (`ui-screens-ux-v05`) Wood Sudoku canvas screen.
pub fn draw_sudoku_board_material(
    frame: &mut canvas::Frame,
    state: &SudokuState,
    hover_cell: Option<(usize, usize)>,
    mat: DesktopMaterial,
) -> Option<SudokuBoardLayout> {
    draw_sudoku_board_impl(frame, state, hover_cell, mat)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::tiling::animation::WinAnimation;

    /// Lightweight headless `CanvasTarget` recording draw command counts for testing.
    struct TestFrame {
        size: Size,
        fills: usize,
        rects: usize,
        strokes: usize,
        texts: usize,
        save_depth: usize,
    }

    impl TestFrame {
        fn new(width: f32, height: f32) -> Self {
            Self {
                size: Size::new(width, height),
                fills: 0,
                rects: 0,
                strokes: 0,
                texts: 0,
                save_depth: 0,
            }
        }
    }

    impl CanvasTarget for TestFrame {
        fn size(&self) -> Size {
            self.size
        }

        fn fill(&mut self, _path: &canvas::Path, _fill: impl Into<canvas::Fill>) {
            self.fills += 1;
        }

        fn fill_rectangle(&mut self, _top_left: Point, _size: Size, _fill: impl Into<canvas::Fill>) {
            self.rects += 1;
        }

        fn stroke<'a>(&mut self, _path: &canvas::Path, _stroke: impl Into<canvas::Stroke<'a>>) {
            self.strokes += 1;
        }

        fn fill_text(&mut self, _text: impl Into<canvas::Text>) {
            self.texts += 1;
        }

        fn translate(&mut self, _translation: Vector) {}

        fn scale(&mut self, _scale: f32) {}

        fn with_save(&mut self, f: impl FnOnce(&mut Self)) {
            self.save_depth += 1;
            f(self);
            self.save_depth -= 1;
        }
    }

    #[test]
    fn creature_eye_alpha_dormant_without_win_anim() {
        assert_eq!(creature_eye_alpha(None), 0.0);
    }

    #[test]
    fn creature_eye_alpha_dormant_during_breathe_phase() {
        let anim = WinAnimation {
            particles: Vec::new(),
            frame: 0,
        };
        assert_eq!(anim.phase(), WinPhase::Breathe);
        assert_eq!(creature_eye_alpha(Some(&anim)), 0.0);
    }

    #[test]
    fn creature_eye_alpha_dormant_during_particles_phase() {
        let anim = WinAnimation {
            particles: Vec::new(),
            frame: BREATHE_END,
        };
        assert_eq!(anim.phase(), WinPhase::Particles);
        assert_eq!(creature_eye_alpha(Some(&anim)), 0.0);
    }

    #[test]
    fn creature_eye_alpha_zero_at_awaken_start() {
        let anim = WinAnimation {
            particles: Vec::new(),
            frame: PARTICLE_END,
        };
        assert_eq!(anim.phase(), WinPhase::Awaken);
        assert_eq!(creature_eye_alpha(Some(&anim)), 0.0);
    }

    #[test]
    fn creature_eye_alpha_positive_mid_awaken() {
        let anim = WinAnimation {
            particles: Vec::new(),
            frame: PARTICLE_END + 1,
        };
        assert_eq!(anim.phase(), WinPhase::Awaken);
        let alpha = creature_eye_alpha(Some(&anim));
        assert!(alpha > 0.0, "gleam should be fading in during Awaken, got {alpha}");
    }

    #[test]
    fn creature_eye_alpha_blink_dip_near_zero_at_midpoint() {
        let anim = WinAnimation {
            particles: Vec::new(),
            frame: PARTICLE_END + 3,
        };
        let alpha = creature_eye_alpha(Some(&anim));
        assert!(alpha < 0.05, "gleam should dip near-closed at t=0.5, got {alpha}");
    }

    #[test]
    fn creature_eye_alpha_fades_out_before_completion() {
        let peak = {
            let anim = WinAnimation {
                particles: Vec::new(),
                frame: PARTICLE_END + 4,
            };
            creature_eye_alpha(Some(&anim))
        };
        let last = {
            let anim = WinAnimation {
                particles: Vec::new(),
                frame: WIN_TOTAL_FRAMES - 1,
            };
            creature_eye_alpha(Some(&anim))
        };
        assert!(
            last < peak,
            "alpha should be fading out toward end (last={last}, peak={peak})"
        );
        assert!(
            last < 0.5,
            "alpha should be well into fade-out at last frame, got {last}"
        );
    }

    #[test]
    fn memory_peek_reveals_face_down_target_only() {
        let down = Card {
            pattern_id: 3,
            state: CardState::FaceDown,
            matched_by: None,
            flip_anim: 0.0,
        };
        let up = Card {
            pattern_id: 3,
            state: CardState::FaceUp,
            matched_by: None,
            flip_anim: 0.0,
        };
        let matched = Card {
            pattern_id: 3,
            state: CardState::Matched,
            matched_by: None,
            flip_anim: 0.0,
        };
        assert!(should_reveal_memory_card(&down, 4, Some(4)));
        assert!(!should_reveal_memory_card(&down, 4, Some(5)));
        assert!(!should_reveal_memory_card(&down, 4, None));
        assert!(should_reveal_memory_card(&up, 4, None));
        assert!(!should_reveal_memory_card(&matched, 4, Some(4)));
    }

    #[test]
    fn memory_grid_layout_guards_zero_dimensions() {
        assert!(compute_memory_grid_layout(0, 4, Size::new(800.0, 500.0)).is_none());
        assert!(compute_memory_grid_layout(4, 0, Size::new(800.0, 500.0)).is_none());
        assert!(compute_memory_grid_layout(0, 0, Size::new(800.0, 500.0)).is_none());
    }

    #[test]
    fn memory_grid_layout_always_centers_and_scales_cleanly() {
        for (rows, cols) in [(3, 4), (4, 4), (4, 6), (5, 6)] {
            for bounds in [
                Size::new(968.0, 520.0),
                Size::new(860.0, 512.0),
                Size::new(500.0, 340.0),
            ] {
                let layout = compute_memory_grid_layout(rows, cols, bounds).expect("valid layout");
                let grid_w = cols as f32 * layout.card_size + (cols - 1) as f32 * layout.gap;
                let grid_h = rows as f32 * layout.card_size + (rows - 1) as f32 * layout.gap;
                assert!(
                    (layout.offset_x * 2.0 + grid_w - bounds.width).abs() < 1.0,
                    "{rows}x{cols} @ {bounds:?} must be horizontally centered"
                );
                assert!(
                    (layout.offset_y * 2.0 + grid_h - bounds.height).abs() < 1.0,
                    "{rows}x{cols} @ {bounds:?} must be vertically centered"
                );
                assert!(grid_w <= bounds.width + 0.5);
                assert!(grid_h <= bounds.height + 0.5);
            }
        }
        // Tighter canvas shrinks below nominal MEM_CARD_SIZE for 5×6 Hard.
        let tight = compute_memory_grid_layout(5, 6, Size::new(500.0, 340.0)).expect("scaled 5x6");
        assert!(tight.card_size < MEM_CARD_SIZE);
    }

    #[test]
    fn memory_palette_has_15_pairwise_distinct_colors() {
        assert_eq!(MEMORY_PALETTE.len(), 15);
        for i in 0..15 {
            for j in (i + 1)..15 {
                let a = pattern_color(i);
                let b = pattern_color(j);
                let dist = (a.r - b.r).abs() + (a.g - b.g).abs() + (a.b - b.b).abs();
                assert!(dist > 0.08, "memory pattern colors {i} and {j} are too close ({dist})");
            }
        }
    }

    #[test]
    fn tray_panel_height_grows_for_tall_rotated_inventory() {
        let mut blocks: Vec<(usize, Block)> = Block::create_inventory().into_iter().enumerate().collect();
        for (_, b) in &mut blocks {
            b.rotate_cw();
        }
        let layout = compute_tray_layout(&blocks, 560.0);
        let min_h = 6.0 * CELL_SIZE + 20.0;
        let panel_h = compute_tray_panel_height(&layout, &blocks, min_h);
        let panel_bottom = (BOARD_OFFSET_Y - 10.0) + panel_h;
        for (id, _bx, by) in &layout {
            let block = &blocks.iter().find(|(bid, _)| bid == id).unwrap().1;
            let max_row = block.cells.iter().map(|c| c.0).max().unwrap_or(0) as f32;
            let block_bottom = by + (max_row + 1.0) * TRAY_CELL_SIZE;
            assert!(
                block_bottom <= panel_bottom,
                "block {id} bottom ({block_bottom}) clipped past tray panel bottom ({panel_bottom})"
            );
        }
    }

    #[test]
    fn tiling_scene_layout_centers_and_inverts_coordinates() {
        let blocks: Vec<(usize, Block)> = Block::create_inventory().into_iter().enumerate().collect();
        for cols in [4usize, 11usize] {
            let board = Board::new(cols);
            for bounds in [Size::new(968.0, 520.0), Size::new(868.0, 480.0)] {
                let layout = compute_tiling_scene_layout(&board, &blocks, bounds);
                assert!(layout.scale >= 0.45 && layout.scale <= 1.0);
                assert!(layout.board_origin.x >= 0.0);
                assert!(layout.tray_origin.x + layout.tray_size.width <= bounds.width + 1.0);
                let sample = Point::new(240.0, 175.0);
                let roundtrip = layout.canvas_to_tiling(layout.tiling_to_canvas(sample));
                assert!((roundtrip.x - sample.x).abs() < 1e-3);
                assert!((roundtrip.y - sample.y).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn sokoban_board_layout_centers_fills_viewport_and_maps_clicks() {
        let bounds = Size::new(968.0, 500.0);
        for (rows, cols) in [(5, 5), (6, 7), (8, 10), (10, 10)] {
            let layout = compute_sokoban_board_layout(rows, cols, bounds);
            // Centered horizontally and vertically.
            assert!((layout.origin_x * 2.0 + layout.board_width - bounds.width).abs() < 1.0);
            assert!((layout.origin_y * 2.0 + layout.board_height - bounds.height).abs() < 1.0);
            // Fills ~78-84% of the limiting viewport axis.
            let fill_ratio = (layout.board_width / bounds.width).max(layout.board_height / bounds.height);
            assert!(
                (0.76..=0.86).contains(&fill_ratio),
                "{rows}x{cols} fill_ratio={fill_ratio:.3} should be ~0.78..=0.84"
            );
            // Every cell center round-trips via pixel_to_cell.
            for r in 0..rows {
                for c in 0..cols {
                    let px = layout.origin_x + (c as f32 + 0.5) * layout.cell_size;
                    let py = layout.origin_y + (r as f32 + 0.5) * layout.cell_size;
                    assert_eq!(layout.pixel_to_cell(px, py, rows, cols), Some((r, c)));
                }
            }
            assert_eq!(layout.pixel_to_cell(1.0, 1.0, rows, cols), None);
        }
    }

    #[test]
    fn sokoban_orthogonal_adjacency_helper() {
        assert!(is_orthogonally_adjacent((2, 2), (1, 2)));
        assert!(is_orthogonally_adjacent((2, 2), (3, 2)));
        assert!(is_orthogonally_adjacent((2, 2), (2, 1)));
        assert!(is_orthogonally_adjacent((2, 2), (2, 3)));
        assert!(!is_orthogonally_adjacent((2, 2), (2, 2)));
        assert!(!is_orthogonally_adjacent((2, 2), (1, 1)));
        assert!(!is_orthogonally_adjacent((2, 2), (4, 2)));
    }

    #[test]
    fn sokoban_arrow_geometry_points_in_each_direction() {
        let (cx, cy, len) = (100.0, 100.0, 10.0);
        let (s_up, t_up, _, _) = sokoban_arrow_geometry(cx, cy, Direction::Up, len);
        assert!(t_up.y < s_up.y && (t_up.x - s_up.x).abs() < 1e-5);
        let (s_dn, t_dn, _, _) = sokoban_arrow_geometry(cx, cy, Direction::Down, len);
        assert!(t_dn.y > s_dn.y && (t_dn.x - s_dn.x).abs() < 1e-5);
        let (s_lt, t_lt, _, _) = sokoban_arrow_geometry(cx, cy, Direction::Left, len);
        assert!(t_lt.x < s_lt.x && (t_lt.y - s_lt.y).abs() < 1e-5);
        let (s_rt, t_rt, _, _) = sokoban_arrow_geometry(cx, cy, Direction::Right, len);
        assert!(t_rt.x > s_rt.x && (t_rt.y - s_rt.y).abs() < 1e-5);
    }

    #[test]
    fn draw_obstacle_board_across_all_four_materials_without_panicking() {
        use crate::games::tiling::block::BlockType;
        use crate::games::tiling::BoardPos;

        let obstacles = [(0, 0), (0, 5), (2, 2), (5, 0), (5, 5)];
        let mut board = Board::with_obstacles(6, &obstacles);
        let placed_block = Block::new(BlockType::I);
        assert!(board.try_place(99, &placed_block, BoardPos { row: 1, col: 1 }));

        let tray_blocks: Vec<(usize, Block)> = Block::create_inventory().into_iter().take(4).enumerate().collect();
        let canvas_state = TilingCanvasState {
            invalid_flash_remaining: 8,
            invalid_cells: vec![(0, 1), (0, 2)],
            hover_pos: None,
            wheel_accum: 0.0,
        };
        let starter_guide = [(0, 0), (0, 1), (1, 0), (2, 2)]; // Includes blocked cells (0,0) and (2,2).

        for mat in DesktopMaterial::all() {
            let mut frame = TestFrame::new(968.0, 520.0);
            draw_wood_background_impl(&mut frame, 968.0, 520.0, mat);
            let bg_ops = frame.fills + frame.rects + frame.strokes;
            assert!(bg_ops > 20, "{mat:?}: background should render geometry");

            let layout = draw_tiling_scene_impl(
                &mut frame,
                &board,
                &tray_blocks,
                &canvas_state,
                None,
                None,
                Some(&CreativePattern::Heart),
                None,
                None,
                None,
                Some(&starter_guide),
                Some(0),
                None,
                1.2,
                mat,
            );
            assert_eq!(frame.save_depth, 0);
            assert!(layout.scale >= 0.45 && layout.scale <= 1.0);
            assert!(frame.fills > 0 && frame.strokes > 0);
        }

        // Grid lines cleanly skip edges adjacent to blocked cells compared to an unblocked board.
        let open_board = Board::new(6);
        let mut open_grid = TestFrame::new(968.0, 520.0);
        let mut blocked_grid = TestFrame::new(968.0, 520.0);
        draw_grid_lines_impl(&mut open_grid, &open_board, DesktopMaterial::SageFelt);
        draw_grid_lines_impl(&mut blocked_grid, &board, DesktopMaterial::SageFelt);
        assert!(
            blocked_grid.strokes < open_grid.strokes,
            "grid lines must skip dividers bordering blocked cells (blocked={}, open={})",
            blocked_grid.strokes,
            open_grid.strokes
        );

        // Starter guide overlay cleanly skips blocked cells.
        let mut blocked_only_guide = TestFrame::new(968.0, 520.0);
        draw_starter_guide_overlay(
            &mut blocked_only_guide,
            &obstacles,
            &board,
            1.0,
            DesktopMaterial::HoneyCedar,
        );
        assert_eq!(
            blocked_only_guide.fills, 0,
            "starter guide overlay must skip all blocked cells"
        );
        assert_eq!(blocked_only_guide.strokes, 0);
    }

    #[test]
    fn draw_sokoban_board_across_all_four_materials_without_panicking() {
        let mut state = SokobanState::from_key("sokoban_intro_1").expect("intro 1 exists");
        state.hint_box = state.boxes.iter().next().copied();
        state.hint_dir = Some(Direction::Left);
        state.hint_level = 3;

        for mat in DesktopMaterial::all() {
            for dir in [Direction::Up, Direction::Down, Direction::Left, Direction::Right] {
                let mut frame = TestFrame::new(968.0, 520.0);
                draw_wood_background_impl(&mut frame, 968.0, 520.0, mat);
                let layout = draw_sokoban_board_impl(&mut frame, &state, Some(state.player), Some(dir), mat);
                assert!(layout.cell_size > 16.0);
                assert!(layout.board_width > 0.0 && layout.board_height > 0.0);
                assert!(frame.fills > 0 && frame.strokes > 0 && frame.rects > 0);
            }
        }
    }

    #[test]
    fn draw_sudoku_board_across_all_sizes_and_materials() {
        use crate::games::sudoku::SudokuSize;

        let level_keys = [
            (SudokuSize::Mini4x4, "sudoku_4x4_1"),
            (SudokuSize::Mid6x6, "sudoku_6x6_1"),
            (SudokuSize::Classic9x9, "sudoku_9x9_1"),
        ];

        for (expected_size, key) in level_keys {
            let mut state = SudokuState::from_key(key).expect("built-in sudoku level exists");
            assert_eq!(state.size(), expected_size);
            let dim = state.dim();

            // Locate a fixed clue cell and three distinct empty cells so we exercise:
            // fixed plaques, player digit with conflict, pencil notes, selection + same-digit wash,
            // hover cue, hint_cell halo, and hint_exact ghost digit simultaneously.
            let mut fixed_cell = None;
            let mut empty_cells = Vec::new();
            for r in 0..dim {
                for c in 0..dim {
                    if state.is_fixed(r, c) && fixed_cell.is_none() {
                        fixed_cell = Some((r, c));
                    } else if state.value_at(r, c) == 0 {
                        empty_cells.push((r, c));
                    }
                }
            }
            let (fr, fc) = fixed_cell.expect("puzzle has fixed clues");
            let clue_val = state.value_at(fr, fc);
            assert!(empty_cells.len() >= 3, "{key} must have at least 3 empty cells");

            // 1. Place a deliberate conflict on an empty cell sharing a row/col/box with a clue if possible,
            //    otherwise place a valid digit in empty_cells[0].
            let conflict_cell = empty_cells
                .iter()
                .copied()
                .find(|&(r, c)| r == fr || c == fc || expected_size.box_index(r, c) == expected_size.box_index(fr, fc))
                .unwrap_or(empty_cells[0]);
            state.select_cell(Some(conflict_cell));
            assert!(state.input_digit(clue_val));

            // 2. Add pencil notes to a second distinct empty cell.
            let notes_cell = empty_cells
                .iter()
                .copied()
                .find(|&pos| pos != conflict_cell)
                .expect("distinct empty cell for notes");
            state.toggle_note_mode();
            state.select_cell(Some(notes_cell));
            for d in 1..=(dim as u8) {
                assert!(state.input_digit(d));
            }
            state.toggle_note_mode();

            // 3. Configure an exact hint ghost digit on a third distinct empty cell.
            let hint_cell = empty_cells
                .iter()
                .copied()
                .find(|&pos| pos != conflict_cell && pos != notes_cell)
                .expect("distinct empty cell for hint");
            let hint_digit = state.level.solution[hint_cell.0 * dim + hint_cell.1];
            state.hint_cell = Some(hint_cell);
            state.hint_exact = Some((hint_cell.0, hint_cell.1, hint_digit));
            state.hint_level = 3;

            // 4. Select the fixed clue cell so peer highlight & same-digit matching wash both run.
            state.select_cell(Some((fr, fc)));

            let viewport = Size::new(968.0, 560.0);
            let expected_layout = compute_sudoku_board_layout(dim, viewport).expect("valid layout");
            let expected_texts = state.filled_count() + 1 + dim; // filled digits + 1 ghost + `dim` pencil notes

            for mat in DesktopMaterial::all() {
                let mut frame = TestFrame::new(viewport.width, viewport.height);
                draw_wood_background_impl(&mut frame, viewport.width, viewport.height, mat);
                let layout = draw_sudoku_board_impl(&mut frame, &state, Some(notes_cell), mat)
                    .expect("sudoku layout should succeed");
                assert_eq!(layout, expected_layout, "{key} ({mat:?}): exact layout parity");
                assert!(frame.fills > 0 && frame.strokes > 0 && frame.rects > 0);
                assert_eq!(
                    frame.texts, expected_texts,
                    "{key} ({mat:?}): expected {expected_texts} rendered digits/notes/ghost"
                );
            }

            // Zero-size viewport safely returns None with zero draw calls.
            let mut zero_frame = TestFrame::new(0.0, 0.0);
            assert_eq!(
                draw_sudoku_board_impl(&mut zero_frame, &state, None, DesktopMaterial::SunlitBirch),
                None
            );
            assert_eq!(zero_frame.fills, 0);
            assert_eq!(zero_frame.texts, 0);
        }
    }

    #[test]
    fn draw_tiling_scene_for_material_with_custom_blueprint_across_all_materials() {
        use crate::games::tiling::CustomBlueprint;

        let bp_cells = vec![(1, 2), (1, 3), (1, 4), (2, 2), (2, 3), (2, 4), (3, 3)];
        let bp = CustomBlueprint::new("Workshop Lantern", bp_cells.clone()).expect("valid blueprint");

        let mut tiling_bp = TilingState::new();
        tiling_bp.start_custom_blueprint(bp);
        assert!(tiling_bp.creative_pattern.is_none());
        assert!(tiling_bp.custom_blueprint.is_some());

        let mut tiling_plain = TilingState::new();
        tiling_plain.start_game(crate::games::tiling::GameMode::FreePlay);
        assert!(tiling_plain.creative_pattern.is_none());
        assert!(tiling_plain.custom_blueprint.is_none());

        let canvas_state = TilingCanvasState::default();
        let meta = MetaState::with_data_dir(None);

        for mat in DesktopMaterial::all() {
            let mut frame_plain = TestFrame::new(968.0, 520.0);
            let mut frame_bp = TestFrame::new(968.0, 520.0);

            let layout_plain = draw_tiling_scene_for_material_impl(
                &mut frame_plain,
                &tiling_plain,
                &canvas_state,
                &meta,
                mat,
                None,
                None,
            );
            let layout_bp =
                draw_tiling_scene_for_material_impl(&mut frame_bp, &tiling_bp, &canvas_state, &meta, mat, None, None);

            assert_eq!(layout_bp, layout_plain);
            assert_eq!(frame_bp.save_depth, 0);
            assert!(
                frame_bp.fills > frame_plain.fills,
                "{mat:?}: custom blueprint must render golden silhouette fills (bp={}, plain={})",
                frame_bp.fills,
                frame_plain.fills
            );
            assert!(
                frame_bp.strokes > frame_plain.strokes,
                "{mat:?}: custom blueprint must render golden silhouette outlines (bp={}, plain={})",
                frame_bp.strokes,
                frame_plain.strokes
            );
        }

        // Direct overlay helper skips permanently blocked cells cleanly.
        let blocked_board = Board::with_obstacles(11, &bp_cells);
        let mut skipped_frame = TestFrame::new(968.0, 520.0);
        draw_target_cells_overlay_impl(
            &mut skipped_frame,
            &bp_cells,
            Some(&blocked_board),
            DesktopMaterial::SageFelt,
        );
        assert_eq!(skipped_frame.fills, 0, "blocked blueprint cells must be skipped");
        assert_eq!(skipped_frame.strokes, 0, "blocked blueprint cells must draw no borders");

        // Standalone overlay helper (without board filter) renders all provided cells.
        let mut raw_frame = TestFrame::new(968.0, 520.0);
        draw_target_cells_overlay_impl(&mut raw_frame, &bp_cells, None, DesktopMaterial::HoneyCedar);
        assert_eq!(raw_frame.fills, bp_cells.len());
        assert!(raw_frame.strokes >= bp_cells.len());
    }
}
