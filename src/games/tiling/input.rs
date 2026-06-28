// Tiling input handling: Game::handle_event impl for TilingState.
//
// Moved from ui/event.rs into games/tiling/ so each game owns its input
// parsing. Phase B games (memory click / sudoku selection / sokoban arrows)
// implement their own Game::handle_event instead of adding if-else to ui/.

use iced::widget::canvas;
use iced::{keyboard, mouse, Rectangle};

use crate::core::Game;

use super::block::Block;
use super::state::TilingState;
use super::{
    compute_tray_layout, TilingCanvasState, BOARD_OFFSET_X, BOARD_OFFSET_Y, CELL_SIZE, INVALID_FLASH_FRAMES,
    TRAY_CELL_SIZE,
};

type TilingMessage = crate::ui::Message;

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

fn hit_test_board_block(game: &TilingState, px: f32, py: f32) -> Option<usize> {
    let bx = px - BOARD_OFFSET_X;
    let by = py - BOARD_OFFSET_Y;
    if bx < 0.0 || by < 0.0 {
        return None;
    }
    let col = (bx / CELL_SIZE) as usize;
    let row = (by / CELL_SIZE) as usize;
    if row < game.board.rows && col < game.board.active_cols {
        game.board.grid[row][col]
    } else {
        None
    }
}

impl Game for TilingState {
    type Message = TilingMessage;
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
                            return (canvas::event::Status::Captured, Some(TilingMessage::StartDrag(*id)));
                        }
                    }
                }
                if let Some(block_id) = hit_test_board_block(self, cursor_pos.x, cursor_pos.y) {
                    return (
                        canvas::event::Status::Captured,
                        Some(TilingMessage::PickUpBlock(block_id)),
                    );
                }
                (canvas::event::Status::Ignored, None)
            }
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                if let Some(block_id) = hit_test_board_block(self, cursor_pos.x, cursor_pos.y) {
                    return (
                        canvas::event::Status::Captured,
                        Some(TilingMessage::ReturnBlockToTray(block_id)),
                    );
                }
                (canvas::event::Status::Ignored, None)
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if self.dragging.is_some() {
                    return (
                        canvas::event::Status::Captured,
                        Some(TilingMessage::DragMove(cursor_pos.x, cursor_pos.y)),
                    );
                }
                (canvas::event::Status::Ignored, None)
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if self.dragging.is_some() {
                    if let Some(ref drag) = self.dragging {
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
                    }
                    return (canvas::event::Status::Captured, Some(TilingMessage::EndDrag));
                }
                (canvas::event::Status::Ignored, None)
            }
            canvas::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                if modifiers.command() {
                    if let keyboard::Key::Character(c) = key.as_ref() {
                        if c == "z" {
                            if modifiers.shift() {
                                return (canvas::event::Status::Captured, Some(TilingMessage::Redo));
                            } else {
                                return (canvas::event::Status::Captured, Some(TilingMessage::Undo));
                            }
                        }
                    }
                }
                match key.as_ref() {
                    keyboard::Key::Character("r") => {
                        if self.dragging.is_some() {
                            return (canvas::event::Status::Captured, Some(TilingMessage::RotateBlock));
                        }
                        if let Some(block_id) = hit_test_board_block(self, cursor_pos.x, cursor_pos.y) {
                            return (
                                canvas::event::Status::Captured,
                                Some(TilingMessage::RotateHovered(block_id)),
                            );
                        }
                    }
                    keyboard::Key::Character("f") => {
                        if self.dragging.is_some() {
                            return (canvas::event::Status::Captured, Some(TilingMessage::FlipBlock));
                        }
                        if let Some(block_id) = hit_test_board_block(self, cursor_pos.x, cursor_pos.y) {
                            return (
                                canvas::event::Status::Captured,
                                Some(TilingMessage::FlipHovered(block_id)),
                            );
                        }
                    }
                    keyboard::Key::Character("h") => {
                        return (canvas::event::Status::Captured, Some(TilingMessage::ToggleHelp));
                    }
                    _ => {}
                }
                (canvas::event::Status::Ignored, None)
            }
            _ => (canvas::event::Status::Ignored, None),
        }
    }
}
