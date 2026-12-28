// Wood Sudoku canvas layout geometry and input handling (`core::Game` impl).
//
// Owns centered board geometry (with crisp sub-box gaps across 4×4, 6×6, and
// 9×9 variants), pixel-to-cell hit testing, mouse cell selection/hover, and
// position-independent keyboard input (digits 1..=dim, Backspace/Delete/0 to
// clear, Arrows/WASD navigation, N for notes, Cmd/Ctrl+Z undo, Cmd/Ctrl+Shift+Z
// redo, R reset). Strictly zero `crate::ui` imports.

use iced::widget::canvas;
use iced::{keyboard, mouse, Rectangle, Size};

use crate::core::Game;

use super::board::SudokuSize;
use super::state::SudokuState;

/// Resolved centered board layout for Wood Sudoku. Shared by `input.rs` and the
/// UI canvas renderer so click hit-testing matches drawn tiles pixel-for-pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SudokuBoardLayout {
    pub origin_x: f32,
    pub origin_y: f32,
    pub board_w: f32,
    pub board_h: f32,
    pub cell_size: f32,
    pub box_gap: f32,
    pub box_rows: usize,
    pub box_cols: usize,
    pub dim: usize,
}

impl SudokuBoardLayout {
    /// Canvas-local bounding rectangle for cell `(row, col)`.
    pub fn cell_rect(&self, row: usize, col: usize) -> Rectangle {
        let x = self.origin_x + col as f32 * self.cell_size + (col / self.box_cols) as f32 * self.box_gap;
        let y = self.origin_y + row as f32 * self.cell_size + (row / self.box_rows) as f32 * self.box_gap;
        Rectangle {
            x,
            y,
            width: self.cell_size,
            height: self.cell_size,
        }
    }

    /// Map a canvas-local pixel `(x, y)` to `(row, col)` if it lands strictly
    /// inside a cell (excluding outer margins and inter-box gaps).
    pub fn pixel_to_cell(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let bx = x - self.origin_x;
        let by = y - self.origin_y;
        if bx < 0.0 || by < 0.0 || bx >= self.board_w || by >= self.board_h {
            return None;
        }

        let stack_cells_w = self.box_cols as f32 * self.cell_size;
        let stack_span = stack_cells_w + self.box_gap;
        let stack = (bx / stack_span).floor() as usize;
        let rem_x = bx - stack as f32 * stack_span;
        if rem_x >= stack_cells_w {
            return None;
        }
        let col = stack * self.box_cols + (rem_x / self.cell_size).floor() as usize;

        let band_cells_h = self.box_rows as f32 * self.cell_size;
        let band_span = band_cells_h + self.box_gap;
        let band = (by / band_span).floor() as usize;
        let rem_y = by - band as f32 * band_span;
        if rem_y >= band_cells_h {
            return None;
        }
        let row = band * self.box_rows + (rem_y / self.cell_size).floor() as usize;

        if row < self.dim && col < self.dim {
            Some((row, col))
        } else {
            None
        }
    }
}

/// Compute centered responsive Wood Sudoku board metrics inside `bounds`.
///
/// Fits the board cleanly inside ~82% of the viewport with crisp sub-box gaps
/// and zero clipping across 4×4 (2×2 boxes), 6×6 (2×3 boxes), and 9×9 (3×3
/// boxes). Returns `None` for unsupported `dim` or non-positive/non-finite
/// `bounds`.
pub fn compute_sudoku_board_layout(dim: usize, bounds: Size) -> Option<SudokuBoardLayout> {
    let size = SudokuSize::from_dim(dim)?;
    if !bounds.width.is_finite() || !bounds.height.is_finite() || bounds.width <= 0.0 || bounds.height <= 0.0 {
        return None;
    }

    const PADDING: f32 = 20.0;
    const FILL_RATIO: f32 = 0.82;
    const MAX_CELL_SIZE: f32 = 96.0;

    let (box_rows, box_cols) = size.box_dims();
    let h_gaps = (dim / box_cols).saturating_sub(1);
    let v_gaps = (dim / box_rows).saturating_sub(1);

    let avail_w = (bounds.width - PADDING * 2.0).max(1.0).min(bounds.width * FILL_RATIO);
    let avail_h = (bounds.height - PADDING * 2.0).max(1.0).min(bounds.height * FILL_RATIO);

    let mut box_gap = if bounds.width.min(bounds.height) >= 420.0 {
        4.0
    } else {
        2.0
    };
    if h_gaps as f32 * box_gap >= avail_w * 0.30 || v_gaps as f32 * box_gap >= avail_h * 0.30 {
        box_gap = 1.0;
    }

    let cell_w = (avail_w - h_gaps as f32 * box_gap) / dim as f32;
    let cell_h = (avail_h - v_gaps as f32 * box_gap) / dim as f32;
    let cell_size = cell_w.min(cell_h).clamp(1.0, MAX_CELL_SIZE);

    let board_w = dim as f32 * cell_size + h_gaps as f32 * box_gap;
    let board_h = dim as f32 * cell_size + v_gaps as f32 * box_gap;
    let origin_x = ((bounds.width - board_w) * 0.5).max(0.0);
    let origin_y = ((bounds.height - board_h) * 0.5).max(0.0);

    Some(SudokuBoardLayout {
        origin_x,
        origin_y,
        board_w,
        board_h,
        cell_size,
        box_gap,
        box_rows,
        box_cols,
        dim,
    })
}

