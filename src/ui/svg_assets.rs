// Compile-time embedded SVG visual assets (`assets/svg/*.svg`) and iced widget helpers.
//
// All 31 bespoke workshop SVGs (4 Home box emblems, 12 UI toolbar icons, 15 carved
// Memory Match nature totems) are embedded via `include_bytes!` for offline, zero-I/O
// single-binary rendering through `iced::widget::svg`.

#![allow(dead_code)] // Exported for Wave 2B (`ui-screens-ux`) views.

use iced::widget::svg;
use iced::{Color, Element, Length};

use crate::core::{GameKind, Language};
use crate::games::memory::MemoryDifficulty;

// === Embedded SVG byte slices ===

const GAME_TILING_SVG: &[u8] = include_bytes!("../../assets/svg/game_tiling.svg");
const GAME_MEMORY_SVG: &[u8] = include_bytes!("../../assets/svg/game_memory.svg");
const GAME_SOKOBAN_SVG: &[u8] = include_bytes!("../../assets/svg/game_sokoban.svg");
const GAME_SUDOKU_SVG: &[u8] = include_bytes!("../../assets/svg/game_sudoku.svg");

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

/// Bilingual metadata for a carved Memory Match nature totem (`0..15`),
/// showcased in the v0.5 Workshop Collection Book Totem Gallery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TotemMeta {
    pub id: usize,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub note_zh: &'static str,
    pub note_en: &'static str,
    pub unlock_difficulty: MemoryDifficulty,
}

impl TotemMeta {
    /// Return the localized totem display name for `lang` (zero tofu glyphs).
    pub fn localized_name(&self, lang: &Language) -> &'static str {
        match lang {
            Language::Chinese => self.name_zh,
            Language::English => self.name_en,
        }
    }

    /// Return the localized craft-workshop collector note for `lang` (zero tofu glyphs).
    pub fn localized_note(&self, lang: &Language) -> &'static str {
        match lang {
            Language::Chinese => self.note_zh,
            Language::English => self.note_en,
        }
    }
}

/// Canonical bilingual metadata for all 15 carved wood nature totems (`0..15`),
/// matching `MEMORY_TOTEM_SVGS` and `MEMORY_TOTEM_ACCENTS` index-for-index.
const TOTEM_META: [TotemMeta; 15] = [
    TotemMeta {
        id: 0,
        name_zh: "桦树叶",
        name_en: "Birch Leaf",
        note_zh: "阳春轻脉，白桦初雕的第一枚木印",
        note_en: "Spring veins carved into sunlit pale birch.",
        unlock_difficulty: MemoryDifficulty::Beginner,
    },
    TotemMeta {
        id: 1,
        name_zh: "橡果",
        name_en: "Acorn",
        note_zh: "林下秋实，细刻格子帽纹的暖棕果壳",
        note_en: "Autumn woodland seed with a cross-hatched cap.",
        unlock_difficulty: MemoryDifficulty::Beginner,
    },
    TotemMeta {
        id: 2,
        name_zh: "猫头鹰",
        name_en: "Wood Owl",
        note_zh: "守夜灵禽，沉静木纹里睁开的圆眸",
        note_en: "Quiet forest sentinel carved in deep grain.",
        unlock_difficulty: MemoryDifficulty::Beginner,
    },
    TotemMeta {
        id: 3,
        name_zh: "林间蘑菇",
        name_en: "Forest Mushroom",
        note_zh: "雨后红伞，苔径边跃出的工坊小物",
        note_en: "Terracotta cap blooming beside the mossy path.",
        unlock_difficulty: MemoryDifficulty::Beginner,
    },
    TotemMeta {
        id: 4,
        name_zh: "木帆船",
        name_en: "Cedar Sailboat",
        note_zh: "雪松轻舟，载着微风驶过案头溪流",
        note_en: "Carved cedar hull catching a gentle table breeze.",
        unlock_difficulty: MemoryDifficulty::Beginner,
    },
    TotemMeta {
        id: 5,
        name_zh: "青松",
        name_en: "Alpine Pine",
        note_zh: "常青松针，层叠出山谷清冽的木香",
        note_en: "Layered evergreens scented with mountain resin.",
        unlock_difficulty: MemoryDifficulty::Beginner,
    },
    TotemMeta {
        id: 6,
        name_zh: "弦月",
        name_en: "Crescent Moon",
        note_zh: "暮色弯钩，为夜读工坊点亮柔和微光",
        note_en: "A curved twilight arc watching the evening desk.",
        unlock_difficulty: MemoryDifficulty::Easy,
    },
    TotemMeta {
        id: 7,
        name_zh: "晨阳",
        name_en: "Morning Sun",
        note_zh: "琥珀暖芒，照亮清晨木屑飞舞的案台",
        note_en: "Amber rays warming fresh shavings at dawn.",
        unlock_difficulty: MemoryDifficulty::Easy,
    },
    TotemMeta {
        id: 8,
        name_zh: "山花",
        name_en: "Meadow Flower",
        note_zh: "暖瓣舒展，采自阳光草甸的木刻花徽",
        note_en: "Soft coral petals pressed into a wooden medallion.",
        unlock_difficulty: MemoryDifficulty::Medium,
    },
    TotemMeta {
        id: 9,
        name_zh: "彩蝶",
        name_en: "Woodland Butterfly",
        note_zh: "双翼对称，红木雕纹间掠过的轻盈身影",
        note_en: "Symmetrical rosewood wings poised in quiet flight.",
        unlock_difficulty: MemoryDifficulty::Medium,
    },
    TotemMeta {
        id: 10,
        name_zh: "蓝鲸",
        name_en: "Fjord Whale",
        note_zh: "深海巨旅，顺着木纹悠然游过峡湾",
        note_en: "Deep fjord traveler gliding along smooth wood grain.",
        unlock_difficulty: MemoryDifficulty::Medium,
    },
    TotemMeta {
        id: 11,
        name_zh: "木屋",
        name_en: "Craft Cottage",
        note_zh: "陶瓦尖顶，灯火常明的林间手作小屋",
        note_en: "A cozy timber workshop beneath warm clay eaves.",
        unlock_difficulty: MemoryDifficulty::Medium,
    },
    TotemMeta {
        id: 12,
        name_zh: "金星",
        name_en: "Stamp Star",
        note_zh: "工坊金印，献给敏锐记忆与专注之眼",
        note_en: "Gilded workshop seal earned by keen recall.",
        unlock_difficulty: MemoryDifficulty::Hard,
    },
    TotemMeta {
        id: 13,
        name_zh: "海贝",
        name_en: "Carved Shell",
        note_zh: "螺旋浅砂，凝结海岸潮汐的细腻棱纹",
        note_en: "Fluted birch-sand ridges echoing coastal tides.",
        unlock_difficulty: MemoryDifficulty::Hard,
    },
    TotemMeta {
        id: 14,
        name_zh: "飞羽",
        name_en: "Quill Feather",
        note_zh: "纤毫毕现，收官全套图腾的灵巧尾羽",
        note_en: "Fine olive-moss plume crowning the totem gallery.",
        unlock_difficulty: MemoryDifficulty::Hard,
    },
];

