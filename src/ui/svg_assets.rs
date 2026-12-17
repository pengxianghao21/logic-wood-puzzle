// Compile-time embedded SVG visual assets (`assets/svg/*.svg`) and iced widget helpers.
//
// All 30 bespoke workshop SVGs (3 Home box emblems, 12 UI toolbar icons, 15 carved
// Memory Match nature totems) are embedded via `include_bytes!` for offline, zero-I/O
// single-binary rendering through `iced::widget::svg`.

#![allow(dead_code)] // Exported for Wave 2B (`ui-screens-ux`) views.

use iced::widget::svg;
use iced::{Color, Element, Length};

use crate::core::GameKind;

// === Embedded SVG byte slices ===

const GAME_TILING_SVG: &[u8] = include_bytes!("../../assets/svg/game_tiling.svg");
const GAME_MEMORY_SVG: &[u8] = include_bytes!("../../assets/svg/game_memory.svg");
const GAME_SOKOBAN_SVG: &[u8] = include_bytes!("../../assets/svg/game_sokoban.svg");

const ICON_SOUND_ON_SVG: &[u8] = include_bytes!("../../assets/svg/icon_sound_on.svg");
const ICON_SOUND_OFF_SVG: &[u8] = include_bytes!("../../assets/svg/icon_sound_off.svg");
const ICON_SUN_SVG: &[u8] = include_bytes!("../../assets/svg/icon_sun.svg");
const ICON_MOON_SVG: &[u8] = include_bytes!("../../assets/svg/icon_moon.svg");
const ICON_BACK_SVG: &[u8] = include_bytes!("../../assets/svg/icon_back.svg");
const ICON_HINT_SVG: &[u8] = include_bytes!("../../assets/svg/icon_hint.svg");
const ICON_UNDO_SVG: &[u8] = include_bytes!("../../assets/svg/icon_undo.svg");
const ICON_REDO_SVG: &[u8] = include_bytes!("../../assets/svg/icon_redo.svg");
const ICON_ROTATE_SVG: &[u8] = include_bytes!("../../assets/svg/icon_rotate.svg");
const ICON_FLIP_SVG: &[u8] = include_bytes!("../../assets/svg/icon_flip.svg");
const ICON_RESET_SVG: &[u8] = include_bytes!("../../assets/svg/icon_reset.svg");
const ICON_STAMP_SVG: &[u8] = include_bytes!("../../assets/svg/icon_stamp.svg");

const MEMORY_TOTEM_SVGS: [&[u8]; 15] = [
    include_bytes!("../../assets/svg/totem_01_leaf.svg"),
    include_bytes!("../../assets/svg/totem_02_acorn.svg"),
    include_bytes!("../../assets/svg/totem_03_owl.svg"),
    include_bytes!("../../assets/svg/totem_04_mushroom.svg"),
    include_bytes!("../../assets/svg/totem_05_boat.svg"),
    include_bytes!("../../assets/svg/totem_06_pine.svg"),
    include_bytes!("../../assets/svg/totem_07_moon.svg"),
    include_bytes!("../../assets/svg/totem_08_sun.svg"),
    include_bytes!("../../assets/svg/totem_09_flower.svg"),
    include_bytes!("../../assets/svg/totem_10_butterfly.svg"),
    include_bytes!("../../assets/svg/totem_11_whale.svg"),
    include_bytes!("../../assets/svg/totem_12_house.svg"),
    include_bytes!("../../assets/svg/totem_13_star.svg"),
    include_bytes!("../../assets/svg/totem_14_shell.svg"),
    include_bytes!("../../assets/svg/totem_15_feather.svg"),
];

