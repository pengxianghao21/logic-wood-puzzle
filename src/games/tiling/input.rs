// Tiling input handling: Game::handle_event impl for TilingState.
//
// Moved from ui/event.rs into games/tiling/ so each game owns its input
// parsing. Phase B games (memory click / sudoku selection / sokoban arrows)
// implement their own Game::handle_event instead of adding if-else to ui/.

use iced::widget::canvas;
use iced::{keyboard, mouse, Rectangle};

use crate::core::Game;

use super::block::Block;
use super::state::{GamePhase, TilingState};
use super::{
    compute_tray_layout, TilingCanvasState, BOARD_OFFSET_X, BOARD_OFFSET_Y, CELL_SIZE, INVALID_FLASH_FRAMES,
    TRAY_CELL_SIZE,
};

/// Game-local input intents emitted by Tiling's `Game::handle_event` and
/// translated into shell messages by the UI layer.
#[derive(Debug, Clone, PartialEq)]
pub enum TilingInput {
    StartDrag(usize, f32, f32),
    PickUpBlock(usize, f32, f32),
    ClickPlace(f32, f32),
    ReturnBlockToTray(usize),
    DragMove(f32, f32),
    EndDrag,
    RotateBlock,
    FlipBlock,
    RotateHovered(usize),
    FlipHovered(usize),
    Undo,
    Redo,
    ToggleHelp,
}

fn hit_test_tray_block(block: &Block, block_x: f32, block_y: f32, px: f32, py: f32) -> bool {
    for &(r, c) in &block.cells {
        let cx = block_x + c as f32 * TRAY_CELL_SIZE;
        let cy = block_y + r as f32 * TRAY_CELL_SIZE;
        if px >= cx && px < cx + TRAY_CELL_SIZE && py >= cy && py < cy + TRAY_CELL_SIZE {
            return true;
        }
    }
    false
}

fn hit_test_board_cell(game: &TilingState, px: f32, py: f32) -> Option<(usize, usize)> {
    let bx = px - BOARD_OFFSET_X;
    let by = py - BOARD_OFFSET_Y;
    if bx < 0.0 || by < 0.0 {
        return None;
    }
    let col = (bx / CELL_SIZE) as usize;
    let row = (by / CELL_SIZE) as usize;
    if row < game.board.rows && col < game.board.active_cols {
        Some((row, col))
    } else {
        None
    }
}

fn hit_test_board_block(game: &TilingState, px: f32, py: f32) -> Option<usize> {
    let (row, col) = hit_test_board_cell(game, px, py)?;
    game.board.grid[row][col]
}

impl Game for TilingState {
    type Message = TilingInput;
    type CanvasState = TilingCanvasState;

