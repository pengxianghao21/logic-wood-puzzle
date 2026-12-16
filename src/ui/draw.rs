// UI draw submodule: hand-carved wood render functions.
// Material system derived from logo.svg: #wood gradient (#B9783E→#7B4B2A→#3A2318),
// grain strokes (warm #F4C184@0.16, dark #2E1A12@0.18), feDropShadow (#2A160B@0.20).
// Light source: top-left. iced canvas has no native gradient/blur, so we simulate
// via multi-band interpolation (gradient) and hard-offset + layered alpha (blur).

use iced::widget::canvas;
use iced::{Color, Point, Size};

use crate::games::tiling::animation::{
    ParticleKind, WinAnimation, WinPhase, BREATHE_END, PARTICLE_END, WIN_TOTAL_FRAMES,
};
use crate::games::tiling::compute_tray_layout;
use crate::games::tiling::{
    Block, Board, GrainDirection, HintHighlight, I18n, I18nKey, NotchPos, TextureSig, TilingCanvasState, TilingState,
};
use crate::games::tiling::{
    BOARD_OFFSET_X, BOARD_OFFSET_Y, CELL_SIZE, GRID_LINE_WIDTH, INVALID_FLASH_FRAMES, TRAY_CELL_SIZE, TRAY_COLUMNS,
    TRAY_COL_WIDTH,
};
use crate::meta::MetaState;

use super::{
    cjk_font, BG_BOTTOM, BG_TOP, CELL_EMPTY_COLOR, GRID_COLOR, SHADOW_COLOR, TEXT_CREAM, TRAY_BG, WOOD_FRAME,
    WOOD_RECESS,
};

// Logo grain stroke colors (see docs/visual-system.md material system).
const GRAIN_WARM: Color = Color::from_rgba(0.96, 0.76, 0.52, 0.16); // #F4C184@0.16
const GRAIN_DARK: Color = Color::from_rgba(0.18, 0.10, 0.07, 0.18); // #2E1A12@0.18

// Win-feedback colors (spec §13): warm breathe overlay + creature silhouette/eyes.
const WIN_BREATHE_RGB: (f32, f32, f32) = (0.910, 0.639, 0.235); // #E8A33C
const CREATURE_DARK: Color = Color::from_rgba(0.165, 0.086, 0.043, 0.85); // #2A160B@0.85
const EYE_RGB: (f32, f32, f32) = (0.910, 0.769, 0.290); // #E8C44A

/// Wood block cell: base fill + top-left bevel highlight + bottom-right shadow +
/// grain lines. The grain direction, knot dots, and corner notch vary by
/// `texture_sig` so each BlockType carries a texture signature as a third
/// color-blind redundancy layer alongside hue and block geometry (spec §2/§5).
/// Non-block surfaces pass `TextureSig::plain()` for the original uniform grain.
pub fn draw_wood_cell(
    frame: &mut canvas::Frame,
    x: f32,
    y: f32,
    size: f32,
    base_color: Color,
    texture_sig: TextureSig,
) {
    let inset = 1.0;
    let ix = x + inset;
    let iy = y + inset;
    let is = size - inset * 2.0;

    // Shadow layer (bottom-right offset, darker base).
    let darker = Color::from_rgba(
        (base_color.r * 0.72).min(1.0),
        (base_color.g * 0.72).min(1.0),
        (base_color.b * 0.72).min(1.0),
        base_color.a,
    );
    frame.fill_rectangle(Point::new(ix, iy), Size::new(is, is), darker);

    // Top-half lighter band (simulates wood grain catching light from top-left).
    let top_half = is * 0.55;
    let lighter = Color::from_rgba(
        (base_color.r * 1.08 + 0.06).min(1.0),
        (base_color.g * 1.08 + 0.06).min(1.0),
        (base_color.b * 1.08 + 0.06).min(1.0),
        base_color.a,
    );
    frame.fill_rectangle(Point::new(ix, iy), Size::new(is, top_half), lighter);

    // Top-left bevel highlight (carved-wood edge, warm tint).
    let bevel_hl = canvas::Stroke::default()
        .with_color(Color::from_rgba(0.96, 0.76, 0.52, 0.40)) // warm grain tone
        .with_width(1.5);
    frame.stroke(
        &canvas::Path::line(Point::new(ix, iy), Point::new(ix + is, iy)),
        bevel_hl,
    );
    frame.stroke(
        &canvas::Path::line(Point::new(ix, iy), Point::new(ix, iy + is)),
        bevel_hl,
    );

    // Bottom-right shadow edge (recessed bevel).
    let bevel_sh = canvas::Stroke::default()
        .with_color(Color::from_rgba(0.0, 0.0, 0.0, 0.28))
        .with_width(1.0);
    frame.stroke(
        &canvas::Path::line(Point::new(ix, iy + is), Point::new(ix + is, iy + is)),
        bevel_sh,
    );
    frame.stroke(
        &canvas::Path::line(Point::new(ix + is, iy), Point::new(ix + is, iy + is)),
        bevel_sh,
    );

    // Grain lines: direction varies by texture signature (warm + dark fiber).
    // Widths and round caps per spec §1.3 (warm 2.0px, dark 1.4px, round cap).
    let grain_warm_stroke = canvas::Stroke::default()
        .with_color(GRAIN_WARM)
        .with_width(2.0)
        .with_line_cap(canvas::LineCap::Round);
    let grain_dark_stroke = canvas::Stroke::default()
        .with_color(GRAIN_DARK)
        .with_width(1.4)
        .with_line_cap(canvas::LineCap::Round);
    let (g1, g2) = match texture_sig.grain {
        GrainDirection::Horizontal => {
            let gy1 = iy + is * 0.35;
            let gy2 = iy + is * 0.68;
            (
                canvas::Path::line(Point::new(ix + 2.0, gy1), Point::new(ix + is - 2.0, gy1)),
                canvas::Path::line(Point::new(ix + 2.0, gy2), Point::new(ix + is - 2.0, gy2)),
            )
        }
        GrainDirection::Vertical => {
            let gx1 = ix + is * 0.35;
            let gx2 = ix + is * 0.68;
            (
                canvas::Path::line(Point::new(gx1, iy + 2.0), Point::new(gx1, iy + is - 2.0)),
                canvas::Path::line(Point::new(gx2, iy + 2.0), Point::new(gx2, iy + is - 2.0)),
            )
        }
        GrainDirection::Diagonal => (
            canvas::Path::line(
                Point::new(ix + 2.0, iy + is * 0.35),
                Point::new(ix + is - 2.0, iy + is * 0.68),
            ),
            canvas::Path::line(
                Point::new(ix + 2.0, iy + is * 0.68),
                Point::new(ix + is - 2.0, iy + is - 2.0),
            ),
        ),
    };
    frame.stroke(&g1, grain_warm_stroke);
    frame.stroke(&g2, grain_dark_stroke);

    // Knot dots on the primary grain line (color-blind redundancy, zero heap allocation).
    // Spec §1.3: elliptical/concentric, r=1.5–2.5px, #2E1A12@0.22.
    if texture_sig.knots > 0 {
        let knot_color = Color::from_rgba(0.18, 0.10, 0.07, 0.22);
        let knot_radius = (is * 0.06).clamp(1.5, 2.5);
        let n = texture_sig.knots as f32;
        for k in 0..texture_sig.knots {
            let t = (k as f32 + 1.0) / (n + 1.0);
            let kp = match texture_sig.grain {
                GrainDirection::Horizontal => Point::new(ix + is * t, iy + is * 0.35),
                GrainDirection::Vertical => Point::new(ix + is * 0.35, iy + is * t),
                GrainDirection::Diagonal => Point::new(ix + 2.0 + (is - 4.0) * t, iy + is * 0.35 + (is * 0.33) * t),
            };
            frame.fill(&canvas::Path::circle(kp, knot_radius), knot_color);
        }
    }

    // Notch: short dark stroke at a corner (color-blind redundancy).
    if texture_sig.notch != NotchPos::None {
        let notch_stroke = canvas::Stroke::default()
            .with_color(Color::from_rgba(0.10, 0.05, 0.03, 0.6))
            .with_width(1.5);
        let n = is * 0.22;
        match texture_sig.notch {
            NotchPos::None => {}
            NotchPos::TopLeft => {
                frame.stroke(
                    &canvas::Path::line(Point::new(ix + 2.0, iy + 2.0), Point::new(ix + n, iy + n)),
                    notch_stroke,
                );
            }
            NotchPos::BottomRight => {
                frame.stroke(
                    &canvas::Path::line(
                        Point::new(ix + is - n, iy + is - n),
                        Point::new(ix + is - 2.0, iy + is - 2.0),
                    ),
                    notch_stroke,
                );
            }
        }
    }
}

