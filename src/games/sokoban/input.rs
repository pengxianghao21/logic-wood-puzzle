// Sokoban input handling: Game::handle_event impl for SokobanState.
//
// Keyboard: arrows / WASD move; Ctrl/Cmd+Z undo; Shift+Z (or Cmd+Shift+Z)
// redo; R reset. Mouse: left-click an orthogonally-adjacent cell moves the
// player toward it (clicking an adjacent box attempts a push in that direction).

use iced::widget::canvas;
use iced::{keyboard, mouse, Rectangle};

use crate::core::Game;

use super::level::Direction;
use super::state::SokobanState;
use super::{SokobanCanvasState, SokobanMessage, SOKO_BOARD_OFFSET_X, SOKO_BOARD_OFFSET_Y, SOKO_CELL_SIZE};

impl Game for SokobanState {
    type Message = SokobanMessage;
    type CanvasState = SokobanCanvasState;

    fn handle_event(
        &self,
        state: &mut Self::CanvasState,
        event: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Self::Message>) {
        // Keyboard events don't depend on cursor position — handle them first
        // so arrow/WASD/undo/redo/reset still fire when the cursor left the canvas.
        if let canvas::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event {
            if modifiers.command() {
                if let keyboard::Key::Character(c) = key.as_ref() {
                    if c.to_lowercase() == "z" {
                        if modifiers.shift() {
                            return (canvas::event::Status::Captured, Some(SokobanMessage::Redo));
                        }
                        return (canvas::event::Status::Captured, Some(SokobanMessage::Undo));
                    }
                }
                return (canvas::event::Status::Ignored, None);
            }
            let dir = match key.as_ref() {
                keyboard::Key::Named(k) => match k {
                    keyboard::key::Named::ArrowUp => Some(Direction::Up),
                    keyboard::key::Named::ArrowDown => Some(Direction::Down),
                    keyboard::key::Named::ArrowLeft => Some(Direction::Left),
                    keyboard::key::Named::ArrowRight => Some(Direction::Right),
                    _ => None,
                },
                keyboard::Key::Character(c) => match c.to_lowercase().as_str() {
                    "w" => Some(Direction::Up),
                    "s" => Some(Direction::Down),
                    "a" => Some(Direction::Left),
                    "d" => Some(Direction::Right),
                    "r" => {
                        return (canvas::event::Status::Captured, Some(SokobanMessage::Reset));
                    }
                    _ => None,
                },
                _ => None,
            };
            return match dir {
                Some(d) => (canvas::event::Status::Captured, Some(SokobanMessage::Move(d))),
                None => (canvas::event::Status::Ignored, None),
            };
        }

        let cursor_pos = match cursor.position_in(bounds) {
            Some(p) => p,
            None => {
                state.hover_cell = None;
                return (canvas::event::Status::Ignored, None);
            }
        };

        if let Some(cell) = pixel_to_cell(cursor_pos.x, cursor_pos.y, &self.level) {
            state.hover_cell = Some(cell);
        } else {
            state.hover_cell = None;
        }

        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(target) = pixel_to_cell(cursor_pos.x, cursor_pos.y, &self.level) else {
                    return (canvas::event::Status::Ignored, None);
                };
                match direction_to_adjacent(self.player, target) {
                    Some(d) => (canvas::event::Status::Captured, Some(SokobanMessage::ClickMove(d))),
                    None => (canvas::event::Status::Ignored, None),
                }
            }
            _ => (canvas::event::Status::Ignored, None),
        }
    }
}

/// Convert a canvas pixel position to a grid cell, if inside the board.
fn pixel_to_cell(x: f32, y: f32, level: &super::level::Level) -> Option<(usize, usize)> {
    let bx = x - SOKO_BOARD_OFFSET_X;
    let by = y - SOKO_BOARD_OFFSET_Y;
    if bx < 0.0 || by < 0.0 {
        return None;
    }
    let col = (bx / SOKO_CELL_SIZE) as usize;
    let row = (by / SOKO_CELL_SIZE) as usize;
    if row < level.height && col < level.width {
        Some((row, col))
    } else {
        None
    }
}