    fn handle_event(
        &self,
        state: &mut Self::CanvasState,
        event: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Self::Message>) {
        if state.invalid_flash_remaining > 0 {
            state.invalid_flash_remaining = state.invalid_flash_remaining.saturating_sub(1);
            if state.invalid_flash_remaining == 0 {
                state.invalid_cells.clear();
            }
        }

        // Keyboard shortcuts are cursor-independent (except R/F on hovered board blocks),
        // so handle them before cursor bounds checks.
        if let canvas::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event {
            if modifiers.command() {
                if let keyboard::Key::Character(c) = key.as_ref() {
                    if c.eq_ignore_ascii_case("z") {
                        if modifiers.shift() {
                            return (canvas::event::Status::Captured, Some(TilingInput::Redo));
                        }
                        return (canvas::event::Status::Captured, Some(TilingInput::Undo));
                    }
                    if c.eq_ignore_ascii_case("y") {
                        return (canvas::event::Status::Captured, Some(TilingInput::Redo));
                    }
                }
                // Never intercept other OS command chords (e.g. Cmd+H, Cmd+R, Cmd+F, Cmd+W).
                return (canvas::event::Status::Ignored, None);
            }
            if let keyboard::Key::Character(c) = key.as_ref() {
                match c.to_lowercase().as_str() {
                    "r" => {
                        if self.dragging.is_some() {
                            return (canvas::event::Status::Captured, Some(TilingInput::RotateBlock));
                        }
                        if let Some(pos) = cursor.position_in(bounds) {
                            if let Some(block_id) = hit_test_board_block(self, pos.x, pos.y) {
                                return (
                                    canvas::event::Status::Captured,
                                    Some(TilingInput::RotateHovered(block_id)),
                                );
                            }
                        }
                        if self.phase == GamePhase::Playing
                            && (self.selected_block.is_some() || !self.tray_blocks.is_empty())
                        {
                            return (canvas::event::Status::Captured, Some(TilingInput::RotateBlock));
                        }
                    }
                    "f" => {
                        if self.dragging.is_some() {
                            return (canvas::event::Status::Captured, Some(TilingInput::FlipBlock));
                        }
                        if let Some(pos) = cursor.position_in(bounds) {
                            if let Some(block_id) = hit_test_board_block(self, pos.x, pos.y) {
                                return (
                                    canvas::event::Status::Captured,
                                    Some(TilingInput::FlipHovered(block_id)),
                                );
                            }
                        }
                        if self.phase == GamePhase::Playing
                            && (self.selected_block.is_some() || !self.tray_blocks.is_empty())
                        {
                            return (canvas::event::Status::Captured, Some(TilingInput::FlipBlock));
                        }
                    }
                    "h" => {
                        return (canvas::event::Status::Captured, Some(TilingInput::ToggleHelp));
                    }
                    _ => {}
                }
            }
            return (canvas::event::Status::Ignored, None);
        }

        // Always finish an active drag on Left button release, even when the pointer
        // leaves the canvas bounds (prevents permanently stuck drags).
        if let canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) = event {
            if let Some(ref drag) = self.dragging {
                if cursor.position_in(bounds).is_none() {
                    state.hover_pos = None;
                }
                if let Some(snap) = drag.snap_pos {
                    if !self.board.is_valid_placement(&drag.block, snap) {
                        state.invalid_flash_remaining = INVALID_FLASH_FRAMES;
                        state.invalid_cells.clear();
                        for &(dr, dc) in &drag.block.cells {
                            let r = snap.row as i8 + dr;
                            let c = snap.col as i8 + dc;
                            if r >= 0 && c >= 0 {
                                state.invalid_cells.push((r as usize, c as usize));
                            }
                        }
                    }
                }
                return (canvas::event::Status::Captured, Some(TilingInput::EndDrag));
            }
            return (canvas::event::Status::Ignored, None);
        }

        // Mouse wheel rotates the active piece in-hand or mid-drag (P1).
        if let canvas::Event::Mouse(mouse::Event::WheelScrolled { delta }) = event {
            if self.phase == GamePhase::Playing
                && (self.dragging.is_some() || self.selected_block.is_some() || !self.tray_blocks.is_empty())
            {
                let should_rotate = match delta {
                    mouse::ScrollDelta::Lines { y, x } => y.abs() > 0.0 || x.abs() > 0.0,
                    mouse::ScrollDelta::Pixels { y, x } => {
                        let d = if y.abs() >= x.abs() { y } else { x };
                        state.wheel_accum += d;
                        if state.wheel_accum.abs() >= 24.0 {
                            state.wheel_accum = 0.0;
                            true
                        } else {
                            false
                        }
                    }
                };
                if should_rotate {
                    return (canvas::event::Status::Captured, Some(TilingInput::RotateBlock));
                }
                return (canvas::event::Status::Captured, None);
            }
            return (canvas::event::Status::Ignored, None);
        }