/// Return metadata for all 15 carved wood nature totems in canonical ID order (`0..15`).
pub fn all_totem_meta() -> &'static [TotemMeta] {
    &TOTEM_META
}

/// Look up metadata for a single carved totem by ID (`0..15`), returning `None` if out of range.
pub fn totem_meta(id: usize) -> Option<&'static TotemMeta> {
    TOTEM_META.get(id)
}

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
        GameKind::Sudoku => GAME_SUDOKU_SVG,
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

    fn is_safe_crisp_char(ch: char) -> bool {
        if ch.is_ascii() {
            return true;
        }
        if matches!(ch, '\u{00B7}' | '\u{00D7}' | '\u{2014}' | '\u{2605}') {
            return true;
        }
        let cp = ch as u32;
        (0x3000..=0x303F).contains(&cp) || (0x4E00..=0x9FFF).contains(&cp) || (0xFF00..=0xFFEF).contains(&cp)
    }

    #[test]
    fn sudoku_emblem_is_distinct_from_tiling_and_valid_xml() {
        let sudoku = game_emblem_bytes(GameKind::Sudoku);
        let tiling = game_emblem_bytes(GameKind::Tiling);
        assert_valid_svg_bytes("emblem::Sudoku", sudoku);
        let xml = std::str::from_utf8(sudoku).expect("sudoku SVG must be UTF-8");
        assert!(xml.contains("</svg>"), "sudoku SVG must have closing </svg> tag");
        assert_ne!(
            sudoku, tiling,
            "GameKind::Sudoku must use bespoke game_sudoku.svg, not GAME_TILING_SVG"
        );
        assert_ne!(sudoku, game_emblem_bytes(GameKind::Memory));
        assert_ne!(sudoku, game_emblem_bytes(GameKind::Sokoban));
    }

    #[test]
    fn all_15_totem_meta_entries_match_ids_difficulties_and_zero_tofu() {
        use std::collections::HashSet;

        let metas = all_totem_meta();
        assert_eq!(metas.len(), 15);
        assert_eq!(metas.len(), MEMORY_TOTEM_SVGS.len());

        let mut zh_names = HashSet::new();
        let mut en_names = HashSet::new();

        for (idx, meta) in metas.iter().enumerate() {
            assert_eq!(meta.id, idx, "TotemMeta id must match index {idx}");
            assert_eq!(totem_meta(idx), Some(meta));

            let expected_diff = match idx {
                0..=5 => MemoryDifficulty::Beginner,
                6..=7 => MemoryDifficulty::Easy,
                8..=11 => MemoryDifficulty::Medium,
                12..=14 => MemoryDifficulty::Hard,
                _ => unreachable!(),
            };
            assert_eq!(
                meta.unlock_difficulty, expected_diff,
                "totem {idx} unlock_difficulty mismatch"
            );

            assert_eq!(meta.localized_name(&Language::Chinese), meta.name_zh);
            assert_eq!(meta.localized_name(&Language::English), meta.name_en);
            assert_eq!(meta.localized_note(&Language::Chinese), meta.note_zh);
            assert_eq!(meta.localized_note(&Language::English), meta.note_en);

            for (field, text) in [
                ("name_zh", meta.name_zh),
                ("name_en", meta.name_en),
                ("note_zh", meta.note_zh),
                ("note_en", meta.note_en),
            ] {
                assert!(!text.trim().is_empty(), "totem {idx} {field} must be non-empty");
                for ch in text.chars() {
                    assert!(
                        is_safe_crisp_char(ch),
                        "totem {idx} {field} contains tofu-risk char '{ch}' (U+{:04X})",
                        ch as u32
                    );
                }
            }

            assert!(zh_names.insert(meta.name_zh), "duplicate name_zh: {}", meta.name_zh);
            assert!(en_names.insert(meta.name_en), "duplicate name_en: {}", meta.name_en);
        }

        assert_eq!(totem_meta(15), None);
    }

    #[test]
    fn asset_manifest_consistency_covers_all_svgs_audio_and_web_staging() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let svg_src = include_str!("svg_assets.rs");
        let sound_src = include_str!("../sound.rs");
        let web_build_script = include_str!("../../scripts/build-web-demo.sh");
        let web_app_js = include_str!("../../web/app.js");

        // 1. Every SVG under assets/svg/ must be embedded in svg_assets.rs (no orphan/forgotten art).
        let svg_dir = root.join("assets").join("svg");
        let mut svg_files: Vec<String> = std::fs::read_dir(&svg_dir)
            .expect("assets/svg directory must exist")
            .filter_map(|e| e.ok())
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|name| name.ends_with(".svg"))
            .collect();
        svg_files.sort();
        assert_eq!(svg_files.len(), 31, "expected 31 bespoke workshop SVGs in assets/svg/");
        for file in &svg_files {
            assert!(
                svg_src.contains(&format!("assets/svg/{file}")),
                "assets/svg/{file} is missing from src/ui/svg_assets.rs include_bytes! manifest"
            );
        }

        // 2. Every WAV under assets/audio/ must be embedded in src/sound.rs.
        let audio_dir = root.join("assets").join("audio");
        let mut wav_files: Vec<String> = std::fs::read_dir(&audio_dir)
            .expect("assets/audio directory must exist")
            .filter_map(|e| e.ok())
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|name| name.ends_with(".wav"))
            .collect();
        wav_files.sort();
        assert_eq!(wav_files.len(), 7, "expected 7 wooden Foley WAVs in assets/audio/");
        for file in &wav_files {
            assert!(
                sound_src.contains(&format!("assets/audio/{file}")),
                "assets/audio/{file} is missing from src/sound.rs include_bytes! manifest"
            );
        }

        // 3. Web build script stages every SVG + WAV + PWA manifest/SW/icons, web/sw.js precaches all of them,
        // and all web/app.js totem files exist.
        let web_sw = include_str!("../../web/sw.js");
        let web_manifest = include_str!("../../web/manifest.webmanifest");
        assert!(web_build_script.contains("cp assets/svg/*.svg"));
        assert!(web_build_script.contains("cp assets/audio/*.wav"));
        assert!(web_build_script.contains("cp assets/icon.svg"));
        assert!(web_build_script.contains("cp web/manifest.webmanifest"));
        assert!(web_build_script.contains("cp web/sw.js"));
        assert!(web_build_script.contains("cp assets/icons/pwa/icon-192.png"));
        assert!(web_build_script.contains("cp assets/icons/pwa/icon-512.png"));

        for file in &svg_files {
            assert!(
                web_sw.contains(&format!("./svg/{file}")),
                "web/sw.js PRECACHE_URLS missing ./svg/{file}"
            );
        }
        for file in &wav_files {
            assert!(
                web_sw.contains(&format!("./audio/{file}")),
                "web/sw.js PRECACHE_URLS missing ./audio/{file}"
            );
        }
        for core in [
            "./index.html",
            "./style.css",
            "./app.js",
            "./logic_wood_wasm.wasm",
            "./manifest.webmanifest",
            "./svg/icon.svg",
            "./icons/icon-192.png",
            "./icons/icon-512.png",
        ] {
            assert!(web_sw.contains(core), "web/sw.js PRECACHE_URLS missing {core}");
        }
        let manifest_val: serde_json::Value =
            serde_json::from_str(web_manifest).expect("web/manifest.webmanifest must be valid JSON");
        assert_eq!(manifest_val["display"], "standalone");
        assert_eq!(manifest_val["start_url"], "./");
        assert!(
            root.join("assets/icons/pwa/icon-192.png").is_file()
                && root.join("assets/icons/pwa/icon-512.png").is_file(),
            "PWA 192px and 512px PNG icons must exist under assets/icons/pwa/"
        );

        for file in svg_files.iter().filter(|f| f.starts_with("totem_")) {
            assert!(
                web_app_js.contains(file),
                "totem SVG {file} must be referenced in web/app.js TOTEMS list"
            );
        }
    }

    // Regression: English README previously embedded Chinese screenshots, web/index.html
    // squashed the wide 1200x360 logo.svg into a 32x32 square, assets/logo.svg omitted
    // Sudoku, and docs/user-guide.md drifted back at v0.2.0.
    #[test]
    fn bilingual_readme_screenshots_logo_and_user_guide_stay_in_sync() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let readme_en = include_str!("../../README.md");
        let readme_zh = include_str!("../../README.zh-CN.md");
        let logo_svg = include_str!("../../assets/logo.svg");
        let web_html = include_str!("../../web/index.html");
        let user_guide = include_str!("../../docs/user-guide.md");

        fn extract_screenshot_paths(md: &str) -> Vec<String> {
            let mut out = Vec::new();
            let mut rest = md;
            while let Some(pos) = rest.find("assets/screenshots/") {
                let tail = &rest[pos..];
                let end = tail.find(')').unwrap_or(tail.len());
                out.push(tail[..end].to_string());
                rest = &tail[end..];
            }
            out
        }

        let en_shots = extract_screenshot_paths(readme_en);
        let zh_shots = extract_screenshot_paths(readme_zh);
        assert_eq!(en_shots.len(), 8, "README.md must link all 8 English screenshots");
        assert_eq!(zh_shots.len(), 8, "README.zh-CN.md must link all 8 Chinese screenshots");

        for rel in &en_shots {
            assert!(
                rel.starts_with("assets/screenshots/en/"),
                "English README.md must only link English screenshots under assets/screenshots/en/, found: {rel}"
            );
            let meta = std::fs::metadata(root.join(rel)).unwrap_or_else(|e| panic!("missing {rel}: {e}"));
            assert!(meta.len() > 10_000, "{rel} looks empty or corrupt ({} B)", meta.len());
        }
        for rel in &zh_shots {
            assert!(
                !rel.starts_with("assets/screenshots/en/"),
                "Chinese README.zh-CN.md must link Chinese screenshots, not EN: {rel}"
            );
            let meta = std::fs::metadata(root.join(rel)).unwrap_or_else(|e| panic!("missing {rel}: {e}"));
            assert!(meta.len() > 10_000, "{rel} looks empty or corrupt ({} B)", meta.len());
        }

        let en_names: Vec<&str> = en_shots.iter().filter_map(|s| s.rsplit('/').next()).collect();
        let zh_names: Vec<&str> = zh_shots.iter().filter_map(|s| s.rsplit('/').next()).collect();
        assert_eq!(
            en_names, zh_names,
            "ZH and EN READMEs must showcase matching screens in the same order"
        );

        // Online demo links pass explicit language query parameters.
        assert!(readme_en.contains("logic-wood-puzzle/?lang=en"));
        assert!(readme_zh.contains("logic-wood-puzzle/?lang=zh"));

        // Brand banner lists all 4 shipped games, and Web shell uses square icon.svg (never wide logo.svg).
        for game in ["Tiling", "Memory", "Sokoban", "Sudoku"] {
            assert!(logo_svg.contains(game), "assets/logo.svg subtitle missing '{game}'");
        }
        assert!(
            web_html.contains("svg/icon.svg"),
            "web/index.html must use square svg/icon.svg"
        );
        assert!(
            !web_html.contains("svg/logo.svg"),
            "web/index.html must not squash wide 1200x360 svg/logo.svg into 32x32 icon slots"
        );

        // Player guide stays aligned with all 4 games and v1.1 controls (no retired v0.2 markers).
        for required in ["逻辑木拼", "木块拼图", "记忆翻牌", "推箱仓库", "木刻数独", "Shift+R"] {
            assert!(user_guide.contains(required), "docs/user-guide.md missing '{required}'");
        }
        for retired in [
            "v0.2.0",
            "敬请期待",
            "Coming Soon",
            "5 步教程",
            "暗木工坊",
            "逻辑木工坊",
        ] {
            assert!(
                !user_guide.contains(retired),
                "docs/user-guide.md still contains retired legacy marker '{retired}'"
            );
        }
    }
}