/// Direction from `player` to `target` if `target` is orthogonally adjacent.
fn direction_to_adjacent(player: (usize, usize), target: (usize, usize)) -> Option<Direction> {
    let dr = target.0 as i32 - player.0 as i32;
    let dc = target.1 as i32 - player.1 as i32;
    match (dr, dc) {
        (-1, 0) => Some(Direction::Up),
        (1, 0) => Some(Direction::Down),
        (0, -1) => Some(Direction::Left),
        (0, 1) => Some(Direction::Right),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::sokoban::state::SokobanState;

    fn state() -> SokobanState {
        SokobanState::from_key("sokoban_intro_1").unwrap()
    }

    fn bounds() -> Rectangle {
        Rectangle {
            x: 0.0,
            y: 0.0,
            width: 600.0,
            height: 400.0,
        }
    }

    fn cursor_at(x: f32, y: f32) -> mouse::Cursor {
        mouse::Cursor::Available(iced::Point::new(x, y))
    }

    #[test]
    fn pixel_to_cell_maps_to_grid() {
        let lvl = super::super::level::find("sokoban_intro_1").unwrap();
        // Intro 1 is 5 wide. Cell (2,1) center ~ offset + 1.5*cell.
        let cell = pixel_to_cell(
            SOKO_BOARD_OFFSET_X + 1.5 * SOKO_CELL_SIZE,
            SOKO_BOARD_OFFSET_Y + 2.5 * SOKO_CELL_SIZE,
            &lvl,
        );
        assert_eq!(cell, Some((2, 1)));
    }

    #[test]
    fn pixel_to_cell_returns_none_outside_board() {
        let lvl = super::super::level::find("sokoban_intro_1").unwrap();
        assert!(pixel_to_cell(1.0, 1.0, &lvl).is_none());
        assert!(pixel_to_cell(SOKO_BOARD_OFFSET_X + 100.0 * SOKO_CELL_SIZE, SOKO_BOARD_OFFSET_Y, &lvl).is_none());
    }

    #[test]
    fn direction_to_adjacent_only_orthogonal() {
        let p = (3, 3);
        assert_eq!(direction_to_adjacent(p, (2, 3)), Some(Direction::Up));
        assert_eq!(direction_to_adjacent(p, (4, 3)), Some(Direction::Down));
        assert_eq!(direction_to_adjacent(p, (3, 2)), Some(Direction::Left));
        assert_eq!(direction_to_adjacent(p, (3, 4)), Some(Direction::Right));
        assert_eq!(direction_to_adjacent(p, (2, 2)), None);
        assert_eq!(direction_to_adjacent(p, (3, 3)), None);
    }

    #[test]
    fn click_adjacent_cell_emits_click_move() {
        let s = state();
        let mut cs = SokobanCanvasState::default();
        // Player at (3,2). Click the cell directly above: (2,2) — that's the box
        // cell, but click-to-move only translates to a direction; the state
        // machine decides whether it's a push or a block.
        let px = SOKO_BOARD_OFFSET_X + 2.5 * SOKO_CELL_SIZE;
        let py = SOKO_BOARD_OFFSET_Y + 2.5 * SOKO_CELL_SIZE;
        let ev = canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let (status, msg) = s.handle_event(&mut cs, ev, bounds(), cursor_at(px, py));
        assert_eq!(status, canvas::event::Status::Captured);
        assert_eq!(msg, Some(SokobanMessage::ClickMove(Direction::Up)));
    }

    #[test]
    fn click_non_adjacent_cell_is_ignored() {
        let s = state();
        let mut cs = SokobanCanvasState::default();
        // Player (3,2); click (0,0) — not adjacent.
        let px = SOKO_BOARD_OFFSET_X + 0.5 * SOKO_CELL_SIZE;
        let py = SOKO_BOARD_OFFSET_Y + 0.5 * SOKO_CELL_SIZE;
        let ev = canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let (status, msg) = s.handle_event(&mut cs, ev, bounds(), cursor_at(px, py));
        assert_eq!(status, canvas::event::Status::Ignored);
        assert_eq!(msg, None);
    }

    #[test]
    fn keyboard_fires_when_cursor_outside_canvas() {
        // Regression: arrow keys must still produce a Move message even when the
        // cursor has left the canvas (keyboard input is position-independent).
        let s = state();
        let mut cs = SokobanCanvasState::default();
        let ev = canvas::Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::ArrowUp),
            modified_key: keyboard::Key::Named(keyboard::key::Named::ArrowUp),
            physical_key: keyboard::key::Physical::Unidentified(keyboard::key::NativeCode::Unidentified),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::default(),
            text: None,
        });
        let cursor_outside = mouse::Cursor::Unavailable;
        let (status, msg) = s.handle_event(&mut cs, ev, bounds(), cursor_outside);
        assert_eq!(status, canvas::event::Status::Captured);
        assert_eq!(msg, Some(SokobanMessage::Move(Direction::Up)));
    }

    #[test]
    fn undo_redo_keys_fire_when_cursor_outside_canvas() {
        // Regression (same root cause): Cmd/Ctrl+Z / Cmd/Ctrl+Shift+Z must fire
        // regardless of cursor position. Uses Modifiers::COMMAND (platform-correct:
        // LOGO on macOS, CTRL elsewhere) to match the code's `modifiers.command()`.
        let s = state();
        let mut cs = SokobanCanvasState::default();
        let z = keyboard::Key::Character("z".into());
        let undo_ev = canvas::Event::Keyboard(keyboard::Event::KeyPressed {
            key: z.clone(),
            modified_key: z.clone(),
            physical_key: keyboard::key::Physical::Unidentified(keyboard::key::NativeCode::Unidentified),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::COMMAND,
            text: None,
        });
        let (status, msg) = s.handle_event(&mut cs, undo_ev, bounds(), mouse::Cursor::Unavailable);
        assert_eq!(status, canvas::event::Status::Captured);
        assert_eq!(msg, Some(SokobanMessage::Undo));

        let redo_ev = canvas::Event::Keyboard(keyboard::Event::KeyPressed {
            key: z.clone(),
            modified_key: z,
            physical_key: keyboard::key::Physical::Unidentified(keyboard::key::NativeCode::Unidentified),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::COMMAND.union(keyboard::Modifiers::SHIFT),
            text: None,
        });
        let (status, msg) = s.handle_event(&mut cs, redo_ev, bounds(), mouse::Cursor::Unavailable);
        assert_eq!(status, canvas::event::Status::Captured);
        assert_eq!(msg, Some(SokobanMessage::Redo));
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

    #[test]
    fn command_modifier_does_not_intercept_wasd_or_reset() {
        let s = state();
        let mut cs = SokobanCanvasState::default();
        for ch in ["w", "a", "s", "d", "r", "W", "R"] {
            let ev = key_event(ch, keyboard::Modifiers::COMMAND);
            let (status, msg) = s.handle_event(&mut cs, ev, bounds(), mouse::Cursor::Unavailable);
            assert_eq!(
                status,
                canvas::event::Status::Ignored,
                "Command+{ch} must not be captured by Sokoban"
            );
            assert_eq!(msg, None, "Command+{ch} must not emit a game message");
        }
    }

    #[test]
    fn uppercase_keys_match_case_insensitively() {
        let s = state();
        let mut cs = SokobanCanvasState::default();

        let (status, msg) = s.handle_event(
            &mut cs,
            key_event("R", keyboard::Modifiers::default()),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert_eq!(status, canvas::event::Status::Captured);
        assert_eq!(msg, Some(SokobanMessage::Reset));

        let (status, msg) = s.handle_event(
            &mut cs,
            key_event("W", keyboard::Modifiers::default()),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert_eq!(status, canvas::event::Status::Captured);
        assert_eq!(msg, Some(SokobanMessage::Move(Direction::Up)));

        let (status, msg) = s.handle_event(
            &mut cs,
            key_event("Z", keyboard::Modifiers::COMMAND),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert_eq!(status, canvas::event::Status::Captured);
        assert_eq!(msg, Some(SokobanMessage::Undo));

        let (status, msg) = s.handle_event(
            &mut cs,
            key_event("Z", keyboard::Modifiers::COMMAND.union(keyboard::Modifiers::SHIFT)),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert_eq!(status, canvas::event::Status::Captured);
        assert_eq!(msg, Some(SokobanMessage::Redo));
    }
}