        // Right-click while actively dragging ALWAYS rotates the held piece in mid-air
        // and never deletes a placed block beneath the cursor (P1).
        if let canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) = event {
            if self.dragging.is_some() {
                return (canvas::event::Status::Captured, Some(TilingInput::RotateBlock));
            }
        }

        let cursor_pos = match cursor.position_in(bounds) {
            Some(p) => p,
            None => {
                state.hover_pos = None;
                return (canvas::event::Status::Ignored, None);
            }
        };
        state.hover_pos = Some((cursor_pos.x, cursor_pos.y));

        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if self.dragging.is_some() {
                    return (canvas::event::Status::Captured, None);
                }
                let tray_x = self.tray_start_x();
                let layout = compute_tray_layout(&self.tray_blocks, tray_x);
                for (id, bx, by) in &layout {
                    if let Some((_, block)) = self.tray_blocks.iter().find(|(bid, _)| bid == id) {
                        if hit_test_tray_block(block, *bx, *by, cursor_pos.x, cursor_pos.y) {
                            return (
                                canvas::event::Status::Captured,
                                Some(TilingInput::StartDrag(*id, cursor_pos.x, cursor_pos.y)),
                            );
                        }
                    }
                }
                if let Some(block_id) = hit_test_board_block(self, cursor_pos.x, cursor_pos.y) {
                    return (
                        canvas::event::Status::Captured,
                        Some(TilingInput::PickUpBlock(block_id, cursor_pos.x, cursor_pos.y)),
                    );
                }
                if self.phase == GamePhase::Playing
                    && self.selected_block.is_some()
                    && hit_test_board_cell(self, cursor_pos.x, cursor_pos.y).is_some()
                {
                    return (
                        canvas::event::Status::Captured,
                        Some(TilingInput::ClickPlace(cursor_pos.x, cursor_pos.y)),
                    );
                }
                (canvas::event::Status::Ignored, None)
            }
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                if let Some(block_id) = hit_test_board_block(self, cursor_pos.x, cursor_pos.y) {
                    return (
                        canvas::event::Status::Captured,
                        Some(TilingInput::ReturnBlockToTray(block_id)),
                    );
                }
                if self.phase == GamePhase::Playing && (self.selected_block.is_some() || !self.tray_blocks.is_empty()) {
                    return (canvas::event::Status::Captured, Some(TilingInput::RotateBlock));
                }
                (canvas::event::Status::Ignored, None)
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if self.dragging.is_some() {
                    return (
                        canvas::event::Status::Captured,
                        Some(TilingInput::DragMove(cursor_pos.x, cursor_pos.y)),
                    );
                }
                (canvas::event::Status::Ignored, None)
            }
            _ => (canvas::event::Status::Ignored, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::tiling::{BoardPos, DragState, GameMode};

    fn bounds() -> Rectangle {
        Rectangle {
            x: 0.0,
            y: 0.0,
            width: 960.0,
            height: 500.0,
        }
    }

    fn key_event(ch: &str, modifiers: keyboard::Modifiers) -> canvas::Event {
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

    fn playing_state() -> TilingState {
        let mut s = TilingState::new();
        s.start_game(GameMode::FullBoard);
        s
    }

    #[test]
    fn left_release_outside_canvas_ends_active_drag() {
        let mut s = playing_state();
        let (id, block) = s.tray_blocks.remove(0);
        s.dragging = Some(DragState {
            block_id: id,
            block,
            cursor_pos: (100.0, 100.0),
            snap_pos: None,
            from_board: false,
            tray_index: Some(0),
        });
        let mut cs = TilingCanvasState {
            hover_pos: Some((100.0, 100.0)),
            ..Default::default()
        };
        let ev = canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
        let (status, msg) = s.handle_event(&mut cs, ev, bounds(), mouse::Cursor::Unavailable);
        assert_eq!(status, canvas::event::Status::Captured);
        assert!(matches!(msg, Some(TilingInput::EndDrag)));
        assert!(cs.hover_pos.is_none());
    }

    #[test]
    fn keyboard_shortcuts_fire_when_cursor_outside_canvas() {
        let mut s = playing_state();
        let mut cs = TilingCanvasState::default();

        let (status, msg) = s.handle_event(
            &mut cs,
            key_event("z", keyboard::Modifiers::COMMAND),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert_eq!(status, canvas::event::Status::Captured);
        assert!(matches!(msg, Some(TilingInput::Undo)));

        let (status, msg) = s.handle_event(
            &mut cs,
            key_event("z", keyboard::Modifiers::COMMAND.union(keyboard::Modifiers::SHIFT)),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert_eq!(status, canvas::event::Status::Captured);
        assert!(matches!(msg, Some(TilingInput::Redo)));

        let (status, msg) = s.handle_event(
            &mut cs,
            key_event("h", keyboard::Modifiers::default()),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert_eq!(status, canvas::event::Status::Captured);
        assert!(matches!(msg, Some(TilingInput::ToggleHelp)));

        // R and F work while dragging even if cursor left the canvas.
        let (id, block) = s.tray_blocks.remove(0);
        s.dragging = Some(DragState {
            block_id: id,
            block,
            cursor_pos: (50.0, 50.0),
            snap_pos: None,
            from_board: false,
            tray_index: Some(0),
        });
        let (_, msg_r) = s.handle_event(
            &mut cs,
            key_event("r", keyboard::Modifiers::default()),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        let (_, msg_f) = s.handle_event(
            &mut cs,
            key_event("f", keyboard::Modifiers::default()),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert!(matches!(msg_r, Some(TilingInput::RotateBlock)));
        assert!(matches!(msg_f, Some(TilingInput::FlipBlock)));
    }

    #[test]
    fn uppercase_keys_match_case_insensitively() {
        let mut s = playing_state();
        let mut cs = TilingCanvasState::default();

        // Cmd+Shift+"Z" (common when Shift uppercases key character) must trigger Redo.
        let (status, msg) = s.handle_event(
            &mut cs,
            key_event("Z", keyboard::Modifiers::COMMAND.union(keyboard::Modifiers::SHIFT)),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert_eq!(status, canvas::event::Status::Captured);
        assert!(matches!(msg, Some(TilingInput::Redo)));

        // CapsLock uppercase H / R / F.
        let (_, msg_h) = s.handle_event(
            &mut cs,
            key_event("H", keyboard::Modifiers::default()),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert!(matches!(msg_h, Some(TilingInput::ToggleHelp)));

        let (id, block) = s.tray_blocks.remove(0);
        s.dragging = Some(DragState {
            block_id: id,
            block,
            cursor_pos: (50.0, 50.0),
            snap_pos: None,
            from_board: false,
            tray_index: Some(0),
        });
        let (_, msg_r) = s.handle_event(
            &mut cs,
            key_event("R", keyboard::Modifiers::default()),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        let (_, msg_f) = s.handle_event(
            &mut cs,
            key_event("F", keyboard::Modifiers::default()),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert!(matches!(msg_r, Some(TilingInput::RotateBlock)));
        assert!(matches!(msg_f, Some(TilingInput::FlipBlock)));
    }

    #[test]
    fn command_modifier_does_not_intercept_r_f_h() {
        let mut s = playing_state();
        let (id, block) = s.tray_blocks.remove(0);
        s.dragging = Some(DragState {
            block_id: id,
            block,
            cursor_pos: (50.0, 50.0),
            snap_pos: None,
            from_board: false,
            tray_index: Some(0),
        });
        let mut cs = TilingCanvasState::default();
        for ch in ["r", "R", "f", "F", "h", "H"] {
            let (status, msg) = s.handle_event(
                &mut cs,
                key_event(ch, keyboard::Modifiers::COMMAND),
                bounds(),
                mouse::Cursor::Available(iced::Point::new(50.0, 50.0)),
            );
            assert_eq!(status, canvas::event::Status::Ignored, "Cmd+{ch} must be ignored");
            assert!(msg.is_none(), "Cmd+{ch} must not emit a message");
        }
    }

    #[test]
    fn click_tray_and_board_pass_cursor_coordinates() {
        let mut s = playing_state();
        let mut cs = TilingCanvasState::default();
        let tray_x = s.tray_start_x();
        let layout = compute_tray_layout(&s.tray_blocks, tray_x);
        let (first_id, bx, by) = layout[0];
        let click_x = bx + 5.0;
        let click_y = by + 5.0;

        let ev = canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let (status, msg) = s.handle_event(
            &mut cs,
            ev.clone(),
            bounds(),
            mouse::Cursor::Available(iced::Point::new(click_x, click_y)),
        );
        assert_eq!(status, canvas::event::Status::Captured);
        match msg {
            Some(TilingInput::StartDrag(id, x, y)) => {
                assert_eq!(id, first_id);
                assert!((x - click_x).abs() < 1e-4);
                assert!((y - click_y).abs() < 1e-4);
            }
            other => panic!("expected StartDrag with cursor coords, got {other:?}"),
        }

        // Place block 0 on the board at (0,0) and click it to verify PickUpBlock coords.
        let (bid, blk) = s.tray_blocks.remove(0);
        assert!(s.board.try_place(bid, &blk, BoardPos { row: 0, col: 0 }));
        let board_click_x = BOARD_OFFSET_X + 10.0;
        let board_click_y = BOARD_OFFSET_Y + 10.0;
        let (status, msg) = s.handle_event(
            &mut cs,
            ev,
            bounds(),
            mouse::Cursor::Available(iced::Point::new(board_click_x, board_click_y)),
        );
        assert_eq!(status, canvas::event::Status::Captured);
        match msg {
            Some(TilingInput::PickUpBlock(id, x, y)) => {
                assert_eq!(id, bid);
                assert!((x - board_click_x).abs() < 1e-4);
                assert!((y - board_click_y).abs() < 1e-4);
            }
            other => panic!("expected PickUpBlock with cursor coords, got {other:?}"),
        }
    }

    #[test]
    fn r_and_f_emit_rotate_and_flip_for_selected_or_tray_block_when_not_dragging() {
        let mut s = playing_state();
        let mut cs = TilingCanvasState::default();

        // Not dragging, cursor outside canvas, tray non-empty -> emits RotateBlock / FlipBlock.
        let (status_r, msg_r) = s.handle_event(
            &mut cs,
            key_event("r", keyboard::Modifiers::default()),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        let (status_f, msg_f) = s.handle_event(
            &mut cs,
            key_event("f", keyboard::Modifiers::default()),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert_eq!(status_r, canvas::event::Status::Captured);
        assert_eq!(msg_r, Some(TilingInput::RotateBlock));
        assert_eq!(status_f, canvas::event::Status::Captured);
        assert_eq!(msg_f, Some(TilingInput::FlipBlock));

        // Hovering a placed board block still takes priority and emits RotateHovered / FlipHovered.
        let (bid, blk) = s.tray_blocks.remove(0);
        assert!(s.board.try_place(bid, &blk, BoardPos { row: 0, col: 0 }));
        let board_cursor = mouse::Cursor::Available(iced::Point::new(BOARD_OFFSET_X + 10.0, BOARD_OFFSET_Y + 10.0));
        let (_, msg_hr) = s.handle_event(
            &mut cs,
            key_event("r", keyboard::Modifiers::default()),
            bounds(),
            board_cursor,
        );
        let (_, msg_hf) = s.handle_event(
            &mut cs,
            key_event("f", keyboard::Modifiers::default()),
            bounds(),
            board_cursor,
        );
        assert_eq!(msg_hr, Some(TilingInput::RotateHovered(bid)));
        assert_eq!(msg_hf, Some(TilingInput::FlipHovered(bid)));

        // Empty tray + no selection + no drag -> ignored.
        s.tray_blocks.clear();
        s.selected_block = None;
        let (status_empty, msg_empty) = s.handle_event(
            &mut cs,
            key_event("r", keyboard::Modifiers::default()),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert_eq!(status_empty, canvas::event::Status::Ignored);
        assert_eq!(msg_empty, None);
    }

    #[test]
    fn right_click_while_dragging_over_placed_block_rotates_instead_of_removing() {
        let mut s = playing_state();
        let (placed_id, placed_blk) = s.tray_blocks.remove(0);
        assert!(s.board.try_place(placed_id, &placed_blk, BoardPos { row: 0, col: 0 }));

        let (drag_id, drag_blk) = s.tray_blocks.remove(0);
        s.dragging = Some(DragState {
            block_id: drag_id,
            block: drag_blk,
            cursor_pos: (BOARD_OFFSET_X + 10.0, BOARD_OFFSET_Y + 10.0),
            snap_pos: None,
            from_board: false,
            tray_index: Some(0),
        });
        let mut cs = TilingCanvasState::default();
        let ev = canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right));
        let (status, msg) = s.handle_event(
            &mut cs,
            ev,
            bounds(),
            mouse::Cursor::Available(iced::Point::new(BOARD_OFFSET_X + 10.0, BOARD_OFFSET_Y + 10.0)),
        );
        assert_eq!(status, canvas::event::Status::Captured);
        assert_eq!(
            msg,
            Some(TilingInput::RotateBlock),
            "right-click while dragging must rotate held piece, never remove placed block underneath"
        );
    }

    #[test]
    fn wheel_scroll_and_cmd_y_and_click_place_work() {
        let mut s = playing_state();
        let mut cs = TilingCanvasState::default();

        // Wheel scroll rotates active piece.
        let (st_w, msg_w) = s.handle_event(
            &mut cs,
            canvas::Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Lines { x: 0.0, y: 1.0 },
            }),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert_eq!(st_w, canvas::event::Status::Captured);
        assert_eq!(msg_w, Some(TilingInput::RotateBlock));

        // Cmd+Y emits Redo.
        let (st_y, msg_y) = s.handle_event(
            &mut cs,
            key_event("y", keyboard::Modifiers::COMMAND),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert_eq!(st_y, canvas::event::Status::Captured);
        assert_eq!(msg_y, Some(TilingInput::Redo));

        // Clicking empty board with a selected tray block emits ClickPlace (P2).
        s.selected_block = Some(s.tray_blocks[0].0);
        let click_pt = iced::Point::new(BOARD_OFFSET_X + CELL_SIZE + 5.0, BOARD_OFFSET_Y + 5.0);
        let (st_c, msg_c) = s.handle_event(
            &mut cs,
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            bounds(),
            mouse::Cursor::Available(click_pt),
        );
        assert_eq!(st_c, canvas::event::Status::Captured);
        assert!(matches!(msg_c, Some(TilingInput::ClickPlace(_, _))));
    }
}