/// Wood background: warm vertical gradient (walnut→espresso) + grain specks.
pub fn draw_wood_background(frame: &mut canvas::Frame, width: f32, height: f32) {
    let steps = 40;
    let band_h = height / steps as f32;
    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let color = Color::from_rgb(
            BG_TOP.r + (BG_BOTTOM.r - BG_TOP.r) * t,
            BG_TOP.g + (BG_BOTTOM.g - BG_TOP.g) * t,
            BG_TOP.b + (BG_BOTTOM.b - BG_TOP.b) * t,
        );
        frame.fill_rectangle(
            Point::new(0.0, i as f32 * band_h),
            Size::new(width, band_h + 1.0),
            color,
        );
    }

    // Grain specks (warm flecks on dark wood).
    let dot_color = Color::from_rgba(0.96, 0.76, 0.52, 0.06);
    let mut seed: u32 = 42;
    for _ in 0..80 {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        let dx = (seed % (width as u32).max(1)) as f32;
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        let dy = (seed % (height as u32).max(1)) as f32;
        frame.fill_rectangle(Point::new(dx, dy), Size::new(2.0, 2.0), dot_color);
    }
}

/// Wood panel (board base): wood frame + recessed play surface + shadow.
/// Per spec §3: soft shadow + WOOD_FRAME outer + WOOD_RECESS inner recess.
pub fn draw_wood_panel(frame: &mut canvas::Frame, x: f32, y: f32, w: f32, h: f32) {
    let pad = 6.0;
    // Drop shadow (3-layer hard-offset to simulate blur, per spec §3.1).
    for (offset, alpha) in [(4.0, 0.24f32), (8.0, 0.12), (12.0, 0.06)] {
        let shadow = Color::from_rgba(SHADOW_COLOR.r, SHADOW_COLOR.g, SHADOW_COLOR.b, alpha);
        frame.fill_rectangle(
            Point::new(x - pad, y - pad + offset),
            Size::new(w + pad * 2.0, h + pad * 2.0),
            shadow,
        );
    }
    // Outer frame (WOOD_FRAME).
    frame.fill_rectangle(
        Point::new(x - pad, y - pad),
        Size::new(w + pad * 2.0, h + pad * 2.0),
        WOOD_FRAME,
    );
    // Recessed play surface (WOOD_RECESS).
    frame.fill_rectangle(Point::new(x, y), Size::new(w, h), WOOD_RECESS);
    // Top-left highlight edge on frame.
    let hl = canvas::Stroke::default()
        .with_color(Color::from_rgba(0.722, 0.471, 0.243, 0.50)) // #B9783E@0.50
        .with_width(2.0);
    frame.stroke(
        &canvas::Path::line(Point::new(x - pad, y - pad), Point::new(x + w + pad, y - pad)),
        hl,
    );
    frame.stroke(
        &canvas::Path::line(Point::new(x - pad, y - pad), Point::new(x - pad, y + h + pad)),
        hl,
    );
    // Bottom-right shadow edge on frame.
    let sh = canvas::Stroke::default()
        .with_color(Color::from_rgba(0.227, 0.137, 0.094, 0.40)) // #3A2318@0.40
        .with_width(2.0);
    frame.stroke(
        &canvas::Path::line(Point::new(x - pad, y + h + pad), Point::new(x + w + pad, y + h + pad)),
        sh,
    );
    frame.stroke(
        &canvas::Path::line(Point::new(x + w + pad, y - pad), Point::new(x + w + pad, y + h + pad)),
        sh,
    );
    // Recess shadow edge (top-left of inner surface).
    let recess_sh = canvas::Stroke::default()
        .with_color(Color::from_rgba(SHADOW_COLOR.r, SHADOW_COLOR.g, SHADOW_COLOR.b, 0.40))
        .with_width(1.5);
    frame.stroke(&canvas::Path::line(Point::new(x, y), Point::new(x + w, y)), recess_sh);
    frame.stroke(&canvas::Path::line(Point::new(x, y), Point::new(x, y + h)), recess_sh);
}

/// Draw board cells (placed wooden blocks and empty recess slots).
pub fn draw_board_cells(frame: &mut canvas::Frame, board: &Board) {
    for r in 0..board.rows {
        for c in 0..board.active_cols {
            let x = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
            let y = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
            match board.grid[r][c] {
                Some(block_id) => {
                    if let Some(pb) = board.placed_blocks.iter().find(|pb| pb.block_id == block_id) {
                        let color = Block::color(pb.block.block_type);
                        draw_wood_cell(frame, x, y, CELL_SIZE, color, Block::texture_sig(pb.block.block_type));
                    }
                }
                None => {
                    frame.fill_rectangle(Point::new(x, y), Size::new(CELL_SIZE, CELL_SIZE), CELL_EMPTY_COLOR);
                }
            }
        }
    }
}

/// Draw grid divider lines across the active board area.
pub fn draw_grid_lines(frame: &mut canvas::Frame, board: &Board) {
    let board_w = board.active_cols as f32 * CELL_SIZE;
    let board_h = board.rows as f32 * CELL_SIZE;
    let stroke = canvas::Stroke::default()
        .with_color(GRID_COLOR)
        .with_width(GRID_LINE_WIDTH);
    for r in 0..=board.rows {
        let y = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
        frame.stroke(
            &canvas::Path::line(Point::new(BOARD_OFFSET_X, y), Point::new(BOARD_OFFSET_X + board_w, y)),
            stroke,
        );
    }
    for c in 0..=board.active_cols {
        let x = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
        frame.stroke(
            &canvas::Path::line(Point::new(x, BOARD_OFFSET_Y), Point::new(x, BOARD_OFFSET_Y + board_h)),
            stroke,
        );
    }
}

/// Draw transient terracotta flash over invalid placement cells.
pub fn draw_invalid_flash(frame: &mut canvas::Frame, state: &TilingCanvasState, board: &Board) {
    if state.invalid_flash_remaining > 0 {
        let alpha = (state.invalid_flash_remaining as f32 / INVALID_FLASH_FRAMES as f32) * 0.4;
        let flash_color = Color::from_rgba(0.851, 0.380, 0.310, alpha); // terracotta #D9614F
        for &(r, c) in &state.invalid_cells {
            if r < board.rows && c < board.active_cols {
                let x = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
                let y = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
                frame.fill_rectangle(Point::new(x, y), Size::new(CELL_SIZE, CELL_SIZE), flash_color);
            }
        }
    }
}

