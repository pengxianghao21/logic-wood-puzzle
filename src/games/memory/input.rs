// Memory Match input handling: `Game::handle_event` impl for `MemoryState`.
//
// Owns responsive card-grid layout math and left-click card hit-testing so
// `src/games/memory/` has zero `crate::ui` imports. The layout constants and
// formula mirror `src/ui/draw.rs::compute_memory_grid_layout`; UI tests verify
// exact parity between the two across all difficulties and window sizes.

use iced::widget::canvas;
use iced::{mouse, Rectangle, Size};

use crate::core::Game;

use super::state::{CardState, MemoryPhase, MemoryState};

/// Default nominal card pixel size for the memory grid (kept for public compatibility).
#[allow(dead_code)]
pub const MEM_CARD_SIZE: f32 = 72.0;
/// Inter-card gap for the memory grid on compact viewports.
pub const MEM_CARD_GAP: f32 = 6.0;
/// Legacy top-left grid origin X offset (superseded by centered layout; kept for compatibility).
#[allow(dead_code)]
pub const MEM_GRID_OFFSET_X: f32 = 60.0;
/// Legacy top-left grid origin Y offset (superseded by centered layout; kept for compatibility).
#[allow(dead_code)]
pub const MEM_GRID_OFFSET_Y: f32 = 16.0;

/// Resolved layout metrics for the Memory Match card grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MemoryGridLayout {
    /// Width and height of each square card in logical pixels.
    pub card_size: f32,
    /// Horizontal and vertical gap between adjacent cards in logical pixels.
    pub gap: f32,
    /// Left origin offset of the card grid within the canvas.
    pub offset_x: f32,
    /// Top origin offset of the card grid within the canvas.
    pub offset_y: f32,
}

/// Game-local input intents emitted by Memory Match's `Game::handle_event`
/// and translated into shell messages by the UI layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryInput {
    /// Flip the card at the given linear deck index (`row * cols + col`).
    FlipCard(usize),
    /// Skip the opening Preview countdown on board click (P4).
    SkipPreview,
}

/// Memory-specific canvas interaction state (tracks the card currently under the cursor).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemoryCanvasState {
    /// Linear index of the card currently hovered by the pointer, if any.
    pub hovered_card: Option<usize>,
}

