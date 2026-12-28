// Sokoban input handling: Game::handle_event impl for SokobanState.
//
// Keyboard: arrows / WASD move; Z / Ctrl/Cmd+Z undo; Ctrl/Cmd+Shift+Z / Ctrl/Cmd+Y
// redo; Shift+R reset (never bare R, preventing cross-game collision with Tiling
// rotate — P5). Mouse: left-click an adjacent cell moves/pushes toward it, and
// left-click along a clear straight corridor walks directly there (P2).

use iced::widget::canvas;
use iced::{keyboard, mouse, Rectangle, Size};

use crate::core::Game;

use super::level::Direction;
use super::state::SokobanState;
use super::{SokobanCanvasState, SokobanMessage};

/// Resolved centered layout metrics for the Sokoban warehouse board canvas.
/// Shared by `src/games/sokoban/input.rs` and `src/ui/draw.rs` so click-to-move
/// hit-testing matches rendered geometry pixel-for-pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SokobanBoardLayout {
    pub origin_x: f32,
    pub origin_y: f32,
    pub cell_size: f32,
}

/// Compute centered responsive Sokoban board metrics inside `bounds`.
///
/// Fits the board to ~82% of viewport width/height with at least 24px padding
/// on standard viewports, caps `cell_size` so compact `5×5` maps look big and
/// playable while larger `10×10` maps never clip, and centers horizontally and
/// vertically inside `bounds`. Returns `None` if `rows == 0`, `cols == 0`, or
/// `bounds` has non-positive / non-finite dimensions.
pub fn compute_sokoban_board_layout(rows: usize, cols: usize, bounds: Size) -> Option<SokobanBoardLayout> {
    if rows == 0
        || cols == 0
        || !bounds.width.is_finite()
        || !bounds.height.is_finite()
        || bounds.width <= 0.0
        || bounds.height <= 0.0
    {
        return None;
    }

    const PADDING: f32 = 24.0;
    const FILL_RATIO: f32 = 0.82;
    const MAX_CELL_SIZE: f32 = 88.0;

    let avail_w = (bounds.width - PADDING * 2.0).max(1.0).min(bounds.width * FILL_RATIO);
    let avail_h = (bounds.height - PADDING * 2.0).max(1.0).min(bounds.height * FILL_RATIO);
    let cell_size = (avail_w / cols as f32)
        .min(avail_h / rows as f32)
        .clamp(1.0, MAX_CELL_SIZE);
    let board_w = cols as f32 * cell_size;
    let board_h = rows as f32 * cell_size;
    let origin_x = ((bounds.width - board_w) * 0.5).max(0.0);
    let origin_y = ((bounds.height - board_h) * 0.5).max(0.0);

    Some(SokobanBoardLayout {
        origin_x,
        origin_y,
        cell_size,
    })
}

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
                    if c.eq_ignore_ascii_case("z") {
                        if modifiers.shift() {
                            return (canvas::event::Status::Captured, Some(SokobanMessage::Redo));
                        }
                        return (canvas::event::Status::Captured, Some(SokobanMessage::Undo));
                    }
                    if c.eq_ignore_ascii_case("y") {
                        return (canvas::event::Status::Captured, Some(SokobanMessage::Redo));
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
                    "z" => {
                        return (canvas::event::Status::Captured, Some(SokobanMessage::Undo));
                    }
                    "r" if modifiers.shift() => {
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

        if let Some(cell) = pixel_to_cell(cursor_pos.x, cursor_pos.y, &self.level, bounds.size()) {
            state.hover_cell = Some(cell);
        } else {
            state.hover_cell = None;
        }

        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(target) = pixel_to_cell(cursor_pos.x, cursor_pos.y, &self.level, bounds.size()) else {
                    return (canvas::event::Status::Ignored, None);
                };
                match self.straight_line_walk_steps(target) {
                    Some((d, 1)) => (canvas::event::Status::Captured, Some(SokobanMessage::ClickMove(d))),
                    Some((d, steps)) => (
                        canvas::event::Status::Captured,
                        Some(SokobanMessage::ClickLineMove(d, steps)),
                    ),
                    None => (canvas::event::Status::Ignored, None),
                }
            }
            _ => (canvas::event::Status::Ignored, None),
        }
    }
}