/// Draw tiered hint highlights on the board (LOG-8 four-level hints).
/// L1 Nudge highlights the most constrained empty cells; L3 Exact previews a placement.
/// L2 Direction highlights the target block in the tray and is rendered by `draw_tray`.
pub fn draw_hint_highlight(frame: &mut canvas::Frame, hint: &HintHighlight) {
    match hint {
        HintHighlight::Nudge { cells } => {
            let fill = Color::from_rgba(0.910, 0.769, 0.290, 0.22); // honey #E8C44A
            let border = canvas::Stroke::default()
                .with_color(Color::from_rgba(0.910, 0.769, 0.290, 0.7)) // honey #E8C44A
                .with_width(2.0);
            for cell in cells {
                let x = BOARD_OFFSET_X + cell.col as f32 * CELL_SIZE;
                let y = BOARD_OFFSET_Y + cell.row as f32 * CELL_SIZE;
                frame.fill_rectangle(Point::new(x, y), Size::new(CELL_SIZE, CELL_SIZE), fill);
                frame.stroke_rectangle(Point::new(x, y), Size::new(CELL_SIZE, CELL_SIZE), border);
            }
        }
        HintHighlight::Direction { .. } => {
            // Rendered in draw_tray (the block lives in the tray).
        }
        HintHighlight::Exact { block, origin, .. } => {
            let base_color = Block::color(block.block_type);
            let hint_color = Color::from_rgba(base_color.r, base_color.g, base_color.b, 0.45);
            let hint_border = canvas::Stroke::default()
                .with_color(Color::from_rgba(0.435, 0.682, 0.353, 0.8)) // sage #6FAE5A
                .with_width(2.0);
            for &(dr, dc) in &block.cells {
                let r = origin.row as i8 + dr;
                let c = origin.col as i8 + dc;
                if r >= 0 && c >= 0 {
                    let x = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
                    let y = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
                    frame.fill_rectangle(Point::new(x, y), Size::new(CELL_SIZE, CELL_SIZE), hint_color);
                    frame.stroke_rectangle(Point::new(x, y), Size::new(CELL_SIZE, CELL_SIZE), hint_border);
                }
            }
        }
    }
}

