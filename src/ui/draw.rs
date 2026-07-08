// UI 绘制子模块：Liquid Glass 风格渲染函数

use iced::widget::canvas;
use iced::{Color, Point, Size};

use crate::games::tiling::compute_tray_layout;
use crate::games::tiling::{Block, Board, HintHighlight, I18n, I18nKey, TilingCanvasState, TilingState};
use crate::games::tiling::{
    BOARD_OFFSET_X, BOARD_OFFSET_Y, CELL_SIZE, GRID_LINE_WIDTH, INVALID_FLASH_FRAMES, TRAY_CELL_SIZE,
};
use crate::meta::MetaState;

use super::{cjk_font, BG_BOTTOM, BG_TOP, CELL_EMPTY_COLOR, GRID_COLOR, PANEL_BG, PANEL_BORDER, SHADOW_COLOR};

/// Liquid Glass 风格积木单元格：渐变填充 + 高光 + 阴影 + 内发光
pub fn draw_glass_cell(frame: &mut canvas::Frame, x: f32, y: f32, size: f32, base_color: Color) {
    let inset = 1.0;
    let ix = x + inset;
    let iy = y + inset;
    let is = size - inset * 2.0;

    // 底色填充（稍暗，作为阴影层）
    let darker = Color::from_rgba(
        (base_color.r * 0.75).min(1.0),
        (base_color.g * 0.75).min(1.0),
        (base_color.b * 0.75).min(1.0),
        base_color.a,
    );
    frame.fill_rectangle(Point::new(ix, iy), Size::new(is, is), darker);

    // 主体渐变模拟：上半部分亮，下半部分暗
    let top_half = is * 0.55;
    let lighter = Color::from_rgba(
        (base_color.r * 1.1 + 0.08).min(1.0),
        (base_color.g * 1.1 + 0.08).min(1.0),
        (base_color.b * 1.1 + 0.08).min(1.0),
        base_color.a,
    );
    frame.fill_rectangle(Point::new(ix, iy), Size::new(is, top_half), lighter);

    // 顶部高光条（玻璃反射效果）
    let highlight = Color::from_rgba(1.0, 1.0, 1.0, 0.45);
    frame.fill_rectangle(Point::new(ix + 2.0, iy + 1.5), Size::new(is - 4.0, 3.0), highlight);

    // 左上高光边
    let hl_stroke = canvas::Stroke::default()
        .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.5))
        .with_width(1.0);
    frame.stroke(
        &canvas::Path::line(Point::new(ix, iy), Point::new(ix + is, iy)),
        hl_stroke,
    );
    frame.stroke(
        &canvas::Path::line(Point::new(ix, iy), Point::new(ix, iy + is)),
        hl_stroke,
    );

    // 右下阴影边
    let sh_stroke = canvas::Stroke::default()
        .with_color(Color::from_rgba(0.0, 0.0, 0.0, 0.2))
        .with_width(1.0);
    frame.stroke(
        &canvas::Path::line(Point::new(ix, iy + is), Point::new(ix + is, iy + is)),
        sh_stroke,
    );
    frame.stroke(
        &canvas::Path::line(Point::new(ix + is, iy), Point::new(ix + is, iy + is)),
        sh_stroke,
    );

    // 内部微妙光泽线（模拟玻璃折射）
    let gloss = Color::from_rgba(1.0, 1.0, 1.0, 0.12);
    let gloss_stroke = canvas::Stroke::default().with_color(gloss).with_width(0.5);
    frame.stroke(
        &canvas::Path::line(
            Point::new(ix + 3.0, iy + is * 0.6),
            Point::new(ix + is - 3.0, iy + is * 0.6),
        ),
        gloss_stroke,
    );
}

/// 绘制 Liquid Glass 背景：柔和渐变 + 微妙纹理
pub fn draw_glass_background(frame: &mut canvas::Frame, width: f32, height: f32) {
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

    // 微妙的噪点纹理
    let dot_color = Color::from_rgba(1.0, 1.0, 1.0, 0.03);
    let mut seed: u32 = 42;
    for _ in 0..80 {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        let dx = (seed % (width as u32).max(1)) as f32;
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        let dy = (seed % (height as u32).max(1)) as f32;
        frame.fill_rectangle(Point::new(dx, dy), Size::new(2.0, 2.0), dot_color);
    }
}