/// Convenience hit-test converting canvas-local pixel `(x, y)` to `(row, col)`.
pub fn pixel_to_cell(x: f32, y: f32, dim: usize, bounds: Size) -> Option<(usize, usize)> {
    compute_sudoku_board_layout(dim, bounds)?.pixel_to_cell(x, y)
}

/// Canvas hover interaction state for Wood Sudoku.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SudokuCanvasState {
    pub hover_cell: Option<(usize, usize)>,
}

/// Game-local input intents emitted by Wood Sudoku's `Game::handle_event` and
/// bridged into the UI update loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SudokuInput {
    SelectCell(usize, usize),
    InputDigit(u8),
    ClearCell,
    MoveSelection(i32, i32),
    ToggleNoteMode,
    Undo,
    Redo,
    Reset,
}

impl Game for SudokuState {
    type Message = SudokuInput;
    type CanvasState = SudokuCanvasState;

    fn handle_event(
        &self,
        canvas_state: &mut Self::CanvasState,
        event: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Self::Message>) {
        // Keyboard input is cursor-position-independent: handle first.
        if let canvas::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event {
            if modifiers.command() {
                if let keyboard::Key::Character(c) = key.as_ref() {
                    if c.eq_ignore_ascii_case("z") {
                        let msg = if modifiers.shift() {
                            SudokuInput::Redo
                        } else {
                            SudokuInput::Undo
                        };
                        return (canvas::event::Status::Captured, Some(msg));
                    }
                    if c.eq_ignore_ascii_case("y") {
                        return (canvas::event::Status::Captured, Some(SudokuInput::Redo));
                    }
                }
                return (canvas::event::Status::Ignored, None);
            }

            let dim = self.dim();
            let msg = match key.as_ref() {
                keyboard::Key::Named(named) => match named {
                    keyboard::key::Named::ArrowUp => Some(SudokuInput::MoveSelection(-1, 0)),
                    keyboard::key::Named::ArrowDown => Some(SudokuInput::MoveSelection(1, 0)),
                    keyboard::key::Named::ArrowLeft => Some(SudokuInput::MoveSelection(0, -1)),
                    keyboard::key::Named::ArrowRight => Some(SudokuInput::MoveSelection(0, 1)),
                    keyboard::key::Named::Backspace | keyboard::key::Named::Delete => Some(SudokuInput::ClearCell),
                    _ => None,
                },
                keyboard::Key::Character(c) => match c.to_ascii_lowercase().as_str() {
                    "0" => Some(SudokuInput::ClearCell),
                    "1" => Some(SudokuInput::InputDigit(1)),
                    "2" => Some(SudokuInput::InputDigit(2)),
                    "3" => Some(SudokuInput::InputDigit(3)),
                    "4" => Some(SudokuInput::InputDigit(4)),
                    "5" if dim >= 5 => Some(SudokuInput::InputDigit(5)),
                    "6" if dim >= 6 => Some(SudokuInput::InputDigit(6)),
                    "7" if dim >= 7 => Some(SudokuInput::InputDigit(7)),
                    "8" if dim >= 8 => Some(SudokuInput::InputDigit(8)),
                    "9" if dim >= 9 => Some(SudokuInput::InputDigit(9)),
                    "w" => Some(SudokuInput::MoveSelection(-1, 0)),
                    "s" => Some(SudokuInput::MoveSelection(1, 0)),
                    "a" => Some(SudokuInput::MoveSelection(0, -1)),
                    "d" => Some(SudokuInput::MoveSelection(0, 1)),
                    "n" => Some(SudokuInput::ToggleNoteMode),
                    "r" if modifiers.shift() => Some(SudokuInput::Reset),
                    _ => None,
                },
                _ => None,
            };

            return match msg {
                Some(m) => (canvas::event::Status::Captured, Some(m)),
                None => (canvas::event::Status::Ignored, None),
            };
        }

        let Some(pos) = cursor.position_in(bounds) else {
            canvas_state.hover_cell = None;
            return (canvas::event::Status::Ignored, None);
        };

        let hit = pixel_to_cell(pos.x, pos.y, self.dim(), bounds.size());
        canvas_state.hover_cell = hit;

        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => match hit {
                Some((r, c)) => (canvas::event::Status::Captured, Some(SudokuInput::SelectCell(r, c))),
                None => (canvas::event::Status::Ignored, None),
            },
            _ => (canvas::event::Status::Ignored, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds() -> Rectangle {
        Rectangle {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 600.0,
        }
    }

    fn char_key(ch: &str, modifiers: keyboard::Modifiers) -> canvas::Event {
        let key = keyboard::Key::Character(ch.into());
        canvas::Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Unidentified(keyboard::key::NativeCode::Unidentified),
            location: keyboard::Location::Standard,
            modifiers,
            text: None,
        })
    }

