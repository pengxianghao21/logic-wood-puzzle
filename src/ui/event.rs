// UI 事件处理子模块：Canvas 交互事件

use iced::widget::canvas;
use iced::{keyboard, mouse, Rectangle};

use crate::game::GameState;

use super::{
    compute_tray_layout, CanvasState, Message, PuzzleApp, BOARD_OFFSET_X, BOARD_OFFSET_Y, CELL_SIZE,
    INVALID_FLASH_FRAMES, TRAY_CELL_SIZE,
};

fn hit_test_tray_block(block: &crate::block::Block, block_x: f32, block_y: f32, px: f32, py: f32) -> bool {
    for &(r, c) in &block.cells {
        let cx = block_x + c as f32 * TRAY_CELL_SIZE;
        let cy = block_y + r as f32 * TRAY_CELL_SIZE;
        if px >= cx && px < cx + TRAY_CELL_SIZE && py >= cy && py < cy + TRAY_CELL_SIZE {
            return true;
        }
    }
    false
}

fn hit_test_board_block(game: &GameState, px: f32, py: f32) -> Option<usize> {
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

/// Canvas 事件处理
pub fn handle_event(
    app: &PuzzleApp,
    state: &mut CanvasState,
    event: canvas::Event,
    bounds: Rectangle,
    cursor: mouse::Cursor,
) -> (canvas::event::Status, Option<Message>) {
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
            if app.game.dragging.is_some() {
                return (canvas::event::Status::Captured, None);
            }
            let tray_x = app.tray_start_x();
            let layout = compute_tray_layout(&app.game.tray_blocks, tray_x);
            for (id, bx, by) in &layout {
                if let Some((_, block)) = app.game.tray_blocks.iter().find(|(bid, _)| bid == id) {
                    if hit_test_tray_block(block, *bx, *by, cursor_pos.x, cursor_pos.y) {
                        return (canvas::event::Status::Captured, Some(Message::StartDrag(*id)));
                    }
                }
            }
            if let Some(block_id) = hit_test_board_block(&app.game, cursor_pos.x, cursor_pos.y) {
                return (canvas::event::Status::Captured, Some(Message::PickUpBlock(block_id)));
            }
            (canvas::event::Status::Ignored, None)
        }
        canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
            if let Some(block_id) = hit_test_board_block(&app.game, cursor_pos.x, cursor_pos.y) {
                return (
                    canvas::event::Status::Captured,
                    Some(Message::ReturnBlockToTray(block_id)),
                );
            }
            (canvas::event::Status::Ignored, None)
        }
        canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
            if app.game.dragging.is_some() {
                return (
                    canvas::event::Status::Captured,
                    Some(Message::DragMove(cursor_pos.x, cursor_pos.y)),
                );
            }
            (canvas::event::Status::Ignored, None)
        }
        canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
            if app.game.dragging.is_some() {
                if let Some(ref drag) = app.game.dragging {
                    if let Some(snap) = drag.snap_pos {
                        if !app.game.board.is_valid_placement(&drag.block, snap) {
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
                return (canvas::event::Status::Captured, Some(Message::EndDrag));
            }
            (canvas::event::Status::Ignored, None)
        }
        canvas::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
            // Ctrl+Z = Undo, Ctrl+Shift+Z = Redo
            if modifiers.command() {
                if let keyboard::Key::Character(c) = key.as_ref() {
                    if c == "z" {
                        if modifiers.shift() {
                            return (canvas::event::Status::Captured, Some(Message::Redo));
                        } else {
                            return (canvas::event::Status::Captured, Some(Message::Undo));
                        }
                    }
                }
            }
            match key.as_ref() {
                keyboard::Key::Character("r") => {
                    if app.game.dragging.is_some() {
                        return (canvas::event::Status::Captured, Some(Message::RotateBlock));
                    }
                    if let Some(block_id) = hit_test_board_block(&app.game, cursor_pos.x, cursor_pos.y) {
                        return (canvas::event::Status::Captured, Some(Message::RotateHovered(block_id)));
                    }
                }
                keyboard::Key::Character("f") => {
                    if app.game.dragging.is_some() {
                        return (canvas::event::Status::Captured, Some(Message::FlipBlock));
                    }
                    if let Some(block_id) = hit_test_board_block(&app.game, cursor_pos.x, cursor_pos.y) {
                        return (canvas::event::Status::Captured, Some(Message::FlipHovered(block_id)));
                    }
                }
                keyboard::Key::Character("h") => {
                    return (canvas::event::Status::Captured, Some(Message::ToggleHelp));
                }
                _ => {}
            }
            (canvas::event::Status::Ignored, None)
        }
        _ => (canvas::event::Status::Ignored, None),
    }
}