/// 绘制毛玻璃面板（底盘背景）
pub fn draw_glass_panel(frame: &mut canvas::Frame, x: f32, y: f32, w: f32, h: f32) {
    let pad = 6.0;
    frame.fill_rectangle(
        Point::new(x - pad + 2.0, y - pad + 2.0),
        Size::new(w + pad * 2.0, h + pad * 2.0),
        SHADOW_COLOR,
    );
    frame.fill_rectangle(
        Point::new(x - pad, y - pad),
        Size::new(w + pad * 2.0, h + pad * 2.0),
        PANEL_BG,
    );
    let border_stroke = canvas::Stroke::default().with_color(PANEL_BORDER).with_width(1.5);
    frame.stroke_rectangle(
        Point::new(x - pad, y - pad),
        Size::new(w + pad * 2.0, h + pad * 2.0),
        border_stroke,
    );
}

/// 绘制底盘格子（已放置积木 + 空格）
pub fn draw_board_cells(frame: &mut canvas::Frame, board: &Board) {
    for r in 0..board.rows {
        for c in 0..board.active_cols {
            let x = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
            let y = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
            match board.grid[r][c] {
                Some(block_id) => {
                    if let Some(pb) = board.placed_blocks.iter().find(|pb| pb.block_id == block_id) {
                        let color = Block::color(pb.block.block_type);
                        draw_glass_cell(frame, x, y, CELL_SIZE, color);
                    }
                }
                None => {
                    frame.fill_rectangle(Point::new(x, y), Size::new(CELL_SIZE, CELL_SIZE), CELL_EMPTY_COLOR);
                }
            }
        }
    }
}

/// 绘制网格线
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

/// 绘制无效放置闪烁效果
pub fn draw_invalid_flash(frame: &mut canvas::Frame, state: &TilingCanvasState, board: &Board) {
    if state.invalid_flash_remaining > 0 {
        let alpha = (state.invalid_flash_remaining as f32 / INVALID_FLASH_FRAMES as f32) * 0.4;
        let flash_color = Color::from_rgba(1.0, 0.15, 0.15, alpha);
        for &(r, c) in &state.invalid_cells {
            if r < board.rows && c < board.active_cols {
                let x = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
                let y = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
                frame.fill_rectangle(Point::new(x, y), Size::new(CELL_SIZE, CELL_SIZE), flash_color);
            }
        }
    }
}

/// 绘制分层提示高亮
/// hint_level: 1=区域高亮, 2=区域+积木颜色, 3=确切位置
pub fn draw_hint_highlight(frame: &mut canvas::Frame, hint: &HintHighlight, hint_level: u8) {
    if hint_level == 0 {
        return;
    }

    let base_color = Block::color(hint.block.block_type);

    if hint_level == 1 {
        // Level 1: 只高亮推荐放置区域（2格扩展的模糊区域）
        let area_color = Color::from_rgba(0.4, 0.8, 0.5, 0.15);
        let area_border = canvas::Stroke::default()
            .with_color(Color::from_rgba(0.3, 0.7, 0.4, 0.4))
            .with_width(1.5);
        // 包围盒 ± 1 格
        let min_r = hint.block.cells.iter().map(|c| c.0).min().unwrap_or(0);
        let max_r = hint.block.cells.iter().map(|c| c.0).max().unwrap_or(0);
        let min_c = hint.block.cells.iter().map(|c| c.1).min().unwrap_or(0);
        let max_c = hint.block.cells.iter().map(|c| c.1).max().unwrap_or(0);
        let r0 = ((hint.origin.row as i8 + min_r - 1).max(0)) as f32;
        let c0 = ((hint.origin.col as i8 + min_c - 1).max(0)) as f32;
        let r1 = (hint.origin.row as i8 + max_r + 2) as f32;
        let c1 = (hint.origin.col as i8 + max_c + 2) as f32;
        let x = BOARD_OFFSET_X + c0 * CELL_SIZE;
        let y = BOARD_OFFSET_Y + r0 * CELL_SIZE;
        let w = (c1 - c0) * CELL_SIZE;
        let h = (r1 - r0) * CELL_SIZE;
        frame.fill_rectangle(Point::new(x, y), Size::new(w, h), area_color);
        frame.stroke_rectangle(Point::new(x, y), Size::new(w, h), area_border);
    } else if hint_level == 2 {
        // Level 2: 区域 + 积木颜色提示（半透明积木色块，不显示确切位置）
        let color_hint = Color::from_rgba(base_color.r, base_color.g, base_color.b, 0.25);
        let area_border = canvas::Stroke::default()
            .with_color(Color::from_rgba(base_color.r, base_color.g, base_color.b, 0.5))
            .with_width(2.0);
        let min_r = hint.block.cells.iter().map(|c| c.0).min().unwrap_or(0);
        let max_r = hint.block.cells.iter().map(|c| c.0).max().unwrap_or(0);
        let min_c = hint.block.cells.iter().map(|c| c.1).min().unwrap_or(0);
        let max_c = hint.block.cells.iter().map(|c| c.1).max().unwrap_or(0);
        let r0 = (hint.origin.row as i8 + min_r) as f32;
        let c0 = (hint.origin.col as i8 + min_c) as f32;
        let r1 = (hint.origin.row as i8 + max_r + 1) as f32;
        let c1 = (hint.origin.col as i8 + max_c + 1) as f32;
        let x = BOARD_OFFSET_X + c0 * CELL_SIZE;
        let y = BOARD_OFFSET_Y + r0 * CELL_SIZE;
        let w = (c1 - c0) * CELL_SIZE;
        let h = (r1 - r0) * CELL_SIZE;
        frame.fill_rectangle(Point::new(x, y), Size::new(w, h), color_hint);
        frame.stroke_rectangle(Point::new(x, y), Size::new(w, h), area_border);
    } else {
        // Level 3: 确切位置（原始行为）
        let hint_color = Color::from_rgba(base_color.r, base_color.g, base_color.b, 0.45);
        let hint_border = canvas::Stroke::default()
            .with_color(Color::from_rgba(0.2, 0.8, 0.4, 0.8))
            .with_width(2.0);
        for &(dr, dc) in &hint.block.cells {
            let r = hint.origin.row as i8 + dr;
            let c = hint.origin.col as i8 + dc;
            if r >= 0 && c >= 0 {
                let x = BOARD_OFFSET_X + c as f32 * CELL_SIZE;
                let y = BOARD_OFFSET_Y + r as f32 * CELL_SIZE;
                frame.fill_rectangle(Point::new(x, y), Size::new(CELL_SIZE, CELL_SIZE), hint_color);
                frame.stroke_rectangle(Point::new(x, y), Size::new(CELL_SIZE, CELL_SIZE), hint_border);
            }
        }
    }
}