/// Harmonized woodland/Morandi card border tint paired with each of the 15 Memory Match totems.
const MEMORY_TOTEM_ACCENTS: [(f32, f32, f32); 15] = [
    (0.373, 0.522, 0.392), // 01 leaf: moss sage (#5F8564)
    (0.722, 0.490, 0.294), // 02 acorn: warm caramel (#B87D4B)
    (0.580, 0.447, 0.553), // 03 owl: muted plum (#94728D)
    (0.788, 0.431, 0.322), // 04 mushroom: terracotta (#C96E52)
    (0.388, 0.518, 0.604), // 05 boat: slate teal (#63849A)
    (0.325, 0.490, 0.353), // 06 pine: woodland pine (#537D5A)
    (0.435, 0.471, 0.608), // 07 moon: twilight indigo (#6F789B)
    (0.851, 0.643, 0.306), // 08 sun: honey ochre (#D9A44E)
    (0.831, 0.541, 0.471), // 09 flower: dusty coral (#D48A78)
    (0.710, 0.396, 0.427), // 10 butterfly: rosewood (#B5656D)
    (0.349, 0.510, 0.627), // 11 whale: deep fjord (#5982A0)
    (0.722, 0.420, 0.231), // 12 house: workshop terracotta (#B86B3B)
    (0.780, 0.541, 0.133), // 13 star: stamp gold (#C78A22)
    (0.788, 0.690, 0.541), // 14 shell: birch sand (#C9B08A)
    (0.553, 0.604, 0.369), // 15 feather: olive moss (#8D9A5E)
];

/// Toolbar and navigation icons embedded from `assets/svg/icon_*.svg`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UiIcon {
    SoundOn,
    SoundOff,
    Sun,
    Moon,
    Back,
    Hint,
    Undo,
    Redo,
    Rotate,
    Flip,
    Reset,
    Stamp,
}

impl UiIcon {
    /// All 12 embedded UI icon variants in deterministic order.
    pub const ALL: [UiIcon; 12] = [
        UiIcon::SoundOn,
        UiIcon::SoundOff,
        UiIcon::Sun,
        UiIcon::Moon,
        UiIcon::Back,
        UiIcon::Hint,
        UiIcon::Undo,
        UiIcon::Redo,
        UiIcon::Rotate,
        UiIcon::Flip,
        UiIcon::Reset,
        UiIcon::Stamp,
    ];
}

/// Raw SVG byte slice for a game box emblem.
fn game_emblem_bytes(kind: GameKind) -> &'static [u8] {
    match kind {
        GameKind::Tiling => GAME_TILING_SVG,
        GameKind::Memory => GAME_MEMORY_SVG,
        GameKind::Sokoban => GAME_SOKOBAN_SVG,
        GameKind::Sudoku => GAME_TILING_SVG,
    }
}

/// Raw SVG byte slice for a UI toolbar icon.
fn ui_icon_bytes(icon: UiIcon) -> &'static [u8] {
    match icon {
        UiIcon::SoundOn => ICON_SOUND_ON_SVG,
        UiIcon::SoundOff => ICON_SOUND_OFF_SVG,
        UiIcon::Sun => ICON_SUN_SVG,
        UiIcon::Moon => ICON_MOON_SVG,
        UiIcon::Back => ICON_BACK_SVG,
        UiIcon::Hint => ICON_HINT_SVG,
        UiIcon::Undo => ICON_UNDO_SVG,
        UiIcon::Redo => ICON_REDO_SVG,
        UiIcon::Rotate => ICON_ROTATE_SVG,
        UiIcon::Flip => ICON_FLIP_SVG,
        UiIcon::Reset => ICON_RESET_SVG,
        UiIcon::Stamp => ICON_STAMP_SVG,
    }
}

/// Raw SVG byte slice for a Memory Match totem (`pattern_id` wraps safely modulo 15).
fn memory_totem_bytes(pattern_id: usize) -> &'static [u8] {
    MEMORY_TOTEM_SVGS[pattern_id % MEMORY_TOTEM_SVGS.len()]
}

/// Return the embedded `svg::Handle` for a Home wooden game box emblem.
pub fn game_emblem(kind: GameKind) -> svg::Handle {
    svg::Handle::from_memory(game_emblem_bytes(kind))
}