/// Compute centered responsive Memory Match grid metrics that fit inside `bounds` without clipping.
///
/// Always centers the card grid both horizontally and vertically inside `bounds`, scaling card
/// size cleanly to fill ~80% of the available viewport (capped so small grids remain well-proportioned).
/// Returns `None` if `rows == 0`, `cols == 0`, or `bounds` has non-positive / non-finite dimensions.
pub fn compute_memory_grid_layout(rows: usize, cols: usize, bounds: Size) -> Option<MemoryGridLayout> {
    if rows == 0
        || cols == 0
        || !bounds.width.is_finite()
        || !bounds.height.is_finite()
        || bounds.width <= 0.0
        || bounds.height <= 0.0
    {
        return None;
    }

    const FILL_RATIO: f32 = 0.80;
    const MIN_MARGIN: f32 = 16.0;
    const MAX_CARD_SIZE: f32 = 136.0;

    let avail_w = (bounds.width - MIN_MARGIN * 2.0)
        .max(1.0)
        .min(bounds.width * FILL_RATIO);
    let avail_h = (bounds.height - MIN_MARGIN * 2.0)
        .max(1.0)
        .min(bounds.height * FILL_RATIO);

    let mut gap = if bounds.width >= 600.0 && bounds.height >= 420.0 {
        10.0
    } else {
        MEM_CARD_GAP
    };
    if (cols - 1) as f32 * gap >= avail_w * 0.45 || (rows - 1) as f32 * gap >= avail_h * 0.45 {
        gap = 2.0;
    }

    let max_w = (avail_w - gap * (cols - 1) as f32) / cols as f32;
    let max_h = (avail_h - gap * (rows - 1) as f32) / rows as f32;
    let card_size = max_w.min(max_h).clamp(1.0, MAX_CARD_SIZE);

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

/// Hit-test a canvas-local pixel coordinate `(px, py)` against the Memory Match card grid.
///
/// Returns `Some(card_index)` when `(px, py)` lands inside a card rectangle (excluding
/// margins and inter-card gaps) and `card_index < card_count`; otherwise returns `None`.
pub fn hit_test_card(rows: usize, cols: usize, card_count: usize, bounds: Size, px: f32, py: f32) -> Option<usize> {
    let layout = compute_memory_grid_layout(rows, cols, bounds)?;
    let rx = px - layout.offset_x;
    let ry = py - layout.offset_y;
    if rx < 0.0 || ry < 0.0 {
        return None;
    }
    let step = layout.card_size + layout.gap;
    let col = (rx / step).floor() as usize;
    let row = (ry / step).floor() as usize;
    if col >= cols || row >= rows {
        return None;
    }
    if (rx - col as f32 * step) > layout.card_size || (ry - row as f32 * step) > layout.card_size {
        return None;
    }
    let idx = row * cols + col;
    if idx >= card_count {
        return None;
    }
    Some(idx)
}

impl Game for MemoryState {
    type Message = MemoryInput;
    type CanvasState = MemoryCanvasState;

    fn handle_event(
        &self,
        canvas_state: &mut Self::CanvasState,
        event: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Self::Message>) {
        let Some(pos) = cursor.position_in(bounds) else {
            canvas_state.hovered_card = None;
            return (canvas::event::Status::Ignored, None);
        };

        let hit = hit_test_card(self.rows, self.cols, self.cards.len(), bounds.size(), pos.x, pos.y);
        canvas_state.hovered_card = hit;

        let canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event else {
            return (canvas::event::Status::Ignored, None);
        };

        if self.phase == MemoryPhase::Preview {
            return (canvas::event::Status::Captured, Some(MemoryInput::SkipPreview));
        }

        if self.input_locked {
            // P4: allow clicking a 3rd face-down card to immediately cancel the mismatch and flip it.
            if let Some(idx) = hit {
                if self.cards.get(idx).is_some_and(|c| c.state == CardState::FaceDown) {
                    return (canvas::event::Status::Captured, Some(MemoryInput::FlipCard(idx)));
                }
            }
            return (canvas::event::Status::Captured, None);
        }

        match hit {
            Some(idx) => (canvas::event::Status::Captured, Some(MemoryInput::FlipCard(idx))),
            None => (canvas::event::Status::Ignored, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::memory::MemoryDifficulty;

    fn nominal_bounds() -> Rectangle {
        Rectangle {
            x: 0.0,
            y: 0.0,
            width: 860.0,
            height: 512.0,
        }
    }

    fn left_click() -> canvas::Event {
        canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
    }

    fn card_center(layout: MemoryGridLayout, row: usize, col: usize) -> iced::Point {
        let step = layout.card_size + layout.gap;
        iced::Point::new(
            layout.offset_x + col as f32 * step + layout.card_size * 0.5,
            layout.offset_y + row as f32 * step + layout.card_size * 0.5,
        )
    }

    #[test]
    fn grid_layout_guards_zero_dimensions() {
        assert!(compute_memory_grid_layout(0, 4, Size::new(800.0, 500.0)).is_none());
        assert!(compute_memory_grid_layout(4, 0, Size::new(800.0, 500.0)).is_none());
        assert!(compute_memory_grid_layout(0, 0, Size::new(800.0, 500.0)).is_none());
        assert!(compute_memory_grid_layout(4, 4, Size::new(0.0, 500.0)).is_none());
        assert!(compute_memory_grid_layout(4, 4, Size::new(800.0, -5.0)).is_none());
        assert!(compute_memory_grid_layout(4, 4, Size::new(f32::NAN, 500.0)).is_none());
    }

    #[test]
    fn grid_layout_centers_on_desktop_and_scales_when_tight() {
        for viewport in [Size::new(1000.0, 640.0), Size::new(900.0, 600.0)] {
            for diff in [
                MemoryDifficulty::Beginner,
                MemoryDifficulty::Easy,
                MemoryDifficulty::Medium,
                MemoryDifficulty::Hard,
            ] {
                let (rows, cols) = diff.grid();
                let layout = compute_memory_grid_layout(rows, cols, viewport).expect("valid centered layout");
                let grid_w = cols as f32 * layout.card_size + (cols - 1) as f32 * layout.gap;
                let grid_h = rows as f32 * layout.card_size + (rows - 1) as f32 * layout.gap;

                // Always centered both horizontally and vertically (no top-left (60, 16) anchor).
                let center_x = layout.offset_x + grid_w * 0.5;
                let center_y = layout.offset_y + grid_h * 0.5;
                assert!(
                    (center_x - viewport.width * 0.5).abs() < 1e-3,
                    "{diff:?} @ {viewport:?} must be horizontally centered"
                );
                assert!(
                    (center_y - viewport.height * 0.5).abs() < 1e-3,
                    "{diff:?} @ {viewport:?} must be vertically centered"
                );
                assert!(
                    layout.offset_x > MEM_GRID_OFFSET_X && layout.offset_y > MEM_GRID_OFFSET_Y,
                    "{diff:?} @ {viewport:?} must not use fixed top-left ({MEM_GRID_OFFSET_X}, {MEM_GRID_OFFSET_Y}) offset, got ({}, {})",
                    layout.offset_x,
                    layout.offset_y
                );

                // Fills ~65–80% along the constraining axis without clipping.
                let fill_w = grid_w / viewport.width;
                let fill_h = grid_h / viewport.height;
                let dominant_fill = fill_w.max(fill_h);
                assert!(
                    (0.65..=0.805).contains(&dominant_fill),
                    "{diff:?} @ {viewport:?}: expected dominant fill ~0.80, got {dominant_fill:.3}"
                );
                assert!(layout.offset_x + grid_w <= viewport.width + 1e-3);
                assert!(layout.offset_y + grid_h <= viewport.height + 1e-3);
            }
        }

        let tight = compute_memory_grid_layout(5, 6, Size::new(420.0, 360.0)).expect("scaled Hard layout");
        assert!(tight.card_size < MEM_CARD_SIZE);
        assert!(tight.card_size >= 16.0);
        let grid_w = 6.0 * tight.card_size + 5.0 * tight.gap;
        let grid_h = 5.0 * tight.card_size + 4.0 * tight.gap;
        assert!((tight.offset_x + grid_w * 0.5 - 210.0).abs() < 1e-3);
        assert!((tight.offset_y + grid_h * 0.5 - 180.0).abs() < 1e-3);
        assert!(tight.offset_x * 2.0 + grid_w <= 420.5);
        assert!(tight.offset_y * 2.0 + grid_h <= 360.5);

        // Ultra-tight bounds shrink gap from MEM_CARD_GAP to 2.0 without clipping.
        let ultra_tight = compute_memory_grid_layout(5, 6, Size::new(70.0, 60.0)).expect("ultra-tight layout");
        assert_eq!(ultra_tight.gap, 2.0);
        assert!(ultra_tight.card_size >= 1.0);
    }

    #[test]
    fn left_click_hits_every_card_in_nominal_and_tight_layouts() {
        let mut state = MemoryState::new();
        state.start_game_seeded(MemoryDifficulty::Hard, 7);

        for bounds in [
            nominal_bounds(),
            Rectangle {
                x: 24.0,
                y: 48.0,
                width: 420.0,
                height: 360.0,
            },
        ] {
            let layout = compute_memory_grid_layout(state.rows, state.cols, bounds.size()).expect("valid layout");
            let mut cs = MemoryCanvasState::default();
            for row in 0..state.rows {
                for col in 0..state.cols {
                    let local = card_center(layout, row, col);
                    let global = iced::Point::new(bounds.x + local.x, bounds.y + local.y);
                    let (status, msg) =
                        state.handle_event(&mut cs, left_click(), bounds, mouse::Cursor::Available(global));
                    let expected = row * state.cols + col;
                    assert_eq!(status, canvas::event::Status::Captured);
                    assert_eq!(msg, Some(MemoryInput::FlipCard(expected)));
                    assert_eq!(cs.hovered_card, Some(expected));
                }
            }
        }
    }

    #[test]
    fn clicks_in_gaps_margins_and_outside_bounds_are_ignored() {
        let mut state = MemoryState::new();
        state.start_game_seeded(MemoryDifficulty::Medium, 11);
        let bounds = nominal_bounds();
        let layout = compute_memory_grid_layout(state.rows, state.cols, bounds.size()).expect("valid layout");
        let mut cs = MemoryCanvasState::default();

        // Margin above/left of grid.
        let (status, msg) = state.handle_event(
            &mut cs,
            left_click(),
            bounds,
            mouse::Cursor::Available(iced::Point::new(5.0, 5.0)),
        );
        assert_eq!(status, canvas::event::Status::Ignored);
        assert_eq!(msg, None);
        assert_eq!(cs.hovered_card, None);

        // Horizontal gap between col 0 and col 1.
        let gap_x = layout.offset_x + layout.card_size + layout.gap * 0.5;
        let mid_y = layout.offset_y + layout.card_size * 0.5;
        let (status, msg) = state.handle_event(
            &mut cs,
            left_click(),
            bounds,
            mouse::Cursor::Available(iced::Point::new(gap_x, mid_y)),
        );
        assert_eq!(status, canvas::event::Status::Ignored);
        assert_eq!(msg, None);

        // Vertical gap between row 0 and row 1.
        let mid_x = layout.offset_x + layout.card_size * 0.5;
        let gap_y = layout.offset_y + layout.card_size + layout.gap * 0.5;
        let (status, msg) = state.handle_event(
            &mut cs,
            left_click(),
            bounds,
            mouse::Cursor::Available(iced::Point::new(mid_x, gap_y)),
        );
        assert_eq!(status, canvas::event::Status::Ignored);
        assert_eq!(msg, None);

        // Past the last row/column inside canvas bounds.
        let (status, msg) = state.handle_event(
            &mut cs,
            left_click(),
            bounds,
            mouse::Cursor::Available(iced::Point::new(bounds.width - 2.0, bounds.height - 2.0)),
        );
        assert_eq!(status, canvas::event::Status::Ignored);
        assert_eq!(msg, None);

        // Cursor unavailable / outside bounds.
        let (status, msg) = state.handle_event(&mut cs, left_click(), bounds, mouse::Cursor::Unavailable);
        assert_eq!(status, canvas::event::Status::Ignored);
        assert_eq!(msg, None);
    }

    #[test]
    fn input_locked_allows_face_down_click_through_and_blocks_face_up_mismatch() {
        let mut state = MemoryState::new();
        state.start_game_seeded(MemoryDifficulty::Medium, 3);
        state.cards[0].state = CardState::FaceUp;
        state.input_locked = true;
        let bounds = nominal_bounds();
        let layout = compute_memory_grid_layout(state.rows, state.cols, bounds.size()).expect("valid layout");
        let mut cs = MemoryCanvasState::default();

        // Clicking an already face-up mismatched card is captured with no message.
        let pt_up = card_center(layout, 0, 0);
        let (status, msg) = state.handle_event(&mut cs, left_click(), bounds, mouse::Cursor::Available(pt_up));
        assert_eq!(status, canvas::event::Status::Captured);
        assert_eq!(msg, None);

        // Clicking a 3rd face-down card during mismatch emits FlipCard immediately (P4).
        let pt_down = card_center(layout, 0, 1);
        let (status, msg) = state.handle_event(&mut cs, left_click(), bounds, mouse::Cursor::Available(pt_down));
        assert_eq!(status, canvas::event::Status::Captured);
        assert_eq!(msg, Some(MemoryInput::FlipCard(1)));

        // Click outside bounds remains ignored.
        let (status, msg) = state.handle_event(&mut cs, left_click(), bounds, mouse::Cursor::Unavailable);
        assert_eq!(status, canvas::event::Status::Ignored);
        assert_eq!(msg, None);
    }

    #[test]
    fn non_left_mouse_events_track_hover_and_stay_ignored() {
        let mut state = MemoryState::new();
        state.start_game_seeded(MemoryDifficulty::Easy, 5);
        let bounds = nominal_bounds();
        let layout = compute_memory_grid_layout(state.rows, state.cols, bounds.size()).expect("valid layout");
        let mut cs = MemoryCanvasState::default();

        let pt = card_center(layout, 1, 2);
        let move_ev = canvas::Event::Mouse(mouse::Event::CursorMoved { position: pt });
        let (status, msg) = state.handle_event(&mut cs, move_ev, bounds, mouse::Cursor::Available(pt));
        assert_eq!(status, canvas::event::Status::Ignored);
        assert_eq!(msg, None);
        assert_eq!(cs.hovered_card, Some(state.cols + 2));

        let right_click = canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right));
        let (status, msg) = state.handle_event(&mut cs, right_click, bounds, mouse::Cursor::Available(pt));
        assert_eq!(status, canvas::event::Status::Ignored);
        assert_eq!(msg, None);

        // Leaving canvas clears hovered_card.
        let (status, msg) = state.handle_event(&mut cs, left_click(), bounds, mouse::Cursor::Unavailable);
        assert_eq!(status, canvas::event::Status::Ignored);
        assert_eq!(msg, None);
        assert_eq!(cs.hovered_card, None);
    }

    #[test]
    fn empty_state_ignores_clicks_safely() {
        let state = MemoryState::new();
        let mut cs = MemoryCanvasState::default();
        let (status, msg) = state.handle_event(
            &mut cs,
            left_click(),
            nominal_bounds(),
            mouse::Cursor::Available(iced::Point::new(100.0, 100.0)),
        );
        assert_eq!(status, canvas::event::Status::Ignored);
        assert_eq!(msg, None);
        assert_eq!(cs.hovered_card, None);
    }
}