/// 绘制拖拽预览和跟随鼠标的积木
pub fn draw_drag_preview(frame: &mut canvas::Frame, tiling: &TilingState) {
    if let Some(ref drag) = tiling.dragging {
        if let Some(snap) = drag.snap_pos {
            let valid = tiling.board.is_valid_placement(&drag.block, snap);
            let preview_color = if valid {
                let base = Block::color(drag.block.block_type);
                Color::from_rgba(base.r, base.g, base.b, 0.35)
            } else {
                Color::from_rgba(1.0, 0.2, 0.2, 0.3)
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

        // 跟随鼠标的积木（半透明玻璃质感 + 投影）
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

        // 投影
        let shadow_offset = 3.0;
        let shadow_color = Color::from_rgba(0.0, 0.0, 0.0, 0.15);
        for &(dr, dc) in &drag.block.cells {
            let x = base_x + (dc as f32 - min_c) * CELL_SIZE + shadow_offset;
            let y = base_y + (dr as f32 - min_r) * CELL_SIZE + shadow_offset;
            frame.fill_rectangle(Point::new(x, y), Size::new(CELL_SIZE, CELL_SIZE), shadow_color);
        }
        // 积木本体
        for &(dr, dc) in &drag.block.cells {
            let x = base_x + (dc as f32 - min_c) * CELL_SIZE;
            let y = base_y + (dr as f32 - min_r) * CELL_SIZE;
            draw_glass_cell(frame, x, y, CELL_SIZE, drag_color);
        }
    }
}

/// 绘制托盘（多列布局）
pub fn draw_tray(frame: &mut canvas::Frame, tiling: &TilingState, meta: &MetaState, tray_start_x: f32) {
    frame.fill_text(canvas::Text {
        content: I18n::t(&meta.language, I18nKey::Tray).to_string(),
        position: Point::new(tray_start_x, BOARD_OFFSET_Y - 2.0),
        color: Color::from_rgb(0.4, 0.42, 0.48),
        size: iced::Pixels(13.0),
        font: cjk_font(meta.cjk_available),
        ..canvas::Text::default()
    });

    let layout = compute_tray_layout(&tiling.tray_blocks, tray_start_x);
    for (id, bx, by) in &layout {
        if let Some((_, block)) = tiling.tray_blocks.iter().find(|(bid, _)| bid == id) {
            let color = Block::color(block.block_type);
            for &(r, c) in &block.cells {
                let x = bx + c as f32 * TRAY_CELL_SIZE;
                let y = by + r as f32 * TRAY_CELL_SIZE;
                draw_glass_cell(frame, x, y, TRAY_CELL_SIZE, color);
            }
        }
    }
}

/// 绘制创意模式图案轮廓（目标区域高亮）
pub fn draw_creative_pattern(frame: &mut canvas::Frame, tiling: &TilingState) {
    if let Some(ref pattern) = tiling.creative_pattern {
        let targets = pattern.target_cells();
        let border_color = Color::from_rgba(0.3, 0.7, 0.9, 0.35);
        let border_stroke = canvas::Stroke::default()
            .with_color(Color::from_rgba(0.3, 0.6, 0.85, 0.5))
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

/// 绘制放置成功微弹动画（缩放效果）
pub fn draw_place_animation(frame: &mut canvas::Frame, tiling: &TilingState) {
    if let Some(ref anim) = tiling.place_anim {
        if let Some(pb) = tiling
            .board
            .placed_blocks
            .iter()
            .find(|pb| pb.block_id == anim.block_id)
        {
            // 弹性缩放：从 1.08 缩回 1.0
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
                    // 发光层
                    frame.fill_rectangle(Point::new(x - 2.0, y - 2.0), Size::new(s + 4.0, s + 4.0), glow);
                }
            }
        }
    }
}

/// 绘制胜利粒子效果
pub fn draw_win_particles(frame: &mut canvas::Frame, tiling: &TilingState) {
    if let Some(ref anim) = tiling.win_anim {
        for p in &anim.particles {
            let alpha = p.life.max(0.0);
            let size = 3.0 + 4.0 * alpha;
            let color = Color::from_rgba(p.color.r, p.color.g, p.color.b, alpha * 0.9);
            frame.fill_rectangle(
                Point::new(p.x - size / 2.0, p.y - size / 2.0),
                Size::new(size, size),
                color,
            );
        }
    }
}

// === Memory Match rendering ===

use crate::games::memory::{Card, CardState, MemoryState};

/// Card pixel size for the memory grid.
pub const MEM_CARD_SIZE: f32 = 80.0;
/// Grid origin offset from the canvas top-left.
pub const MEM_GRID_OFFSET_X: f32 = 80.0;
pub const MEM_GRID_OFFSET_Y: f32 = 20.0;

/// Distinct fill colors for each pattern_id (0..15), cycling through a
/// warm wood-tone palette so paired cards are visually obvious.
fn pattern_color(id: usize) -> Color {
    const PALETTE: [(f32, f32, f32); 8] = [
        (0.85, 0.55, 0.35), // terracotta
        (0.70, 0.50, 0.30), // walnut
        (0.90, 0.70, 0.40), // honey
        (0.60, 0.45, 0.35), // chestnut
        (0.80, 0.60, 0.45), // oak
        (0.75, 0.45, 0.30), // mahogany
        (0.88, 0.65, 0.35), // amber
        (0.65, 0.40, 0.28), // dark walnut
    ];
    let (r, g, b) = PALETTE[id % PALETTE.len()];
    Color::from_rgb(r, g, b)
}

/// Draw the full memory card grid: face-down cards (wood back), face-up
/// (pattern color + id label), matched (faded), plus L1 flash + L2 peek.
pub fn draw_memory_grid(frame: &mut canvas::Frame, mem: &MemoryState) {
    let ox = MEM_GRID_OFFSET_X;
    let oy = MEM_GRID_OFFSET_Y;
    let cs = MEM_CARD_SIZE;
    let gap = 6.0;

    let grid_w = mem.cols as f32 * (cs + gap) - gap;
    let grid_h = mem.rows as f32 * (cs + gap) - gap;
    draw_glass_panel(frame, ox, oy, grid_w, grid_h);

    for (i, card) in mem.cards.iter().enumerate() {
        let row = i / mem.cols;
        let col = i % mem.cols;
        let x = ox + col as f32 * (cs + gap);
        let y = oy + row as f32 * (cs + gap);
        draw_memory_card(frame, x, y, cs, card);

        // L1: flash the pair positions (both cards highlighted).
        if let Some([a, b]) = mem.hint_flash {
            if i == a || i == b {
                let glow = Color::from_rgba(1.0, 0.85, 0.3, 0.4);
                frame.fill_rectangle(Point::new(x, y), Size::new(cs, cs), glow);
            }
        }
        // L2: peek target gets a brighter outline.
        if mem.peek_target == Some(i) {
            let stroke = canvas::Stroke::default()
                .with_color(Color::from_rgba(1.0, 0.9, 0.4, 0.9))
                .with_width(3.0);
            frame.stroke_rectangle(Point::new(x + 1.0, y + 1.0), Size::new(cs - 2.0, cs - 2.0), stroke);
        }
    }
}

/// Draw a single memory card in its current state.
fn draw_memory_card(frame: &mut canvas::Frame, x: f32, y: f32, size: f32, card: &Card) {
    match card.state {
        CardState::FaceDown => {
            // Wood-tone card back — uniform, no pattern revealed.
            draw_glass_cell(frame, x, y, size, Color::from_rgb(0.55, 0.42, 0.30));
            // Decorative cross-hatch to read as a "card back".
            let line_color = Color::from_rgba(0.4, 0.3, 0.2, 0.3);
            let stroke = canvas::Stroke::default().with_color(line_color).with_width(1.0);
            let mid = size / 2.0;
            frame.stroke(
                &canvas::Path::line(Point::new(x + 8.0, y + mid), Point::new(x + size - 8.0, y + mid)),
                stroke,
            );
            frame.stroke(
                &canvas::Path::line(Point::new(x + mid, y + 8.0), Point::new(x + mid, y + size - 8.0)),
                stroke,
            );
        }
        CardState::FaceUp => {
            let color = pattern_color(card.pattern_id);
            draw_glass_cell(frame, x, y, size, color);
            // Pattern id label — large centered digit (UI layer draws text
            // via canvas::Text in iced 0.13).
            frame.fill_text(canvas::Text {
                content: format!("{}", card.pattern_id + 1),
                position: Point::new(x + size / 2.0, y + size / 2.0),
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.9),
                size: iced::Pixels(size * 0.4),
                font: iced::Font::DEFAULT,
                horizontal_alignment: iced::alignment::Horizontal::Center,
                vertical_alignment: iced::alignment::Vertical::Center,
                ..Default::default()
            });
        }
        CardState::Matched => {
            draw_glass_cell(frame, x, y, size, Color::from_rgba(0.7, 0.7, 0.72, 0.3));
        }
    }
}

// === Sokoban rendering ===

use crate::games::sokoban::level::Cell;
use crate::games::sokoban::state::SokobanState;
use crate::games::sokoban::{SOKO_BOARD_OFFSET_X, SOKO_BOARD_OFFSET_Y, SOKO_CELL_SIZE};

const SOKO_WALL_COLOR: Color = Color::from_rgb(0.38, 0.30, 0.24);
const SOKO_FLOOR_COLOR: Color = Color::from_rgb(0.93, 0.90, 0.85);
const SOKO_GOAL_COLOR: Color = Color::from_rgba(0.30, 0.65, 0.35, 0.25);
const SOKO_BOX_COLOR: Color = Color::from_rgb(0.72, 0.52, 0.32);
const SOKO_BOX_ON_GOAL_COLOR: Color = Color::from_rgb(0.45, 0.62, 0.35);
const SOKO_PLAYER_COLOR: Color = Color::from_rgb(0.35, 0.55, 0.80);

pub fn draw_sokoban_board(frame: &mut canvas::Frame, state: &SokobanState) {
    let lvl = &state.level;
    let board_w = lvl.width as f32 * SOKO_CELL_SIZE;
    let board_h = lvl.height as f32 * SOKO_CELL_SIZE;
    draw_glass_panel(frame, SOKO_BOARD_OFFSET_X, SOKO_BOARD_OFFSET_Y, board_w, board_h);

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

    for &(br, bc) in &state.boxes {
        let x = SOKO_BOARD_OFFSET_X + bc as f32 * SOKO_CELL_SIZE;
        let y = SOKO_BOARD_OFFSET_Y + br as f32 * SOKO_CELL_SIZE;
        let on_goal = lvl.is_goal(br, bc);
        let color = if on_goal {
            SOKO_BOX_ON_GOAL_COLOR
        } else {
            SOKO_BOX_COLOR
        };
        draw_glass_cell(frame, x, y, SOKO_CELL_SIZE, color);
    }

    let (pr, pc) = state.player;
    let px = SOKO_BOARD_OFFSET_X + pc as f32 * SOKO_CELL_SIZE;
    let py = SOKO_BOARD_OFFSET_Y + pr as f32 * SOKO_CELL_SIZE;
    draw_glass_cell(frame, px, py, SOKO_CELL_SIZE, SOKO_PLAYER_COLOR);
}