    fn named_key(named: keyboard::key::Named) -> canvas::Event {
        let key = keyboard::Key::Named(named);
        canvas::Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Unidentified(keyboard::key::NativeCode::Unidentified),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::default(),
            text: None,
        })
    }

    #[test]
    fn layout_guards_invalid_dims_and_bounds() {
        assert!(compute_sudoku_board_layout(0, Size::new(800.0, 600.0)).is_none());
        assert!(compute_sudoku_board_layout(5, Size::new(800.0, 600.0)).is_none());
        assert!(compute_sudoku_board_layout(9, Size::new(0.0, 600.0)).is_none());
        assert!(compute_sudoku_board_layout(9, Size::new(800.0, -1.0)).is_none());
        assert!(compute_sudoku_board_layout(9, Size::new(f32::NAN, 600.0)).is_none());
    }

    #[test]
    fn layout_centers_and_hit_tests_every_cell_for_all_sizes() {
        let viewport = Size::new(800.0, 600.0);
        for dim in [4usize, 6, 9] {
            let layout = compute_sudoku_board_layout(dim, viewport).expect("valid layout");
            assert!((layout.origin_x + layout.board_w * 0.5 - 400.0).abs() < 1e-3);
            assert!((layout.origin_y + layout.board_h * 0.5 - 300.0).abs() < 1e-3);
            assert!(layout.origin_x >= 0.0 && layout.origin_y >= 0.0);
            assert!(layout.origin_x + layout.board_w <= viewport.width + 1e-3);
            assert!(layout.origin_y + layout.board_h <= viewport.height + 1e-3);

            for r in 0..dim {
                for c in 0..dim {
                    let rect = layout.cell_rect(r, c);
                    let cx = rect.x + rect.width * 0.5;
                    let cy = rect.y + rect.height * 0.5;
                    assert_eq!(layout.pixel_to_cell(cx, cy), Some((r, c)));
                    assert_eq!(pixel_to_cell(cx, cy, dim, viewport), Some((r, c)));
                }
            }

            // Clicking strictly inside the first horizontal box gap returns None.
            let left_rect = layout.cell_rect(0, layout.box_cols - 1);
            let gap_x = left_rect.x + left_rect.width + layout.box_gap * 0.5;
            let mid_y = left_rect.y + left_rect.height * 0.5;
            assert_eq!(layout.pixel_to_cell(gap_x, mid_y), None);
        }
    }

    #[test]
    fn left_click_selects_cell_and_updates_hover() {
        let state = SudokuState::from_key("sudoku_6x6_1").expect("exists");
        let mut cs = SudokuCanvasState::default();
        let b = bounds();
        let layout = compute_sudoku_board_layout(6, b.size()).expect("valid");
        let rect = layout.cell_rect(3, 4);
        let cursor = mouse::Cursor::Available(iced::Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5));
        let ev = canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let (status, msg) = state.handle_event(&mut cs, ev, b, cursor);
        assert_eq!(status, canvas::event::Status::Captured);
        assert_eq!(msg, Some(SudokuInput::SelectCell(3, 4)));
        assert_eq!(cs.hover_cell, Some((3, 4)));
    }

    #[test]
    fn keyboard_clamps_digits_to_dim_and_handles_all_shortcuts() {
        let s4 = SudokuState::from_key("sudoku_4x4_1").expect("exists");
        let mut cs = SudokuCanvasState::default();
        let b = bounds();
        let out = mouse::Cursor::Unavailable;

        // 4×4 accepts 1..=4, ignores 5..=9.
        assert_eq!(
            s4.handle_event(&mut cs, char_key("4", keyboard::Modifiers::default()), b, out),
            (canvas::event::Status::Captured, Some(SudokuInput::InputDigit(4)))
        );
        assert_eq!(
            s4.handle_event(&mut cs, char_key("5", keyboard::Modifiers::default()), b, out),
            (canvas::event::Status::Ignored, None)
        );
        assert_eq!(
            s4.handle_event(&mut cs, char_key("9", keyboard::Modifiers::default()), b, out),
            (canvas::event::Status::Ignored, None)
        );

        // 9×9 accepts 9.
        let s9 = SudokuState::from_key("sudoku_9x9_1").expect("exists");
        assert_eq!(
            s9.handle_event(&mut cs, char_key("9", keyboard::Modifiers::default()), b, out),
            (canvas::event::Status::Captured, Some(SudokuInput::InputDigit(9)))
        );

        // Clear keys: 0, Backspace, Delete.
        assert_eq!(
            s4.handle_event(&mut cs, char_key("0", keyboard::Modifiers::default()), b, out),
            (canvas::event::Status::Captured, Some(SudokuInput::ClearCell))
        );
        assert_eq!(
            s4.handle_event(&mut cs, named_key(keyboard::key::Named::Backspace), b, out),
            (canvas::event::Status::Captured, Some(SudokuInput::ClearCell))
        );
        assert_eq!(
            s4.handle_event(&mut cs, named_key(keyboard::key::Named::Delete), b, out),
            (canvas::event::Status::Captured, Some(SudokuInput::ClearCell))
        );

        // Navigation, note mode, reset, undo/redo.
        assert_eq!(
            s4.handle_event(&mut cs, named_key(keyboard::key::Named::ArrowUp), b, out),
            (canvas::event::Status::Captured, Some(SudokuInput::MoveSelection(-1, 0)))
        );
        assert_eq!(
            s4.handle_event(&mut cs, char_key("D", keyboard::Modifiers::default()), b, out),
            (canvas::event::Status::Captured, Some(SudokuInput::MoveSelection(0, 1)))
        );
        assert_eq!(
            s4.handle_event(&mut cs, char_key("n", keyboard::Modifiers::default()), b, out),
            (canvas::event::Status::Captured, Some(SudokuInput::ToggleNoteMode))
        );
        // Bare R must NOT reset (cross-game consistency with Tiling Rotate, P5); require Shift+R.
        assert_eq!(
            s4.handle_event(&mut cs, char_key("r", keyboard::Modifiers::default()), b, out),
            (canvas::event::Status::Ignored, None)
        );
        assert_eq!(
            s4.handle_event(&mut cs, char_key("R", keyboard::Modifiers::SHIFT), b, out),
            (canvas::event::Status::Captured, Some(SudokuInput::Reset))
        );
        assert_eq!(
            s4.handle_event(&mut cs, char_key("z", keyboard::Modifiers::COMMAND), b, out),
            (canvas::event::Status::Captured, Some(SudokuInput::Undo))
        );
        assert_eq!(
            s4.handle_event(
                &mut cs,
                char_key("Z", keyboard::Modifiers::COMMAND.union(keyboard::Modifiers::SHIFT)),
                b,
                out
            ),
            (canvas::event::Status::Captured, Some(SudokuInput::Redo))
        );
        assert_eq!(
            s4.handle_event(&mut cs, char_key("y", keyboard::Modifiers::COMMAND), b, out),
            (canvas::event::Status::Captured, Some(SudokuInput::Redo))
        );
        // Command+R/N/W ignored so OS shortcuts pass through.
        assert_eq!(
            s4.handle_event(&mut cs, char_key("r", keyboard::Modifiers::COMMAND), b, out),
            (canvas::event::Status::Ignored, None)
        );
    }
}