/// Draw the board snap preview and dragged block following the cursor.
pub fn draw_drag_preview(frame: &mut canvas::Frame, tiling: &TilingState) {
    if let Some(ref drag) = tiling.dragging {
        if let Some(snap) = drag.snap_pos {
            let valid = tiling.board.is_valid_placement(&drag.block, snap);
            let preview_color = if valid {
                let base = Block::color(drag.block.block_type);
                Color::from_rgba(base.r, base.g, base.b, 0.35)
            } else {
                Color::from_rgba(0.851, 0.380, 0.310, 0.30) // terracotta #D9614F@0.30
            };
            for &(dr, dc) in &drag.block.cells {
                let r = snap.row as i8 + dr;
                let c = snap.col as i8 + dc;
                if r >= 0 && c >= 0 {
                    let x = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
                    let y = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
                    frame.fill_rectangle(Point::new(x, y), Size::new(CELL_SIZE, CELL_SIZE), preview_color);
                }
            }
        }

        // Wood block following cursor + drop shadow.
        let block_color = Block::color(drag.block.block_type);
        let drag_color = Color::from_rgba(block_color.r, block_color.g, block_color.b, 0.75);
        let min_r = drag.block.cells.iter().map(|c| c.0).min().unwrap_or(0) as f32;
        let max_r = drag.block.cells.iter().map(|c| c.0).max().unwrap_or(0) as f32;
        let min_c = drag.block.cells.iter().map(|c| c.1).min().unwrap_or(0) as f32;
        let max_c = drag.block.cells.iter().map(|c| c.1).max().unwrap_or(0) as f32;
        let bw = (max_c - min_c + 1.0) * CELL_SIZE;
        let bh = (max_r - min_r + 1.0) * CELL_SIZE;
        let base_x = drag.cursor_pos.0 - bw / 2.0;
        let base_y = drag.cursor_pos.1 - bh / 2.0;

        // Drop shadow (#2A160B@0.18, per spec §9).
        let shadow_offset = 3.0;
        let shadow_color = Color::from_rgba(0.165, 0.086, 0.043, 0.18); // #2A160B
        for &(dr, dc) in &drag.block.cells {
            let x = base_x + (dc as f32 - min_c) * CELL_SIZE + shadow_offset;
            let y = base_y + (dr as f32 - min_r) * CELL_SIZE + shadow_offset;
            frame.fill_rectangle(Point::new(x, y), Size::new(CELL_SIZE, CELL_SIZE), shadow_color);
        }
        // Dragged block body.
        for &(dr, dc) in &drag.block.cells {
            let x = base_x + (dc as f32 - min_c) * CELL_SIZE;
            let y = base_y + (dr as f32 - min_r) * CELL_SIZE;
            draw_wood_cell(
                frame,
                x,
                y,
                CELL_SIZE,
                drag_color,
                Block::texture_sig(drag.block.block_type),
            );
        }
    }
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

/// Draw the multi-column block tray with a dynamically sized wood-toned panel.
pub fn draw_tray(frame: &mut canvas::Frame, tiling: &TilingState, meta: &MetaState, tray_start_x: f32) {
    let layout = compute_tray_layout(&tiling.tray_blocks, tray_start_x);
    let tray_w = TRAY_COL_WIDTH * TRAY_COLUMNS as f32;
    let min_tray_h = tiling.board.rows as f32 * CELL_SIZE + 20.0;
    let tray_h = compute_tray_panel_height(&layout, &tiling.tray_blocks, min_tray_h);
    frame.fill_rectangle(
        Point::new(tray_start_x - 8.0, BOARD_OFFSET_Y - 10.0),
        Size::new(tray_w + 16.0, tray_h),
        TRAY_BG,
    );

    frame.fill_text(canvas::Text {
        content: I18n::t(&meta.language, I18nKey::Tray).to_string(),
        position: Point::new(tray_start_x, BOARD_OFFSET_Y - 2.0),
        color: TEXT_CREAM,
        size: iced::Pixels(13.0),
        font: cjk_font(meta.cjk_available),
        ..canvas::Text::default()
    });

    let dir_target = match tiling.hint_highlight {
        Some(HintHighlight::Direction { block_id, .. }) => Some(block_id),
        _ => None,
    };
    for (id, bx, by) in &layout {
        if let Some((_, block)) = tiling.tray_blocks.iter().find(|(bid, _)| bid == id) {
            let color = Block::color(block.block_type);
            let sig = Block::texture_sig(block.block_type);
            for &(r, c) in &block.cells {
                let x = bx + c as f32 * TRAY_CELL_SIZE;
                let y = by + r as f32 * TRAY_CELL_SIZE;
                draw_wood_cell(frame, x, y, TRAY_CELL_SIZE, color, sig);
            }
            if Some(*id) == dir_target {
                let min_r = block.cells.iter().map(|c| c.0).min().unwrap_or(0) as f32;
                let max_r = block.cells.iter().map(|c| c.0).max().unwrap_or(0) as f32;
                let min_c = block.cells.iter().map(|c| c.1).min().unwrap_or(0) as f32;
                let max_c = block.cells.iter().map(|c| c.1).max().unwrap_or(0) as f32;
                let x = bx + min_c * TRAY_CELL_SIZE - 3.0;
                let y = by + min_r * TRAY_CELL_SIZE - 3.0;
                let w = (max_c - min_c + 1.0) * TRAY_CELL_SIZE + 6.0;
                let h = (max_r - min_r + 1.0) * TRAY_CELL_SIZE + 6.0;
                let ring = canvas::Stroke::default()
                    .with_color(Color::from_rgba(0.95, 0.60, 0.10, 0.85))
                    .with_width(2.5);
                frame.stroke_rectangle(Point::new(x, y), Size::new(w, h), ring);
            }
        }
    }
}

/// Draw target cell outlines for the active creative pattern.
pub fn draw_creative_pattern(frame: &mut canvas::Frame, tiling: &TilingState) {
    if let Some(ref pattern) = tiling.creative_pattern {
        let targets = pattern.target_cells();
        let border_color = Color::from_rgba(0.310, 0.659, 0.627, 0.35); // teal #4FA8A0
        let border_stroke = canvas::Stroke::default()
            .with_color(Color::from_rgba(0.310, 0.659, 0.627, 0.50)) // teal #4FA8A0
            .with_width(1.5);
        for &(r, c) in &targets {
            if r < tiling.board.rows && c < tiling.board.active_cols {
                let x = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
                let y = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
                if tiling.board.grid[r][c].is_none() {
                    frame.fill_rectangle(Point::new(x, y), Size::new(CELL_SIZE, CELL_SIZE), border_color);
                    frame.stroke_rectangle(Point::new(x, y), Size::new(CELL_SIZE, CELL_SIZE), border_stroke);
                }
            }
        }
    }
}

/// Draw the short bounce-glow animation when a block snaps onto the board.
pub fn draw_place_animation(frame: &mut canvas::Frame, tiling: &TilingState) {
    if let Some(ref anim) = tiling.place_anim {
        if let Some(pb) = tiling
            .board
            .placed_blocks
            .iter()
            .find(|pb| pb.block_id == anim.block_id)
        {
            // Elastic bounce scale from 1.08 back to 1.0 over 8 frames.
            let progress = 1.0 - (anim.frames_remaining as f32 / 8.0);
            let scale = 1.0 + 0.08 * (1.0 - progress) * (std::f32::consts::PI * progress).sin();
            let glow_alpha = 0.3 * (1.0 - progress);
            let color = Block::color(pb.block.block_type);
            let glow = Color::from_rgba(color.r, color.g, color.b, glow_alpha);

            for &(dr, dc) in &pb.block.cells {
                let r = pb.origin.row as i8 + dr;
                let c = pb.origin.col as i8 + dc;
                if r >= 0 && c >= 0 {
                    let cx = BOARD_OFFSET_X + c as f32 * CELL_SIZE + CELL_SIZE / 2.0;
                    let cy = BOARD_OFFSET_Y + r as f32 * CELL_SIZE + CELL_SIZE / 2.0;
                    let s = CELL_SIZE * scale;
                    let x = cx - s / 2.0;
                    let y = cy - s / 2.0;
                    // Soft glow halo.
                    frame.fill_rectangle(Point::new(x - 2.0, y - 2.0), Size::new(s + 4.0, s + 4.0), glow);
                }
            }
        }
    }
}

/// Draw the three-phase win feedback (spec §13): warm breathing overlay →
/// wood-shaving/sparkle particles → corner creature awaken. Replaces the old
/// `draw_win_particles` square-particle renderer.
///
/// Corner creature silhouettes are **always** rendered (spec §13.3 "default
/// dormant"): dark bodies sit at the four board corners during normal play,
/// and gold eyes fade in only during the Awaken phase. Win-specific overlays
/// (breathe / particles) are drawn on top of the persistent silhouettes.
pub fn draw_win_feedback(frame: &mut canvas::Frame, tiling: &TilingState) {
    let board_w = tiling.board.active_cols as f32 * CELL_SIZE;
    let board_h = tiling.board.rows as f32 * CELL_SIZE;

    // Always render corner creature silhouettes (spec §13.3 "default dormant").
    let eye_alpha = creature_eye_alpha(tiling.win_anim.as_ref());
    draw_corner_creatures(frame, BOARD_OFFSET_X, BOARD_OFFSET_Y, board_w, board_h, eye_alpha);

    if let Some(ref anim) = tiling.win_anim {
        match anim.phase() {
            WinPhase::Breathe => {
                // 0–200ms: warm overlay fades in then out (a single breathe).
                let t = anim.frame as f32 / BREATHE_END as f32;
                let alpha = 0.25 * (std::f32::consts::PI * t).sin();
                let overlay = Color::from_rgba(WIN_BREATHE_RGB.0, WIN_BREATHE_RGB.1, WIN_BREATHE_RGB.2, alpha);
                frame.fill_rectangle(
                    Point::new(BOARD_OFFSET_X, BOARD_OFFSET_Y),
                    Size::new(board_w, board_h),
                    overlay,
                );
            }
            WinPhase::Particles => {
                for p in &anim.particles {
                    let alpha = p.life.clamp(0.0, 1.0);
                    if alpha <= 0.0 {
                        continue;
                    }
                    let color = Color::from_rgba(p.color.r, p.color.g, p.color.b, alpha);
                    match p.kind {
                        ParticleKind::WoodShaving => {
                            // 4×2 rotating rectangle built as a 4-point path.
                            let (hw, hh) = (2.0_f32, 1.0_f32);
                            let cos = p.rotation.cos();
                            let sin = p.rotation.sin();
                            let corners = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)];
                            let path = canvas::Path::new(|b| {
                                for (k, &(dx, dy)) in corners.iter().enumerate() {
                                    let rx = p.x + dx * cos - dy * sin;
                                    let ry = p.y + dx * sin + dy * cos;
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
                            // 3px gold dot — small filled circle with twinkle.
                            let twinkle = 0.6 + 0.4 * (anim.frame as f32 * 0.8).sin();
                            let sparkle_color =
                                Color::from_rgba(p.color.r, p.color.g, p.color.b, (alpha * twinkle).clamp(0.0, 1.0));
                            let path = canvas::Path::new(|b| {
                                b.circle(Point::new(p.x, p.y), 1.5);
                            });
                            frame.fill(&path, sparkle_color);
                        }
                    }
                }
            }
            WinPhase::Awaken => {
                // Eyes already drawn above via draw_corner_creatures.
            }
        }
    }
}

/// Creature eye alpha derived from win animation state (spec §13.3).
/// Returns 0.0 (dormant — no eyes) when no animation is active or during
/// Breathe/Particles phases. During Awaken the curve has three beats:
/// fade-in (t∈[0,0.4]) → blink dip (gaussian at t=0.5) → fade-out (t∈[0.6,1]),
/// so eyes dissipate before `win_anim` clears instead of snapping off.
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

/// Draw the four corner creature silhouettes (spec §13.3). The dark body is
/// always rendered (dormant baseline); gold eyes fade in + blink only when
/// `eye_alpha > 0` (during the Awaken phase).
fn draw_corner_creatures(frame: &mut canvas::Frame, ox: f32, oy: f32, w: f32, h: f32, eye_alpha: f32) {
    let size = 26.0;
    let s = size / 48.0;
    // Body path centroid: x=24/48 (symmetric), y=30/48 (path spans y=[16,44]).
    // Offset by centroid so the silhouette center sits on the board corner,
    // making all four corners symmetric (spec §13.3 acceptance criterion).
    let half_x = 24.0 / 48.0 * size;
    let half_y = 30.0 / 48.0 * size;
    let corners = [
        (ox - half_x, oy - half_y),
        (ox + w - half_x, oy - half_y),
        (ox - half_x, oy + h - half_y),
        (ox + w - half_x, oy + h - half_y),
    ];
    for &(cx, cy) in &corners {
        // Creature body: closed cubic-bezier silhouette (spec §13 SVG path).
        let body = canvas::Path::new(|b| {
            b.move_to(Point::new(cx + 8.0 * s, cy + 40.0 * s));
            b.bezier_curve_to(
                Point::new(cx + 6.0 * s, cy + 30.0 * s),
                Point::new(cx + 10.0 * s, cy + 18.0 * s),
                Point::new(cx + 24.0 * s, cy + 16.0 * s),
            );
            b.bezier_curve_to(
                Point::new(cx + 38.0 * s, cy + 18.0 * s),
                Point::new(cx + 42.0 * s, cy + 30.0 * s),
                Point::new(cx + 40.0 * s, cy + 40.0 * s),
            );
            b.bezier_curve_to(
                Point::new(cx + 36.0 * s, cy + 44.0 * s),
                Point::new(cx + 12.0 * s, cy + 44.0 * s),
                Point::new(cx + 8.0 * s, cy + 40.0 * s),
            );
            b.close();
        });
        frame.fill(&body, CREATURE_DARK);

        if eye_alpha > 0.0 {
            let eye_color = Color::from_rgba(EYE_RGB.0, EYE_RGB.1, EYE_RGB.2, eye_alpha);
            let eye_radius = 2.2 * s; // spec §13.3 SVG: <circle r="2.2">, scaled with body
            for &(ex, ey) in &[(20.0, 27.0), (28.0, 27.0)] {
                let eye_path = canvas::Path::new(|b| {
                    b.circle(Point::new(cx + ex * s, cy + ey * s), eye_radius);
                });
                frame.fill(&eye_path, eye_color);
            }
        }
    }
}

// === Memory Match rendering ===

use crate::games::memory::{Card, CardState, MemoryState};

/// Default card pixel size for the memory grid (sized so 5×6 Hard fits inside a 600px window).
pub const MEM_CARD_SIZE: f32 = 72.0;
/// Inter-card gap for the memory grid.
pub const MEM_CARD_GAP: f32 = 6.0;
/// Grid origin offset from the canvas top-left.
pub const MEM_GRID_OFFSET_X: f32 = 60.0;
pub const MEM_GRID_OFFSET_Y: f32 = 16.0;

/// Resolved layout metrics for the Memory Match card grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MemoryGridLayout {
    pub card_size: f32,
    pub gap: f32,
    pub offset_x: f32,
    pub offset_y: f32,
}

/// Compute Memory Match grid metrics that fit inside `bounds` without clipping.
///
/// When `bounds` fits the nominal `MEM_CARD_SIZE` at `(MEM_GRID_OFFSET_X, MEM_GRID_OFFSET_Y)`,
/// returns those exact coordinates to stay aligned with fixed-offset hit-testing; when `bounds`
/// is tighter (e.g. small windows or responsive layouts), scales cards down and centers the grid.
/// Returns `None` if `rows == 0` or `cols == 0`.
pub fn compute_memory_grid_layout(rows: usize, cols: usize, bounds: Size) -> Option<MemoryGridLayout> {
    if rows == 0 || cols == 0 {
        return None;
    }
    let nominal_w = MEM_GRID_OFFSET_X * 2.0 + cols as f32 * MEM_CARD_SIZE + (cols - 1) as f32 * MEM_CARD_GAP;
    let nominal_h = MEM_GRID_OFFSET_Y * 2.0 + rows as f32 * MEM_CARD_SIZE + (rows - 1) as f32 * MEM_CARD_GAP;
    if bounds.width >= nominal_w && bounds.height >= nominal_h {
        return Some(MemoryGridLayout {
            card_size: MEM_CARD_SIZE,
            gap: MEM_CARD_GAP,
            offset_x: MEM_GRID_OFFSET_X,
            offset_y: MEM_GRID_OFFSET_Y,
        });
    }

    let margin_x = (bounds.width * 0.06).clamp(8.0, MEM_GRID_OFFSET_X);
    let margin_y = (bounds.height * 0.04).clamp(8.0, MEM_GRID_OFFSET_Y);
    let avail_w = (bounds.width - margin_x * 2.0).max(1.0);
    let avail_h = (bounds.height - margin_y * 2.0).max(1.0);

    let mut gap = MEM_CARD_GAP;
    if (cols - 1) as f32 * gap >= avail_w * 0.45 || (rows - 1) as f32 * gap >= avail_h * 0.45 {
        gap = 2.0;
    }
    let max_w = (avail_w - gap * (cols - 1) as f32) / cols as f32;
    let max_h = (avail_h - gap * (rows - 1) as f32) / rows as f32;
    let card_size = max_w.min(max_h).clamp(16.0, MEM_CARD_SIZE);

    let grid_w = cols as f32 * card_size + (cols - 1) as f32 * gap;
    let grid_h = rows as f32 * card_size + (rows - 1) as f32 * gap;
    let offset_x = ((bounds.width - grid_w) * 0.5).max(0.0);
    let offset_y = ((bounds.height - grid_h) * 0.5).max(0.0);

    Some(MemoryGridLayout {
        card_size,
        gap,
        offset_x,
        offset_y,
    })
}

/// 15 pairwise-distinct wood-stain colors covering every pair in Hard mode (5×6 = 15 pairs).
const MEMORY_PALETTE: [(f32, f32, f32); 15] = [
    (0.800, 0.340, 0.280), // 0: terracotta
    (0.820, 0.480, 0.200), // 1: amber
    (0.760, 0.560, 0.160), // 2: ochre gold
    (0.360, 0.600, 0.300), // 3: sage
    (0.220, 0.550, 0.530), // 4: teal
    (0.270, 0.450, 0.720), // 5: cobalt
    (0.520, 0.350, 0.700), // 6: amethyst
    (0.760, 0.380, 0.520), // 7: rose
    (0.560, 0.380, 0.220), // 8: walnut
    (0.180, 0.400, 0.270), // 9: pine
    (0.190, 0.300, 0.500), // 10: navy
    (0.520, 0.200, 0.340), // 11: plum
    (0.480, 0.490, 0.200), // 12: olive
    (0.320, 0.430, 0.520), // 13: slate
    (0.660, 0.220, 0.220), // 14: crimson
];

/// Distinct wood-stain color for each `pattern_id` (all 15 Hard pairs unique).
fn pattern_color(id: usize) -> Color {
    let (r, g, b) = MEMORY_PALETTE[id % MEMORY_PALETTE.len()];
    Color::from_rgb(r, g, b)
}

/// Whether a memory card should show its face (flipped up or actively peeked by L2 hint).
fn should_reveal_memory_card(card: &Card, index: usize, peek_target: Option<usize>) -> bool {
    card.state == CardState::FaceUp || (card.state == CardState::FaceDown && peek_target == Some(index))
}

/// Draw a pairwise-distinct carved geometric motif for `pattern_id` (0..15) so all 15 Hard pairs
/// remain distinguishable independently of hue or system font glyph coverage.
fn draw_memory_motif(frame: &mut canvas::Frame, cx: f32, cy: f32, r: f32, pattern_id: usize) {
    let fill = Color::from_rgba(TEXT_CREAM.r, TEXT_CREAM.g, TEXT_CREAM.b, 0.92);
    let stroke = canvas::Stroke::default()
        .with_color(fill)
        .with_width((r * 0.24).clamp(1.8, 3.2))
        .with_line_cap(canvas::LineCap::Round);

    match pattern_id % 15 {
        // 0: Filled circle.
        0 => frame.fill(&canvas::Path::circle(Point::new(cx, cy), r * 0.78), fill),
        // 1: Hollow ring.
        1 => frame.stroke(&canvas::Path::circle(Point::new(cx, cy), r * 0.78), stroke),
        // 2: Filled diamond.
        2 => {
            let p = canvas::Path::new(|b| {
                b.move_to(Point::new(cx, cy - r));
                b.line_to(Point::new(cx + r * 0.85, cy));
                b.line_to(Point::new(cx, cy + r));
                b.line_to(Point::new(cx - r * 0.85, cy));
                b.close();
            });
            frame.fill(&p, fill);
        }
        // 3: Upward triangle.
        3 => {
            let p = canvas::Path::new(|b| {
                b.move_to(Point::new(cx, cy - r * 0.9));
                b.line_to(Point::new(cx + r * 0.92, cy + r * 0.78));
                b.line_to(Point::new(cx - r * 0.92, cy + r * 0.78));
                b.close();
            });
            frame.fill(&p, fill);
        }
        // 4: Downward triangle.
        4 => {
            let p = canvas::Path::new(|b| {
                b.move_to(Point::new(cx - r * 0.92, cy - r * 0.78));
                b.line_to(Point::new(cx + r * 0.92, cy - r * 0.78));
                b.line_to(Point::new(cx, cy + r * 0.9));
                b.close();
            });
            frame.fill(&p, fill);
        }
        // 5: Plus (+).
        5 => {
            let d = r * 0.82;
            frame.stroke(
                &canvas::Path::line(Point::new(cx - d, cy), Point::new(cx + d, cy)),
                stroke,
            );
            frame.stroke(
                &canvas::Path::line(Point::new(cx, cy - d), Point::new(cx, cy + d)),
                stroke,
            );
        }
        // 6: Cross (X).
        6 => {
            let d = r * 0.70;
            frame.stroke(
                &canvas::Path::line(Point::new(cx - d, cy - d), Point::new(cx + d, cy + d)),
                stroke,
            );
            frame.stroke(
                &canvas::Path::line(Point::new(cx + d, cy - d), Point::new(cx - d, cy + d)),
                stroke,
            );
        }
        // 7: Hollow square.
        7 => {
            let s = r * 1.44;
            frame.stroke_rectangle(Point::new(cx - s * 0.5, cy - s * 0.5), Size::new(s, s), stroke);
        }
        // 8: Four-point star.
        8 => {
            let inner = r * 0.36;
            let outer = r * 0.96;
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
            frame.fill(&p, fill);
        }
        // 9: Regular hexagon.
        9 => {
            let p = canvas::Path::new(|b| {
                for k in 0..6 {
                    let angle = (k as f32) * std::f32::consts::FRAC_PI_3 - std::f32::consts::FRAC_PI_6;
                    let px = cx + r * 0.88 * angle.cos();
                    let py = cy + r * 0.88 * angle.sin();
                    if k == 0 {
                        b.move_to(Point::new(px, py));
                    } else {
                        b.line_to(Point::new(px, py));
                    }
                }
                b.close();
            });
            frame.fill(&p, fill);
        }
        // 10: Horizontal twin bars (=).
        10 => {
            let hw = r * 0.82;
            let dy = r * 0.36;
            frame.stroke(
                &canvas::Path::line(Point::new(cx - hw, cy - dy), Point::new(cx + hw, cy - dy)),
                stroke,
            );
            frame.stroke(
                &canvas::Path::line(Point::new(cx - hw, cy + dy), Point::new(cx + hw, cy + dy)),
                stroke,
            );
        }
        // 11: Vertical twin bars (||).
        11 => {
            let hh = r * 0.82;
            let dx = r * 0.36;
            frame.stroke(
                &canvas::Path::line(Point::new(cx - dx, cy - hh), Point::new(cx - dx, cy + hh)),
                stroke,
            );
            frame.stroke(
                &canvas::Path::line(Point::new(cx + dx, cy - hh), Point::new(cx + dx, cy + hh)),
                stroke,
            );
        }
        // 12: Four-dot cluster (2×2).
        12 => {
            let d = r * 0.44;
            let dr = (r * 0.25).max(2.0);
            for &(sx, sy) in &[(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                frame.fill(&canvas::Path::circle(Point::new(cx + sx * d, cy + sy * d), dr), fill);
            }
        }
        // 13: Hourglass (two triangles meeting at center, avoiding self-intersection).
        13 => {
            let hw = r * 0.78;
            let hh = r * 0.84;
            let top = canvas::Path::new(|b| {
                b.move_to(Point::new(cx - hw, cy - hh));
                b.line_to(Point::new(cx + hw, cy - hh));
                b.line_to(Point::new(cx, cy));
                b.close();
            });
            let bottom = canvas::Path::new(|b| {
                b.move_to(Point::new(cx, cy));
                b.line_to(Point::new(cx + hw, cy + hh));
                b.line_to(Point::new(cx - hw, cy + hh));
                b.close();
            });
            frame.fill(&top, fill);
            frame.fill(&bottom, fill);
        }
        // 14: Bullseye (outer ring + center dot).
        _ => {
            frame.stroke(&canvas::Path::circle(Point::new(cx, cy), r * 0.84), stroke);
            frame.fill(&canvas::Path::circle(Point::new(cx, cy), r * 0.32), fill);
        }
    }
}

/// Draw the revealed face of a memory card (color + carved motif + pair number).
fn draw_memory_card_face(frame: &mut canvas::Frame, x: f32, y: f32, size: f32, pattern_id: usize) {
    let color = pattern_color(pattern_id);
    draw_wood_cell(frame, x, y, size, color, TextureSig::plain());
    draw_memory_motif(frame, x + size * 0.5, y + size * 0.40, size * 0.23, pattern_id);
    frame.fill_text(canvas::Text {
        content: format!("{}", pattern_id + 1),
        position: Point::new(x + size * 0.5, y + size * 0.80),
        color: Color::from_rgba(TEXT_CREAM.r, TEXT_CREAM.g, TEXT_CREAM.b, 0.95),
        size: iced::Pixels((size * 0.22).max(10.0)),
        font: iced::Font::DEFAULT,
        horizontal_alignment: iced::alignment::Horizontal::Center,
        vertical_alignment: iced::alignment::Vertical::Center,
        ..Default::default()
    });
}

/// Draw the full memory card grid: face-down cards (wood back), face-up or L2-peeked
/// cards (distinct color + geometric motif + number), matched cards, and L1/L2 highlights.
pub fn draw_memory_grid(frame: &mut canvas::Frame, mem: &MemoryState) {
    let Some(layout) = compute_memory_grid_layout(mem.rows, mem.cols, frame.size()) else {
        return;
    };
    let ox = layout.offset_x;
    let oy = layout.offset_y;
    let cs = layout.card_size;
    let gap = layout.gap;

    let grid_w = mem.cols as f32 * (cs + gap) - gap;
    let grid_h = mem.rows as f32 * (cs + gap) - gap;
    draw_wood_panel(frame, ox, oy, grid_w, grid_h);

    for (i, card) in mem.cards.iter().enumerate() {
        let row = i / mem.cols;
        let col = i % mem.cols;
        let x = ox + col as f32 * (cs + gap);
        let y = oy + row as f32 * (cs + gap);
        let revealed = should_reveal_memory_card(card, i, mem.peek_target);
        draw_memory_card(frame, x, y, cs, card, revealed);

        // L1: flash the pair positions (both cards highlighted).
        if let Some([a, b]) = mem.hint_flash {
            if i == a || i == b {
                let glow = Color::from_rgba(1.0, 0.85, 0.3, 0.4);
                frame.fill_rectangle(Point::new(x, y), Size::new(cs, cs), glow);
            }
        }
        // L2: golden peek outline around the revealed peek target.
        if mem.peek_target == Some(i) {
            let stroke = canvas::Stroke::default()
                .with_color(Color::from_rgba(1.0, 0.9, 0.4, 0.95))
                .with_width(3.0);
            frame.stroke_rectangle(Point::new(x + 1.5, y + 1.5), Size::new(cs - 3.0, cs - 3.0), stroke);
        }
    }
}

/// Draw a single memory card in its current state (`revealed` overrides `FaceDown` for L2 peek).
fn draw_memory_card(frame: &mut canvas::Frame, x: f32, y: f32, size: f32, card: &Card, revealed: bool) {
    if revealed {
        draw_memory_card_face(frame, x, y, size, card.pattern_id);
        return;
    }
    match card.state {
        CardState::FaceDown => {
            // Wood-tone card back — uniform, no pattern revealed.
            draw_wood_cell(
                frame,
                x,
                y,
                size,
                Color::from_rgb(0.55, 0.42, 0.30),
                TextureSig::plain(),
            );
            // Decorative cross-hatch to read as a card back.
            let line_color = Color::from_rgba(0.4, 0.3, 0.2, 0.3);
            let stroke = canvas::Stroke::default().with_color(line_color).with_width(1.0);
            let mid = size / 2.0;
            let inset = (size * 0.12).min(8.0);
            frame.stroke(
                &canvas::Path::line(Point::new(x + inset, y + mid), Point::new(x + size - inset, y + mid)),
                stroke,
            );
            frame.stroke(
                &canvas::Path::line(Point::new(x + mid, y + inset), Point::new(x + mid, y + size - inset)),
                stroke,
            );
        }
        CardState::FaceUp => {
            draw_memory_card_face(frame, x, y, size, card.pattern_id);
        }
        CardState::Matched => {
            draw_wood_cell(
                frame,
                x,
                y,
                size,
                Color::from_rgba(0.7, 0.7, 0.72, 0.3),
                TextureSig::plain(),
            );
        }
    }
}

// === Sokoban rendering ===

use crate::games::sokoban::level::{Cell, Direction};
use crate::games::sokoban::state::SokobanState;
use crate::games::sokoban::{SOKO_BOARD_OFFSET_X, SOKO_BOARD_OFFSET_Y, SOKO_CELL_SIZE};

const SOKO_WALL_COLOR: Color = Color::from_rgb(0.38, 0.30, 0.24);
const SOKO_FLOOR_COLOR: Color = Color::from_rgb(0.93, 0.90, 0.85);
const SOKO_GOAL_COLOR: Color = Color::from_rgba(0.30, 0.65, 0.35, 0.25);
const SOKO_BOX_COLOR: Color = Color::from_rgb(0.72, 0.52, 0.32);
const SOKO_BOX_ON_GOAL_COLOR: Color = Color::from_rgb(0.45, 0.62, 0.35);
const SOKO_BOX_DEADLOCK_COLOR: Color = Color::from_rgb(0.820, 0.353, 0.282); // warm terracotta warning
const SOKO_BOX_DEADLOCK_BORDER: Color = Color::from_rgba(0.960, 0.480, 0.380, 0.95);
const SOKO_PLAYER_COLOR: Color = Color::from_rgb(0.35, 0.55, 0.80);
const SOKO_HINT_HONEY_FILL: Color = Color::from_rgba(0.910, 0.769, 0.290, 0.28);
const SOKO_HINT_HONEY_BORDER: Color = Color::from_rgba(0.910, 0.769, 0.290, 0.95);
const SOKO_HINT_SAGE_FILL: Color = Color::from_rgba(0.435, 0.682, 0.353, 0.32);
const SOKO_HINT_SAGE_BORDER: Color = Color::from_rgba(0.435, 0.682, 0.353, 0.92);

/// Compute the shaft start, tip, and arrowhead wing points for a Sokoban hint arrow.
fn sokoban_arrow_geometry(cx: f32, cy: f32, dir: Direction, half_len: f32) -> (Point, Point, Point, Point) {
    let (dr, dc) = dir.delta();
    let dx = dc as f32;
    let dy = dr as f32;
    let start = Point::new(cx - dx * half_len * 0.65, cy - dy * half_len * 0.65);
    let tip = Point::new(cx + dx * half_len, cy + dy * half_len);
    let head = half_len * 0.55;
    // Perpendicular unit vector (-dy, dx) for arrowhead wings.
    let wing_l = Point::new(tip.x - dx * head - dy * head * 0.7, tip.y - dy * head + dx * head * 0.7);
    let wing_r = Point::new(tip.x - dx * head + dy * head * 0.7, tip.y - dy * head - dx * head * 0.7);
    (start, tip, wing_l, wing_r)
}

/// Draw a directional arrow centered at `(cx, cy)` pointing in `dir`.
fn draw_sokoban_direction_arrow(frame: &mut canvas::Frame, cx: f32, cy: f32, dir: Direction, color: Color) {
    let (start, tip, wing_l, wing_r) = sokoban_arrow_geometry(cx, cy, dir, SOKO_CELL_SIZE * 0.32);
    let stroke = canvas::Stroke::default()
        .with_color(color)
        .with_width(3.0)
        .with_line_cap(canvas::LineCap::Round);
    frame.stroke(&canvas::Path::line(start, tip), stroke);
    frame.stroke(&canvas::Path::line(tip, wing_l), stroke);
    frame.stroke(&canvas::Path::line(tip, wing_r), stroke);
}

/// Whether `cell` is orthogonally adjacent to `player` (valid click-to-move target).
fn is_orthogonally_adjacent(player: (usize, usize), cell: (usize, usize)) -> bool {
    player.0.abs_diff(cell.0) + player.1.abs_diff(cell.1) == 1
}

/// Draw the Sokoban warehouse board (walls, goals, boxes with deadlock warning, and player).
pub fn draw_sokoban_board(frame: &mut canvas::Frame, state: &SokobanState) {
    draw_sokoban_board_with_hover(frame, state, None);
}

/// Draw the Sokoban board with an optional hover highlight (`SokobanCanvasState.hover_cell`).
///
/// Boxes reported by `state.deadlocked_boxes()` are rendered in terracotta with a warning border
/// and corner cross so stuck crates are immediately visible without relying on hue alone.
pub fn draw_sokoban_board_with_hover(
    frame: &mut canvas::Frame,
    state: &SokobanState,
    hover_cell: Option<(usize, usize)>,
) {
    let lvl = &state.level;
    let board_w = lvl.width as f32 * SOKO_CELL_SIZE;
    let board_h = lvl.height as f32 * SOKO_CELL_SIZE;
    draw_wood_panel(frame, SOKO_BOARD_OFFSET_X, SOKO_BOARD_OFFSET_Y, board_w, board_h);

    for r in 0..lvl.height {
        for c in 0..lvl.width {
            let x = SOKO_BOARD_OFFSET_X + c as f32 * SOKO_CELL_SIZE;
            let y = SOKO_BOARD_OFFSET_Y + r as f32 * SOKO_CELL_SIZE;
            match lvl.cell(r, c) {
                Cell::Wall => {
                    frame.fill_rectangle(
                        Point::new(x, y),
                        Size::new(SOKO_CELL_SIZE, SOKO_CELL_SIZE),
                        SOKO_WALL_COLOR,
                    );
                }
                Cell::Floor => {
                    frame.fill_rectangle(
                        Point::new(x, y),
                        Size::new(SOKO_CELL_SIZE, SOKO_CELL_SIZE),
                        SOKO_FLOOR_COLOR,
                    );
                }
                Cell::Goal => {
                    frame.fill_rectangle(
                        Point::new(x, y),
                        Size::new(SOKO_CELL_SIZE, SOKO_CELL_SIZE),
                        SOKO_FLOOR_COLOR,
                    );
                    frame.fill_rectangle(
                        Point::new(x, y),
                        Size::new(SOKO_CELL_SIZE, SOKO_CELL_SIZE),
                        SOKO_GOAL_COLOR,
                    );
                    let mid = SOKO_CELL_SIZE / 2.0;
                    let dot_color = Color::from_rgba(0.2, 0.5, 0.25, 0.6);
                    frame.fill_rectangle(Point::new(x + mid - 3.0, y + mid - 3.0), Size::new(6.0, 6.0), dot_color);
                }
            }
        }
    }

    let deadlocked = state.deadlocked_boxes();
    for &(br, bc) in &state.boxes {
        let x = SOKO_BOARD_OFFSET_X + bc as f32 * SOKO_CELL_SIZE;
        let y = SOKO_BOARD_OFFSET_Y + br as f32 * SOKO_CELL_SIZE;
        let on_goal = lvl.is_goal(br, bc);
        let is_deadlocked = deadlocked.contains(&(br, bc));
        let color = if is_deadlocked {
            SOKO_BOX_DEADLOCK_COLOR
        } else if on_goal {
            SOKO_BOX_ON_GOAL_COLOR
        } else {
            SOKO_BOX_COLOR
        };
        draw_wood_cell(frame, x, y, SOKO_CELL_SIZE, color, TextureSig::plain());
        if is_deadlocked {
            let warn_stroke = canvas::Stroke::default()
                .with_color(SOKO_BOX_DEADLOCK_BORDER)
                .with_width(2.5);
            frame.stroke_rectangle(
                Point::new(x + 2.0, y + 2.0),
                Size::new(SOKO_CELL_SIZE - 4.0, SOKO_CELL_SIZE - 4.0),
                warn_stroke,
            );
            // Diagonal warning mark for non-hue redundancy.
            let mark_stroke = canvas::Stroke::default()
                .with_color(Color::from_rgba(TEXT_CREAM.r, TEXT_CREAM.g, TEXT_CREAM.b, 0.85))
                .with_width(2.0)
                .with_line_cap(canvas::LineCap::Round);
            let pad = SOKO_CELL_SIZE * 0.28;
            frame.stroke(
                &canvas::Path::line(
                    Point::new(x + pad, y + pad),
                    Point::new(x + SOKO_CELL_SIZE - pad, y + SOKO_CELL_SIZE - pad),
                ),
                mark_stroke,
            );
            frame.stroke(
                &canvas::Path::line(
                    Point::new(x + SOKO_CELL_SIZE - pad, y + pad),
                    Point::new(x + pad, y + SOKO_CELL_SIZE - pad),
                ),
                mark_stroke,
            );
        }
    }

    let (pr, pc) = state.player;
    let px = SOKO_BOARD_OFFSET_X + pc as f32 * SOKO_CELL_SIZE;
    let py = SOKO_BOARD_OFFSET_Y + pr as f32 * SOKO_CELL_SIZE;
    draw_wood_cell(frame, px, py, SOKO_CELL_SIZE, SOKO_PLAYER_COLOR, TextureSig::plain());

    // Active hint highlights:
    //   - L1/L2/L3: honey glow ring around `hint_box`.
    //   - L2: push-direction arrow overlaid on `hint_box`.
    //   - L3: sage target highlight on `player + hint_dir` + exact move arrow on `player`.
    if let Some((hr, hc)) = state.hint_box {
        if hr < lvl.height && hc < lvl.width {
            let hx = SOKO_BOARD_OFFSET_X + hc as f32 * SOKO_CELL_SIZE;
            let hy = SOKO_BOARD_OFFSET_Y + hr as f32 * SOKO_CELL_SIZE;
            frame.fill_rectangle(
                Point::new(hx, hy),
                Size::new(SOKO_CELL_SIZE, SOKO_CELL_SIZE),
                SOKO_HINT_HONEY_FILL,
            );
            let ring = canvas::Stroke::default()
                .with_color(SOKO_HINT_HONEY_BORDER)
                .with_width(3.0);
            frame.stroke_rectangle(
                Point::new(hx + 1.5, hy + 1.5),
                Size::new(SOKO_CELL_SIZE - 3.0, SOKO_CELL_SIZE - 3.0),
                ring,
            );
            if state.hint_level != 3 {
                if let Some(dir) = state.hint_dir {
                    draw_sokoban_direction_arrow(
                        frame,
                        hx + SOKO_CELL_SIZE * 0.5,
                        hy + SOKO_CELL_SIZE * 0.5,
                        dir,
                        TEXT_CREAM,
                    );
                }
            }
        }
    }
    if state.hint_level >= 3 {
        if let Some(dir) = state.hint_dir {
            let (dr, dc) = dir.delta();
            if let (Some(nr), Some(nc)) = (pr.checked_add_signed(dr as isize), pc.checked_add_signed(dc as isize)) {
                if nr < lvl.height && nc < lvl.width {
                    let nx = SOKO_BOARD_OFFSET_X + nc as f32 * SOKO_CELL_SIZE;
                    let ny = SOKO_BOARD_OFFSET_Y + nr as f32 * SOKO_CELL_SIZE;
                    frame.fill_rectangle(
                        Point::new(nx, ny),
                        Size::new(SOKO_CELL_SIZE, SOKO_CELL_SIZE),
                        SOKO_HINT_SAGE_FILL,
                    );
                    let border = canvas::Stroke::default()
                        .with_color(SOKO_HINT_SAGE_BORDER)
                        .with_width(2.5);
                    frame.stroke_rectangle(
                        Point::new(nx + 1.5, ny + 1.5),
                        Size::new(SOKO_CELL_SIZE - 3.0, SOKO_CELL_SIZE - 3.0),
                        border,
                    );
                }
            }
            draw_sokoban_direction_arrow(
                frame,
                px + SOKO_CELL_SIZE * 0.5,
                py + SOKO_CELL_SIZE * 0.5,
                dir,
                SOKO_HINT_SAGE_BORDER,
            );
        }
    }

    // Subtle hover highlight for non-wall cells (stronger ring when click-to-move adjacent).
    if let Some((hr, hc)) = hover_cell {
        if hr < lvl.height && hc < lvl.width && !lvl.is_wall(hr, hc) {
            let hx = SOKO_BOARD_OFFSET_X + hc as f32 * SOKO_CELL_SIZE;
            let hy = SOKO_BOARD_OFFSET_Y + hr as f32 * SOKO_CELL_SIZE;
            let adjacent = is_orthogonally_adjacent(state.player, (hr, hc));
            let fill = if adjacent {
                Color::from_rgba(0.910, 0.769, 0.290, 0.22) // honey tint for clickable neighbor
            } else {
                Color::from_rgba(TEXT_CREAM.r, TEXT_CREAM.g, TEXT_CREAM.b, 0.12)
            };
            let border_color = if adjacent {
                Color::from_rgba(0.910, 0.769, 0.290, 0.78)
            } else {
                Color::from_rgba(TEXT_CREAM.r, TEXT_CREAM.g, TEXT_CREAM.b, 0.35)
            };
            let stroke = canvas::Stroke::default()
                .with_color(border_color)
                .with_width(if adjacent { 2.0 } else { 1.2 });
            frame.fill_rectangle(Point::new(hx, hy), Size::new(SOKO_CELL_SIZE, SOKO_CELL_SIZE), fill);
            frame.stroke_rectangle(
                Point::new(hx + 1.0, hy + 1.0),
                Size::new(SOKO_CELL_SIZE - 2.0, SOKO_CELL_SIZE - 2.0),
                stroke,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::tiling::animation::WinAnimation;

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
        assert!(alpha > 0.0, "eyes should be fading in during Awaken, got {alpha}");
    }

    #[test]
    fn creature_eye_alpha_blink_dip_near_zero_at_midpoint() {
        let anim = WinAnimation {
            particles: Vec::new(),
            frame: PARTICLE_END + 3,
        };
        let alpha = creature_eye_alpha(Some(&anim));
        assert!(
            alpha < 0.05,
            "eyes should be near-closed during blink at t=0.5, got {alpha}"
        );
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
        };
        let up = Card {
            pattern_id: 3,
            state: CardState::FaceUp,
        };
        let matched = Card {
            pattern_id: 3,
            state: CardState::Matched,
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
    fn memory_grid_layout_hard_fits_600px_window_and_scales_when_tight() {
        // Hard (5×6) fits inside the available canvas height of a 600px min-height window (~512px).
        let nominal = compute_memory_grid_layout(5, 6, Size::new(860.0, 512.0)).expect("valid 5x6 layout");
        assert_eq!(nominal.card_size, MEM_CARD_SIZE);
        let total_h = nominal.offset_y * 2.0 + 5.0 * nominal.card_size + 4.0 * nominal.gap;
        assert!(total_h <= 512.0, "Hard grid ({total_h}px) must fit inside 512px canvas");

        // Tighter canvas bounds dynamically scale cards down so the grid never clips.
        let tight = compute_memory_grid_layout(5, 6, Size::new(500.0, 340.0)).expect("scaled 5x6 layout");
        assert!(tight.card_size < MEM_CARD_SIZE, "tight bounds must shrink card_size");
        let tight_w = tight.offset_x * 2.0 + 6.0 * tight.card_size + 5.0 * tight.gap;
        let tight_h = tight.offset_y * 2.0 + 5.0 * tight.card_size + 4.0 * tight.gap;
        assert!(tight_w <= 500.5, "scaled width {tight_w} must not clip 500px");
        assert!(tight_h <= 340.5, "scaled height {tight_h} must not clip 340px");
    }

    #[test]
    fn memory_palette_has_15_pairwise_distinct_colors() {
        assert_eq!(MEMORY_PALETTE.len(), 15);
        for i in 0..15 {
            for j in (i + 1)..15 {
                let a = pattern_color(i);
                let b = pattern_color(j);
                let dist = (a.r - b.r).abs() + (a.g - b.g).abs() + (a.b - b.b).abs();
                assert!(dist > 0.10, "memory pattern colors {i} and {j} are too close ({dist})");
            }
        }
    }

    #[test]
    fn tray_panel_height_grows_for_tall_rotated_inventory() {
        let mut blocks: Vec<(usize, Block)> = Block::create_inventory().into_iter().enumerate().collect();
        // Rotate every block so tall shapes stretch column height beyond a fixed 400px box.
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
}