/// Convert a canvas pixel position to a grid cell using centered board geometry, if inside the board.
fn pixel_to_cell(x: f32, y: f32, level: &super::level::Level, bounds: Size) -> Option<(usize, usize)> {
    let layout = compute_sokoban_board_layout(level.height, level.width, bounds)?;
    let bx = x - layout.origin_x;
    let by = y - layout.origin_y;
    if bx < 0.0 || by < 0.0 {
        return None;
    }
    let col = (bx / layout.cell_size).floor() as usize;
    let row = (by / layout.cell_size).floor() as usize;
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

    fn cell_center(layout: SokobanBoardLayout, row: usize, col: usize) -> (f32, f32) {
        (
            layout.origin_x + (col as f32 + 0.5) * layout.cell_size,
            layout.origin_y + (row as f32 + 0.5) * layout.cell_size,
        )
    }

    #[test]
    fn board_layout_guards_invalid_dimensions() {
        assert!(compute_sokoban_board_layout(0, 5, Size::new(800.0, 500.0)).is_none());
        assert!(compute_sokoban_board_layout(5, 0, Size::new(800.0, 500.0)).is_none());
        assert!(compute_sokoban_board_layout(5, 5, Size::new(0.0, 500.0)).is_none());
        assert!(compute_sokoban_board_layout(5, 5, Size::new(800.0, -10.0)).is_none());
        assert!(compute_sokoban_board_layout(5, 5, Size::new(f32::NAN, 500.0)).is_none());
    }

    #[test]
    fn board_layout_centers_5x5_and_10x10_without_clipping() {
        for bounds_size in [
            Size::new(1000.0, 640.0),
            Size::new(900.0, 600.0),
            Size::new(600.0, 400.0),
        ] {
            for (rows, cols) in [(5usize, 5usize), (10usize, 10usize)] {
                let layout = compute_sokoban_board_layout(rows, cols, bounds_size).expect("valid layout");
                let board_w = cols as f32 * layout.cell_size;
                let board_h = rows as f32 * layout.cell_size;

                // Strictly centered horizontally and vertically.
                let center_x = layout.origin_x + board_w * 0.5;
                let center_y = layout.origin_y + board_h * 0.5;
                assert!(
                    (center_x - bounds_size.width * 0.5).abs() < 1e-3,
                    "{rows}x{cols} @ {bounds_size:?}: not horizontally centered (origin_x={}, board_w={})",
                    layout.origin_x,
                    board_w
                );
                assert!(
                    (center_y - bounds_size.height * 0.5).abs() < 1e-3,
                    "{rows}x{cols} @ {bounds_size:?}: not vertically centered (origin_y={}, board_h={})",
                    layout.origin_y,
                    board_h
                );

                // Never clips viewport and keeps >= 24px margin on standard viewports.
                assert!(layout.origin_x >= 24.0 - 1e-3);
                assert!(layout.origin_y >= 24.0 - 1e-3);
                assert!(layout.origin_x + board_w <= bounds_size.width - 24.0 + 1e-3);
                assert!(layout.origin_y + board_h <= bounds_size.height - 24.0 + 1e-3);

                // 5x5 maps render large and playable (well above old fixed 44px on desktop viewports).
                if rows == 5 && cols == 5 {
                    assert!(
                        layout.cell_size >= 60.0,
                        "5x5 cell_size {} should be large and playable on {bounds_size:?}",
                        layout.cell_size
                    );
                }
            }
        }
    }

    #[test]
    fn pixel_to_cell_maps_to_grid() {
        let lvl = super::super::level::find("sokoban_intro_1").unwrap();
        let b = bounds().size();
        let layout = compute_sokoban_board_layout(lvl.height, lvl.width, b).expect("valid layout");
        let (cx, cy) = cell_center(layout, 2, 1);
        let cell = pixel_to_cell(cx, cy, &lvl, b);
        assert_eq!(cell, Some((2, 1)));
    }

    #[test]
    fn pixel_to_cell_returns_none_outside_board() {
        let lvl = super::super::level::find("sokoban_intro_1").unwrap();
        let b = bounds().size();
        let layout = compute_sokoban_board_layout(lvl.height, lvl.width, b).expect("valid layout");
        assert!(pixel_to_cell(1.0, 1.0, &lvl, b).is_none());
        assert!(pixel_to_cell(layout.origin_x - 1.0, layout.origin_y + 10.0, &lvl, b).is_none());
        assert!(pixel_to_cell(layout.origin_x + 100.0 * layout.cell_size, layout.origin_y, &lvl, b).is_none());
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
        let b = bounds();
        let layout = compute_sokoban_board_layout(s.level.height, s.level.width, b.size()).expect("valid layout");
        // Player at (3,2). Click the cell directly above: (2,2) — that's the box
        // cell, but click-to-move only translates to a direction; the state
        // machine decides whether it's a push or a block.
        let (px, py) = cell_center(layout, 2, 2);
        let ev = canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let (status, msg) = s.handle_event(&mut cs, ev, b, cursor_at(px, py));
        assert_eq!(status, canvas::event::Status::Captured);
        assert_eq!(msg, Some(SokobanMessage::ClickMove(Direction::Up)));
        assert_eq!(cs.hover_cell, Some((2, 2)));
    }

    #[test]
    fn centered_click_hit_testing_across_5x5_and_10x10_maps() {
        use super::super::level::{parse_xsb, Difficulty};

        // 5x5 map (Intro 1): player at (3,2).
        let s5 = state();
        // 10x10 map: player centered at (5,5).
        let xsb10 = [
            "##########",
            "#        #",
            "#  .     #",
            "#  $     #",
            "#        #",
            "#    @   #",
            "#        #",
            "#        #",
            "#        #",
            "##########",
        ]
        .join("\n");
        let lvl10 = parse_xsb("test_10x10", "10x10", Difficulty::Advanced, &xsb10).expect("10x10 parses");
        let s10 = SokobanState::new(lvl10);

        let ev = canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        for test_bounds in [
            Rectangle {
                x: 0.0,
                y: 0.0,
                width: 1000.0,
                height: 640.0,
            },
            Rectangle {
                x: 20.0,
                y: 40.0,
                width: 900.0,
                height: 600.0,
            },
        ] {
            for s in [&s5, &s10] {
                let layout = compute_sokoban_board_layout(s.level.height, s.level.width, test_bounds.size())
                    .expect("valid layout");
                let mut cs = SokobanCanvasState::default();
                let (pr, pc) = s.player;
                for (dir, (nr, nc)) in [
                    (Direction::Up, (pr - 1, pc)),
                    (Direction::Down, (pr + 1, pc)),
                    (Direction::Left, (pr, pc - 1)),
                    (Direction::Right, (pr, pc + 1)),
                ] {
                    let (lx, ly) = cell_center(layout, nr, nc);
                    let global = cursor_at(test_bounds.x + lx, test_bounds.y + ly);
                    let (status, msg) = s.handle_event(&mut cs, ev.clone(), test_bounds, global);
                    assert_eq!(status, canvas::event::Status::Captured);
                    assert_eq!(msg, Some(SokobanMessage::ClickMove(dir)));
                    assert_eq!(cs.hover_cell, Some((nr, nc)));
                }
            }
        }
    }

    #[test]
    fn click_non_adjacent_cell_is_ignored() {
        let s = state();
        let mut cs = SokobanCanvasState::default();
        let b = bounds();
        let layout = compute_sokoban_board_layout(s.level.height, s.level.width, b.size()).expect("valid layout");
        // Player (3,2); click (0,0) — not adjacent.
        let (px, py) = cell_center(layout, 0, 0);
        let ev = canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let (status, msg) = s.handle_event(&mut cs, ev, b, cursor_at(px, py));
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
    fn uppercase_keys_match_case_insensitively_and_require_shift_for_reset() {
        let s = state();
        let mut cs = SokobanCanvasState::default();

        // Bare R (without Shift) MUST NOT trigger Reset (P5 cross-game consistency).
        for ch in ["r", "R"] {
            let (status, msg) = s.handle_event(
                &mut cs,
                key_event(ch, keyboard::Modifiers::default()),
                bounds(),
                mouse::Cursor::Unavailable,
            );
            assert_eq!(
                status,
                canvas::event::Status::Ignored,
                "bare {ch} must not reset Sokoban"
            );
            assert_eq!(msg, None);
        }

        // Shift+R triggers Reset.
        let (status, msg) = s.handle_event(
            &mut cs,
            key_event("R", keyboard::Modifiers::SHIFT),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert_eq!(status, canvas::event::Status::Captured);
        assert_eq!(msg, Some(SokobanMessage::Reset));

        // Bare Z triggers Undo; Cmd+Y triggers Redo.
        let (status, msg) = s.handle_event(
            &mut cs,
            key_event("z", keyboard::Modifiers::default()),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert_eq!(status, canvas::event::Status::Captured);
        assert_eq!(msg, Some(SokobanMessage::Undo));

        let (status, msg) = s.handle_event(
            &mut cs,
            key_event("y", keyboard::Modifiers::COMMAND),
            bounds(),
            mouse::Cursor::Unavailable,
        );
        assert_eq!(status, canvas::event::Status::Captured);
        assert_eq!(msg, Some(SokobanMessage::Redo));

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

    #[test]
    fn click_clear_straight_corridor_emits_line_move() {
        use super::super::level::{parse_xsb, Difficulty};
        let xsb = ["#######", "#@   .#", "#  $  #", "#######"].join("\n");
        let lvl = parse_xsb("corridor_click", "Corridor", Difficulty::Intro, &xsb).expect("parses");
        let s = SokobanState::new(lvl);
        let mut cs = SokobanCanvasState::default();
        let b = bounds();
        let layout = compute_sokoban_board_layout(s.level.height, s.level.width, b.size()).expect("valid layout");
        let (px, py) = cell_center(layout, 1, 4);
        let ev = canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let (status, msg) = s.handle_event(&mut cs, ev, b, cursor_at(px, py));
        assert_eq!(status, canvas::event::Status::Captured);
        assert_eq!(msg, Some(SokobanMessage::ClickLineMove(Direction::Right, 3)));
    }
}