/// Render a Home wooden game box emblem SVG at `size × size` preserving its full workshop palette.
pub fn game_emblem_svg<'a, M: 'a>(kind: GameKind, size: f32) -> Element<'a, M> {
    svg(game_emblem(kind))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

/// Return the embedded `svg::Handle` for a UI toolbar icon.
pub fn ui_icon_handle(icon: UiIcon) -> svg::Handle {
    svg::Handle::from_memory(ui_icon_bytes(icon))
}

/// Render a UI toolbar SVG icon tinted to `color` at `size × size`.
pub fn themed_icon<'a, M: 'a>(icon: UiIcon, size: f32, color: Color) -> Element<'a, M> {
    svg(ui_icon_handle(icon))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
        .into()
}

/// Return the embedded `svg::Handle` for a carved Memory Match totem (`0..15`, wrapping safely).
pub fn memory_totem_handle(pattern_id: usize) -> svg::Handle {
    svg::Handle::from_memory(memory_totem_bytes(pattern_id))
}

/// Render a carved Memory Match nature totem SVG at `size × size` with an optional tint override.
pub fn memory_totem_svg<'a, M: 'a>(pattern_id: usize, size: f32, tint: Option<Color>) -> Element<'a, M> {
    let widget = svg(memory_totem_handle(pattern_id))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size));
    match tint {
        Some(color) => widget
            .style(move |_theme, _status| svg::Style { color: Some(color) })
            .into(),
        None => widget.into(),
    }
}

/// Harmonized accent color corresponding to `pattern_id` (0..15, wrapping safely) for Memory card framing.
pub fn memory_totem_accent_color(pattern_id: usize) -> Color {
    let (r, g, b) = MEMORY_TOTEM_ACCENTS[pattern_id % MEMORY_TOTEM_ACCENTS.len()];
    Color::from_rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_svg_bytes(label: &str, bytes: &[u8]) {
        assert!(!bytes.is_empty(), "{label}: embedded SVG bytes must be non-empty");
        let text = std::str::from_utf8(bytes).expect("embedded SVG must be valid UTF-8");
        assert!(text.contains("<svg"), "{label}: missing <svg root element");
        assert!(text.contains("viewBox="), "{label}: missing viewBox attribute");
        assert!(!text.contains("<text"), "{label}: SVG must not embed <text> elements");
    }

    #[test]
    fn all_game_emblems_load_non_empty_svg() {
        for kind in [GameKind::Tiling, GameKind::Memory, GameKind::Sokoban, GameKind::Sudoku] {
            assert_valid_svg_bytes(&format!("emblem::{kind:?}"), game_emblem_bytes(kind));
            let _handle = game_emblem(kind);
            let _el: Element<'static, ()> = game_emblem_svg(kind, 96.0);
        }
    }

    #[test]
    fn all_ui_icons_load_non_empty_svg() {
        assert_eq!(UiIcon::ALL.len(), 12);
        for icon in UiIcon::ALL {
            assert_valid_svg_bytes(&format!("icon::{icon:?}"), ui_icon_bytes(icon));
            let _handle = ui_icon_handle(icon);
            let _el: Element<'static, ()> = themed_icon(icon, 20.0, Color::from_rgb(0.22, 0.15, 0.09));
        }
    }

    #[test]
    fn all_15_memory_totems_load_and_wrap_safely() {
        assert_eq!(MEMORY_TOTEM_SVGS.len(), 15);
        for id in 0..15 {
            assert_valid_svg_bytes(&format!("totem::{id}"), memory_totem_bytes(id));
            let _handle = memory_totem_handle(id);
            let _el_natural: Element<'static, ()> = memory_totem_svg(id, 48.0, None);
            let _el_tinted: Element<'static, ()> = memory_totem_svg(id, 48.0, Some(memory_totem_accent_color(id)));
        }
        // Out-of-range pattern_id wraps safely modulo 15 without panicking.
        assert_eq!(memory_totem_bytes(15), memory_totem_bytes(0));
        assert_eq!(memory_totem_bytes(37), memory_totem_bytes(7));
        let _wrapped = memory_totem_handle(100);
    }
}
