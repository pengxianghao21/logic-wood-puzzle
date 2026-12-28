// Visual token system and custom iced widget styles for v0.4 "Sunlit Craft Workshop".
//
// Single source of truth for all four craft desktop materials (`SunlitBirch`,
// `WarmWalnut`, `SageFelt`, `HoneyCedar`) plus legacy `ThemeMode` (`Sunlit`/`Walnut`)
// wrappers, custom iced button and container style builders (ensuring zero default
// iced electric-blue controls), and Co-Play player turn accents.

#![allow(dead_code)] // Exported for Wave 2B (`ui-screens-ux-v04`) screens and Wave 2A canvas rendering.

use iced::widget::{button, container, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

use crate::games::tiling::block::BlockType;
use crate::meta::{DesktopMaterial, ThemeMode};

/// Complete semantic color palette for a workshop desktop material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemePalette {
    pub tabletop_bg: Color,
    pub tabletop_seam: Color,
    pub board_frame: Color,
    pub board_frame_edge: Color,
    pub board_recess: Color,
    pub cell_slot: Color,
    pub card_surface: Color,
    pub card_border: Color,
    pub ink_primary: Color,
    pub ink_secondary: Color,
    pub ink_on_accent: Color,
    pub btn_primary_bg: Color,
    pub btn_secondary_bg: Color,
    pub accent_gold: Color,
    pub accent_sage: Color,
    pub accent_alert: Color,
    pub btn_disabled_bg: Color,
    pub btn_disabled_ink: Color,
    pub overlay_scrim: Color,
}

/// Visual state of a carved wooden Memory Match card widget.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MemoryCardVisual {
    FaceDown,
    FaceUp(Color),
    Matched,
    /// Co-Play claimed pair (`true` = Player 1 warm caramel border/wash,
    /// `false` = Player 2 moss sage border/wash).
    MatchedByPlayer(bool),
    PeekGold,
    HintGlow,
    Mismatch,
}

const fn rgb_hex(hex: u32) -> Color {
    let r = ((hex >> 16) & 0xFF) as f32 / 255.0;
    let g = ((hex >> 8) & 0xFF) as f32 / 255.0;
    let b = (hex & 0xFF) as f32 / 255.0;
    Color::from_rgb(r, g, b)
}

const fn rgba_u8(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

/// Sunlit Craft Workshop daytime palette (`DesktopMaterial::SunlitBirch` / `ThemeMode::Sunlit`, default).
pub const SUNLIT_PALETTE: ThemePalette = ThemePalette {
    tabletop_bg: rgb_hex(0xF6EFE2),
    tabletop_seam: rgb_hex(0xE7DAC5),
    board_frame: rgb_hex(0xD7B489),
    board_frame_edge: rgb_hex(0xB58E61),
    board_recess: rgb_hex(0xE8D8BE),
    cell_slot: rgb_hex(0xDEC9A8),
    card_surface: rgb_hex(0xFFFDF8),
    card_border: rgb_hex(0xD8C3A5),
    ink_primary: rgb_hex(0x3A2718),
    ink_secondary: rgb_hex(0x6E543D),
    ink_on_accent: rgb_hex(0xFFFDF9),
    btn_primary_bg: rgb_hex(0xB86B3B),
    btn_secondary_bg: rgb_hex(0xEFE3CE),
    accent_gold: rgb_hex(0xC78A22),
    accent_sage: rgb_hex(0x5F8564),
    accent_alert: rgb_hex(0xC0533C),
    btn_disabled_bg: rgb_hex(0xE6DCCB),
    btn_disabled_ink: rgb_hex(0xA69480),
    overlay_scrim: rgba_u8(43, 30, 20, 0.42),
};

/// Warm Walnut evening palette (`DesktopMaterial::WarmWalnut` / `ThemeMode::Walnut`).
pub const WALNUT_PALETTE: ThemePalette = ThemePalette {
    tabletop_bg: rgb_hex(0x231A14),
    tabletop_seam: rgb_hex(0x2E221A),
    board_frame: rgb_hex(0x523724),
    board_frame_edge: rgb_hex(0x3B2618),
    board_recess: rgb_hex(0x2E2118),
    cell_slot: rgb_hex(0x392A1F),
    card_surface: rgb_hex(0x33251C),
    card_border: rgb_hex(0x634835),
    ink_primary: rgb_hex(0xF5EBD9),
    ink_secondary: rgb_hex(0xC8B39A),
    ink_on_accent: rgb_hex(0x24180F),
    btn_primary_bg: rgb_hex(0xC98A4B),
    btn_secondary_bg: rgb_hex(0x433124),
    accent_gold: rgb_hex(0xE5B54D),
    accent_sage: rgb_hex(0x7BA87E),
    accent_alert: rgb_hex(0xDE6F56),
    btn_disabled_bg: rgb_hex(0x2D221A),
    btn_disabled_ink: rgb_hex(0x6D5B4C),
    overlay_scrim: rgba_u8(14, 9, 6, 0.65),
};

/// Botanical sage-linen felt craft tabletop (`DesktopMaterial::SageFelt`, 6-stamp milestone).
pub const SAGE_FELT_PALETTE: ThemePalette = ThemePalette {
    tabletop_bg: rgb_hex(0xE6EDE4),
    tabletop_seam: rgb_hex(0xD2DFCF),
    board_frame: rgb_hex(0xD2B48C),
    board_frame_edge: rgb_hex(0xA9865A),
    board_recess: rgb_hex(0xD7E3D4),
    cell_slot: rgb_hex(0xC9D7C5),
    card_surface: rgb_hex(0xFBFDF9),
    card_border: rgb_hex(0xB8CAB5),
    ink_primary: rgb_hex(0x243327),
    ink_secondary: rgb_hex(0x485E4C),
    ink_on_accent: rgb_hex(0xFFFDF9),
    btn_primary_bg: rgb_hex(0xA85E33),
    btn_secondary_bg: rgb_hex(0xDCE6DA),
    accent_gold: rgb_hex(0xB0791A),
    accent_sage: rgb_hex(0x44724E),
    accent_alert: rgb_hex(0xB84D37),
    btn_disabled_bg: rgb_hex(0xD5DFD3),
    btn_disabled_ink: rgb_hex(0x7D8E7E),
    overlay_scrim: rgba_u8(24, 38, 28, 0.44),
};

/// Warm glowing honey-cedar craft table (`DesktopMaterial::HoneyCedar`, 12-stamp milestone).
pub const HONEY_CEDAR_PALETTE: ThemePalette = ThemePalette {
    tabletop_bg: rgb_hex(0xF4E4C8),
    tabletop_seam: rgb_hex(0xE2C89E),
    board_frame: rgb_hex(0xC89052),
    board_frame_edge: rgb_hex(0x9A652E),
    board_recess: rgb_hex(0xE9D2AD),
    cell_slot: rgb_hex(0xDDBF91),
    card_surface: rgb_hex(0xFFFBF2),
    card_border: rgb_hex(0xD3B282),
    ink_primary: rgb_hex(0x3A2210),
    ink_secondary: rgb_hex(0x684528),
    ink_on_accent: rgb_hex(0xFFFDF9),
    btn_primary_bg: rgb_hex(0xA55327),
    btn_secondary_bg: rgb_hex(0xECD7B5),
    accent_gold: rgb_hex(0xB57515),
    accent_sage: rgb_hex(0x4E7652),
    accent_alert: rgb_hex(0xB44832),
    btn_disabled_bg: rgb_hex(0xE6D2B2),
    btn_disabled_ink: rgb_hex(0x8E7459),
    overlay_scrim: rgba_u8(46, 26, 12, 0.44),
};

/// 11 matte Morandi water-based wood stain colors for the 11 Tiling `BlockType` variants.
pub const MORANDI_WOOD_STAINS: [Color; 11] = [
    rgb_hex(0xC96E52), // A: Terracotta
    rgb_hex(0xB87D4B), // B: Warm Caramel
    rgb_hex(0xD9A44E), // C: Honey Ochre
    rgb_hex(0x6E9472), // D: Moss Sage
    rgb_hex(0x63849A), // E: Dusty Slate-Teal
    rgb_hex(0x6F789B), // F: Dusty Periwinkle
    rgb_hex(0x94728D), // G: Muted Amethyst
    rgb_hex(0xD48A78), // H: Dusty Coral-Rose
    rgb_hex(0x8D9A5E), // I: Muted Olive Wood
    rgb_hex(0xB5656D), // J: Muted Rosewood
    rgb_hex(0xC9B08A), // Filler: Warm Birch Parchment
];

/// Return the matte Morandi wood stain color for a tiling `BlockType`.
pub const fn morandi_block_color(block_type: BlockType) -> Color {
    match block_type {
        BlockType::A => MORANDI_WOOD_STAINS[0],
        BlockType::B => MORANDI_WOOD_STAINS[1],
        BlockType::C => MORANDI_WOOD_STAINS[2],
        BlockType::D => MORANDI_WOOD_STAINS[3],
        BlockType::E => MORANDI_WOOD_STAINS[4],
        BlockType::F => MORANDI_WOOD_STAINS[5],
        BlockType::G => MORANDI_WOOD_STAINS[6],
        BlockType::H => MORANDI_WOOD_STAINS[7],
        BlockType::I => MORANDI_WOOD_STAINS[8],
        BlockType::J => MORANDI_WOOD_STAINS[9],
        BlockType::Filler => MORANDI_WOOD_STAINS[10],
    }
}

/// Map a legacy `ThemeMode` to its canonical `DesktopMaterial`.
pub const fn material_for_theme_mode(mode: ThemeMode) -> DesktopMaterial {
    match mode {
        ThemeMode::Sunlit => DesktopMaterial::SunlitBirch,
        ThemeMode::Walnut => DesktopMaterial::WarmWalnut,
    }
}

/// Return the active semantic palette for a craft `DesktopMaterial`.
pub const fn palette_for_material(mat: DesktopMaterial) -> ThemePalette {
    match mat {
        DesktopMaterial::SunlitBirch => SUNLIT_PALETTE,
        DesktopMaterial::WarmWalnut => WALNUT_PALETTE,
        DesktopMaterial::SageFelt => SAGE_FELT_PALETTE,
        DesktopMaterial::HoneyCedar => HONEY_CEDAR_PALETTE,
    }
}

/// Return the active semantic palette for legacy `ThemeMode`.
pub const fn palette(mode: ThemeMode) -> ThemePalette {
    palette_for_material(material_for_theme_mode(mode))
}

/// Return three representative swatch colors `(tabletop_bg, board_frame, btn_primary_bg)`
/// for displaying a material preview chip in the Desktop Material switcher.
pub const fn material_swatch_colors(mat: DesktopMaterial) -> (Color, Color, Color) {
    let p = palette_for_material(mat);
    (p.tabletop_bg, p.board_frame, p.btn_primary_bg)
}

/// Build a custom `iced::Theme` matched to `mat` so even fallback widgets never show electric blue.
pub fn iced_theme_for_material(mat: DesktopMaterial) -> Theme {
    let p = palette_for_material(mat);
    let name = match mat {
        DesktopMaterial::SunlitBirch => "Sunlit Craft Workshop".to_string(),
        DesktopMaterial::WarmWalnut => "Warm Walnut Workshop".to_string(),
        DesktopMaterial::SageFelt => "Sage Felt Workshop".to_string(),
        DesktopMaterial::HoneyCedar => "Honey Cedar Workshop".to_string(),
    };
    Theme::custom(
        name,
        iced::theme::Palette {
            background: p.tabletop_bg,
            text: p.ink_primary,
            primary: p.btn_primary_bg,
            success: p.accent_sage,
            danger: p.accent_alert,
        },
    )
}

/// Build a custom `iced::Theme` matched to legacy `ThemeMode`.
pub fn iced_theme(mode: ThemeMode) -> Theme {
    iced_theme_for_material(material_for_theme_mode(mode))
}

/// Linearly blend two RGB colors by `t` in `[0.0, 1.0]`, preserving `a.a`.
pub fn blend_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::from_rgba(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a)
}

/// Shift color brightness upward by `amount` (`0.0..=1.0`) toward warm white.
pub fn lighten(c: Color, amount: f32) -> Color {
    blend_color(c, Color::from_rgb(1.0, 0.985, 0.96), amount)
}

/// Shift color brightness downward by `amount` (`0.0..=1.0`) toward deep espresso.
pub fn darken(c: Color, amount: f32) -> Color {
    blend_color(c, Color::from_rgb(0.09, 0.055, 0.03), amount)
}

/// Return a color with replaced alpha channel.
pub const fn with_alpha(c: Color, a: f32) -> Color {
    Color::from_rgba(c.r, c.g, c.b, a)
}

/// Soft shadow tint calibrated to the active craft `DesktopMaterial`.
pub fn shadow_tint_for_material(mat: DesktopMaterial, alpha: f32) -> Color {
    match mat {
        DesktopMaterial::SunlitBirch => rgba_u8(58, 39, 24, alpha),
        DesktopMaterial::WarmWalnut => rgba_u8(14, 9, 6, alpha),
        DesktopMaterial::SageFelt => rgba_u8(24, 38, 28, alpha),
        DesktopMaterial::HoneyCedar => rgba_u8(46, 26, 12, alpha),
    }
}

/// Soft shadow tint calibrated to legacy `ThemeMode`.
pub fn shadow_tint(mode: ThemeMode, alpha: f32) -> Color {
    shadow_tint_for_material(material_for_theme_mode(mode), alpha)
}

/// WCAG 2.1 relative luminance for an sRGB `Color`.
pub fn relative_luminance(c: Color) -> f32 {
    fn lin(ch: f32) -> f32 {
        if ch <= 0.04045 {
            ch / 12.92
        } else {
            ((ch + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

/// WCAG 2.1 contrast ratio between two opaque colors (`1.0..=21.0`).
pub fn contrast_ratio(a: Color, b: Color) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Co-Play accent tint for Player 1 (warm caramel) vs Player 2 (moss sage).
const fn coplay_player_accent(mat: DesktopMaterial, is_player_one: bool) -> Color {
    let p = palette_for_material(mat);
    if is_player_one {
        p.btn_primary_bg
    } else {
        p.accent_sage
    }
}

// === Custom Button Style Builders (Zero Default Iced Blue) ===

/// Primary craft CTA button parameterized by `DesktopMaterial`.
pub fn primary_button_mat(mat: DesktopMaterial) -> impl Fn(&Theme, button::Status) -> button::Style {
    let p = palette_for_material(mat);
    move |_theme, status| match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(p.btn_primary_bg)),
            text_color: p.ink_on_accent,
            border: Border {
                color: darken(p.btn_primary_bg, 0.16),
                width: 1.2,
                radius: 11.0.into(),
            },
            shadow: Shadow {
                color: shadow_tint_for_material(mat, 0.22),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 6.0,
            },
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(lighten(p.btn_primary_bg, 0.10))),
            text_color: p.ink_on_accent,
            border: Border {
                color: darken(p.btn_primary_bg, 0.10),
                width: 1.2,
                radius: 11.0.into(),
            },
            shadow: Shadow {
                color: shadow_tint_for_material(mat, 0.28),
                offset: Vector::new(0.0, 3.0),
                blur_radius: 9.0,
            },
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(darken(p.btn_primary_bg, 0.12))),
            text_color: p.ink_on_accent,
            border: Border {
                color: darken(p.btn_primary_bg, 0.24),
                width: 1.2,
                radius: 11.0.into(),
            },
            shadow: Shadow {
                color: shadow_tint_for_material(mat, 0.16),
                offset: Vector::new(0.0, 1.0),
                blur_radius: 2.0,
            },
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(p.btn_disabled_bg)),
            text_color: p.btn_disabled_ink,
            border: Border {
                color: with_alpha(p.card_border, 0.55),
                width: 1.0,
                radius: 11.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

/// Primary craft CTA button (Terracotta in Sunlit, Caramel Wood in Walnut).
pub fn primary_button(mode: ThemeMode) -> impl Fn(&Theme, button::Status) -> button::Style {
    primary_button_mat(material_for_theme_mode(mode))
}

/// Secondary wooden-card action button parameterized by `DesktopMaterial`.
pub fn secondary_button_mat(mat: DesktopMaterial) -> impl Fn(&Theme, button::Status) -> button::Style {
    let p = palette_for_material(mat);
    let hover_bg = if mat.is_dark() {
        lighten(p.btn_secondary_bg, 0.08)
    } else {
        blend_color(p.btn_secondary_bg, p.card_surface, 0.55)
    };
    move |_theme, status| match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(p.btn_secondary_bg)),
            text_color: p.ink_primary,
            border: Border {
                color: p.card_border,
                width: 1.5,
                radius: 10.0.into(),
            },
            shadow: Shadow {
                color: shadow_tint_for_material(mat, 0.12),
                offset: Vector::new(0.0, 1.5),
                blur_radius: 4.0,
            },
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(hover_bg)),
            text_color: p.ink_primary,
            border: Border {
                color: p.board_frame_edge,
                width: 1.5,
                radius: 10.0.into(),
            },
            shadow: Shadow {
                color: shadow_tint_for_material(mat, 0.18),
                offset: Vector::new(0.0, 2.5),
                blur_radius: 6.0,
            },
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(p.board_recess)),
            text_color: p.ink_primary,
            border: Border {
                color: p.board_frame_edge,
                width: 1.5,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(p.btn_disabled_bg)),
            text_color: p.btn_disabled_ink,
            border: Border {
                color: with_alpha(p.card_border, 0.45),
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

/// Secondary wooden-card action button (warm parchment/walnut fill + carved border).
pub fn secondary_button(mode: ThemeMode) -> impl Fn(&Theme, button::Status) -> button::Style {
    secondary_button_mat(material_for_theme_mode(mode))
}

/// Subtle toolbar / icon ghost button parameterized by `DesktopMaterial`.
pub fn ghost_button_mat(mat: DesktopMaterial) -> impl Fn(&Theme, button::Status) -> button::Style {
    let p = palette_for_material(mat);
    move |_theme, status| match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(Color::TRANSPARENT)),
            text_color: p.ink_primary,
            border: Border {
                color: Color::TRANSPARENT,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(with_alpha(p.board_recess, 0.90))),
            text_color: p.ink_primary,
            border: Border {
                color: p.card_border,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(p.cell_slot)),
            text_color: p.ink_primary,
            border: Border {
                color: p.board_frame_edge,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(Color::TRANSPARENT)),
            text_color: p.btn_disabled_ink,
            border: Border {
                color: Color::TRANSPARENT,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

/// Subtle toolbar / icon ghost button with tactile wood recess on hover/press.
pub fn ghost_button(mode: ThemeMode) -> impl Fn(&Theme, button::Status) -> button::Style {
    ghost_button_mat(material_for_theme_mode(mode))
}

/// Interactive wooden box card button parameterized by `DesktopMaterial`.
pub fn card_button_mat(mat: DesktopMaterial) -> impl Fn(&Theme, button::Status) -> button::Style {
    let p = palette_for_material(mat);
    let hover_bg = if mat.is_dark() {
        lighten(p.card_surface, 0.07)
    } else {
        blend_color(p.card_surface, p.accent_gold, 0.06)
    };
    let pressed_bg = if mat.is_dark() {
        p.board_recess
    } else {
        p.btn_secondary_bg
    };
    move |_theme, status| match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(p.card_surface)),
            text_color: p.ink_primary,
            border: Border {
                color: p.card_border,
                width: 1.5,
                radius: 14.0.into(),
            },
            shadow: Shadow {
                color: shadow_tint_for_material(mat, 0.16),
                offset: Vector::new(0.0, 3.0),
                blur_radius: 10.0,
            },
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(hover_bg)),
            text_color: p.ink_primary,
            border: Border {
                color: p.accent_gold,
                width: 2.0,
                radius: 14.0.into(),
            },
            shadow: Shadow {
                color: shadow_tint_for_material(mat, 0.24),
                offset: Vector::new(0.0, 5.0),
                blur_radius: 14.0,
            },
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(pressed_bg)),
            text_color: p.ink_primary,
            border: Border {
                color: p.btn_primary_bg,
                width: 2.0,
                radius: 14.0.into(),
            },
            shadow: Shadow {
                color: shadow_tint_for_material(mat, 0.12),
                offset: Vector::new(0.0, 1.0),
                blur_radius: 3.0,
            },
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(p.btn_disabled_bg)),
            text_color: p.btn_disabled_ink,
            border: Border {
                color: with_alpha(p.card_border, 0.45),
                width: 1.2,
                radius: 14.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

/// Interactive wooden box card button (Home game boxes, level cards, resume strip).
pub fn card_button(mode: ThemeMode) -> impl Fn(&Theme, button::Status) -> button::Style {
    card_button_mat(material_for_theme_mode(mode))
}

/// Active toggle/selector pill parameterized by `DesktopMaterial`.
pub fn active_pill_button_mat(mat: DesktopMaterial) -> impl Fn(&Theme, button::Status) -> button::Style {
    let p = palette_for_material(mat);
    let active_bg = blend_color(p.card_surface, p.accent_gold, 0.22);
    let hover_bg = blend_color(p.card_surface, p.accent_gold, 0.30);
    let pressed_bg = blend_color(p.card_surface, p.accent_gold, 0.38);
    move |_theme, status| match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(active_bg)),
            text_color: p.ink_primary,
            border: Border {
                color: p.accent_gold,
                width: 1.8,
                radius: 18.0.into(),
            },
            shadow: Shadow {
                color: shadow_tint_for_material(mat, 0.14),
                offset: Vector::new(0.0, 1.5),
                blur_radius: 4.0,
            },
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(hover_bg)),
            text_color: p.ink_primary,
            border: Border {
                color: lighten(p.accent_gold, 0.10),
                width: 1.8,
                radius: 18.0.into(),
            },
            shadow: Shadow {
                color: shadow_tint_for_material(mat, 0.18),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 6.0,
            },
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(pressed_bg)),
            text_color: p.ink_primary,
            border: Border {
                color: p.btn_primary_bg,
                width: 1.8,
                radius: 18.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(p.btn_disabled_bg)),
            text_color: p.btn_disabled_ink,
            border: Border {
                color: with_alpha(p.card_border, 0.5),
                width: 1.2,
                radius: 18.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

/// Active toggle/selector pill (selected Tier, active theme chip, selected filter).
pub fn active_pill_button(mode: ThemeMode) -> impl Fn(&Theme, button::Status) -> button::Style {
    active_pill_button_mat(material_for_theme_mode(mode))
}

/// Alert / danger craft button parameterized by `DesktopMaterial`.
pub fn alert_button_mat(mat: DesktopMaterial) -> impl Fn(&Theme, button::Status) -> button::Style {
    let p = palette_for_material(mat);
    let soft_bg = blend_color(p.card_surface, p.accent_alert, 0.12);
    let hover_bg = blend_color(p.card_surface, p.accent_alert, 0.22);
    move |_theme, status| match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(soft_bg)),
            text_color: p.accent_alert,
            border: Border {
                color: p.accent_alert,
                width: 1.5,
                radius: 10.0.into(),
            },
            shadow: Shadow {
                color: shadow_tint_for_material(mat, 0.12),
                offset: Vector::new(0.0, 1.5),
                blur_radius: 4.0,
            },
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(hover_bg)),
            text_color: p.accent_alert,
            border: Border {
                color: lighten(p.accent_alert, 0.08),
                width: 1.6,
                radius: 10.0.into(),
            },
            shadow: Shadow {
                color: shadow_tint_for_material(mat, 0.18),
                offset: Vector::new(0.0, 2.5),
                blur_radius: 6.0,
            },
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(p.accent_alert)),
            text_color: p.ink_on_accent,
            border: Border {
                color: darken(p.accent_alert, 0.15),
                width: 1.6,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(p.btn_disabled_bg)),
            text_color: p.btn_disabled_ink,
            border: Border {
                color: with_alpha(p.card_border, 0.45),
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

/// Alert / danger craft button (Deadlock undo CTA, reset emphasis) without harsh neon red.
pub fn alert_button(mode: ThemeMode) -> impl Fn(&Theme, button::Status) -> button::Style {
    alert_button_mat(material_for_theme_mode(mode))
}

/// Carved wooden Memory Match tile button style parameterized by `DesktopMaterial`.
pub fn memory_card_button_mat(
    mat: DesktopMaterial,
    state: MemoryCardVisual,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let p = palette_for_material(mat);
    move |_theme, status| match state {
        MemoryCardVisual::FaceDown => {
            let base_bg = p.board_frame;
            match status {
                button::Status::Active => button::Style {
                    background: Some(Background::Color(base_bg)),
                    text_color: p.ink_primary,
                    border: Border {
                        color: p.board_frame_edge,
                        width: 2.0,
                        radius: 12.0.into(),
                    },
                    shadow: Shadow {
                        color: shadow_tint_for_material(mat, 0.22),
                        offset: Vector::new(0.0, 3.0),
                        blur_radius: 7.0,
                    },
                },
                button::Status::Hovered => button::Style {
                    background: Some(Background::Color(lighten(base_bg, 0.09))),
                    text_color: p.ink_primary,
                    border: Border {
                        color: p.accent_gold,
                        width: 2.2,
                        radius: 12.0.into(),
                    },
                    shadow: Shadow {
                        color: shadow_tint_for_material(mat, 0.28),
                        offset: Vector::new(0.0, 4.5),
                        blur_radius: 10.0,
                    },
                },
                button::Status::Pressed => button::Style {
                    background: Some(Background::Color(darken(base_bg, 0.08))),
                    text_color: p.ink_primary,
                    border: Border {
                        color: p.board_frame_edge,
                        width: 2.0,
                        radius: 12.0.into(),
                    },
                    shadow: Shadow {
                        color: shadow_tint_for_material(mat, 0.14),
                        offset: Vector::new(0.0, 1.0),
                        blur_radius: 2.0,
                    },
                },
                button::Status::Disabled => button::Style {
                    background: Some(Background::Color(with_alpha(base_bg, 0.72))),
                    text_color: p.btn_disabled_ink,
                    border: Border {
                        color: with_alpha(p.board_frame_edge, 0.65),
                        width: 1.5,
                        radius: 12.0.into(),
                    },
                    shadow: Shadow::default(),
                },
            }
        }
        MemoryCardVisual::FaceUp(tint) => {
            let face_bg = blend_color(p.card_surface, tint, 0.10);
            let border_col = blend_color(p.card_border, tint, 0.55);
            let hovered_bg = blend_color(p.card_surface, tint, 0.15);
            match status {
                button::Status::Hovered => button::Style {
                    background: Some(Background::Color(hovered_bg)),
                    text_color: p.ink_primary,
                    border: Border {
                        color: tint,
                        width: 2.2,
                        radius: 12.0.into(),
                    },
                    shadow: Shadow {
                        color: shadow_tint_for_material(mat, 0.18),
                        offset: Vector::new(0.0, 2.5),
                        blur_radius: 7.0,
                    },
                },
                _ => button::Style {
                    background: Some(Background::Color(face_bg)),
                    text_color: p.ink_primary,
                    border: Border {
                        color: border_col,
                        width: 2.0,
                        radius: 12.0.into(),
                    },
                    shadow: Shadow {
                        color: shadow_tint_for_material(mat, 0.14),
                        offset: Vector::new(0.0, 2.0),
                        blur_radius: 6.0,
                    },
                },
            }
        }
        MemoryCardVisual::Matched => {
            let bg = blend_color(p.board_recess, p.accent_sage, 0.18);
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: p.ink_secondary,
                border: Border {
                    color: with_alpha(p.accent_sage, 0.75),
                    width: 1.8,
                    radius: 12.0.into(),
                },
                shadow: Shadow::default(),
            }
        }
        MemoryCardVisual::MatchedByPlayer(is_player_one) => {
            let accent = coplay_player_accent(mat, is_player_one);
            let bg = blend_color(p.board_recess, accent, if mat.is_dark() { 0.24 } else { 0.18 });
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: p.ink_primary,
                border: Border {
                    color: with_alpha(accent, 0.85),
                    width: 2.0,
                    radius: 12.0.into(),
                },
                shadow: Shadow::default(),
            }
        }
        MemoryCardVisual::PeekGold => {
            let bg = blend_color(p.card_surface, p.accent_gold, 0.18);
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: p.ink_primary,
                border: Border {
                    color: p.accent_gold,
                    width: 3.0,
                    radius: 12.0.into(),
                },
                shadow: Shadow {
                    color: with_alpha(p.accent_gold, 0.42),
                    offset: Vector::new(0.0, 0.0),
                    blur_radius: 12.0,
                },
            }
        }
        MemoryCardVisual::HintGlow => {
            let bg = blend_color(p.board_frame, p.accent_gold, 0.34);
            let hover_bg = blend_color(p.board_frame, p.accent_gold, 0.44);
            button::Style {
                background: Some(Background::Color(if status == button::Status::Hovered {
                    hover_bg
                } else {
                    bg
                })),
                text_color: p.ink_primary,
                border: Border {
                    color: p.accent_gold,
                    width: 2.6,
                    radius: 12.0.into(),
                },
                shadow: Shadow {
                    color: with_alpha(p.accent_gold, 0.46),
                    offset: Vector::new(0.0, 0.0),
                    blur_radius: 12.0,
                },
            }
        }
        MemoryCardVisual::Mismatch => {
            let bg = blend_color(p.card_surface, p.accent_alert, 0.18);
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: p.ink_primary,
                border: Border {
                    color: p.accent_alert,
                    width: 2.6,
                    radius: 12.0.into(),
                },
                shadow: Shadow {
                    color: with_alpha(p.accent_alert, 0.30),
                    offset: Vector::new(0.0, 2.0),
                    blur_radius: 8.0,
                },
            }
        }
    }
}

/// Carved wooden Memory Match tile button style across all card states.
pub fn memory_card_button(
    mode: ThemeMode,
    state: MemoryCardVisual,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    memory_card_button_mat(material_for_theme_mode(mode), state)
}

// === Custom Container Style Builders ===

/// Full-screen craft tabletop background container parameterized by `DesktopMaterial`.
pub fn tabletop_page_style_mat(mat: DesktopMaterial) -> impl Fn(&Theme) -> container::Style {
    let p = palette_for_material(mat);
    move |_theme| container::Style {
        background: Some(Background::Color(p.tabletop_bg)),
        text_color: Some(p.ink_primary),
        ..Default::default()
    }
}

/// Full-screen sunlit linen or deep walnut tabletop background container.
pub fn tabletop_page_style(mode: ThemeMode) -> impl Fn(&Theme) -> container::Style {
    tabletop_page_style_mat(material_for_theme_mode(mode))
}

/// Elevated craft card surface parameterized by `DesktopMaterial`.
pub fn wooden_card_style_mat(mat: DesktopMaterial) -> impl Fn(&Theme) -> container::Style {
    let p = palette_for_material(mat);
    move |_theme| container::Style {
        background: Some(Background::Color(p.card_surface)),
        text_color: Some(p.ink_primary),
        border: Border {
            color: p.card_border,
            width: 1.5,
            radius: 14.0.into(),
        },
        shadow: Shadow {
            color: shadow_tint_for_material(mat, 0.16),
            offset: Vector::new(0.0, 3.0),
            blur_radius: 12.0,
        },
    }
}

/// Alias for `wooden_card_style_mat` (elevated craft card panel container).
pub fn card_panel_style_mat(mat: DesktopMaterial) -> impl Fn(&Theme) -> container::Style {
    wooden_card_style_mat(mat)
}

/// Elevated warm ivory / walnut card surface with carved border and soft drop shadow.
pub fn wooden_card_style(mode: ThemeMode) -> impl Fn(&Theme) -> container::Style {
    wooden_card_style_mat(material_for_theme_mode(mode))
}

/// Prominent modal / victory ceremony wooden plaque container parameterized by `DesktopMaterial`.
pub fn wooden_modal_style_mat(mat: DesktopMaterial) -> impl Fn(&Theme) -> container::Style {
    let p = palette_for_material(mat);
    move |_theme| container::Style {
        background: Some(Background::Color(p.card_surface)),
        text_color: Some(p.ink_primary),
        border: Border {
            color: p.board_frame_edge,
            width: 2.0,
            radius: 18.0.into(),
        },
        shadow: Shadow {
            color: shadow_tint_for_material(mat, 0.30),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
    }
}

/// Prominent modal / victory ceremony wooden plaque container.
pub fn wooden_modal_style(mode: ThemeMode) -> impl Fn(&Theme) -> container::Style {
    wooden_modal_style_mat(material_for_theme_mode(mode))
}

/// Compact top toolbar strip parameterized by `DesktopMaterial`.
pub fn toolbar_strip_style_mat(mat: DesktopMaterial) -> impl Fn(&Theme) -> container::Style {
    let p = palette_for_material(mat);
    let bg = if mat.is_dark() {
        p.card_surface
    } else {
        blend_color(p.card_surface, p.tabletop_bg, 0.32)
    };
    move |_theme| container::Style {
        background: Some(Background::Color(bg)),
        text_color: Some(p.ink_primary),
        border: Border {
            color: p.card_border,
            width: 1.2,
            radius: 12.0.into(),
        },
        shadow: Shadow {
            color: shadow_tint_for_material(mat, 0.10),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 6.0,
        },
    }
}

/// Compact top toolbar strip resting softly above game boards.
pub fn toolbar_strip_style(mode: ThemeMode) -> impl Fn(&Theme) -> container::Style {
    toolbar_strip_style_mat(material_for_theme_mode(mode))
}

/// Warm recessed well container parameterized by `DesktopMaterial`.
pub fn recessed_well_style_mat(mat: DesktopMaterial) -> impl Fn(&Theme) -> container::Style {
    let p = palette_for_material(mat);
    move |_theme| container::Style {
        background: Some(Background::Color(p.board_recess)),
        text_color: Some(p.ink_primary),
        border: Border {
            color: p.board_frame_edge,
            width: 2.0,
            radius: 16.0.into(),
        },
        shadow: Shadow {
            color: shadow_tint_for_material(mat, 0.18),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 12.0,
        },
    }
}

/// Warm recessed well container (for Memory board tray or grouped craft controls).
pub fn recessed_well_style(mode: ThemeMode) -> impl Fn(&Theme) -> container::Style {
    recessed_well_style_mat(material_for_theme_mode(mode))
}

/// Stamp / wax-seal badge pill parameterized by `DesktopMaterial`.
pub fn stamp_badge_style_mat(mat: DesktopMaterial) -> impl Fn(&Theme) -> container::Style {
    let p = palette_for_material(mat);
    let bg = blend_color(p.card_surface, p.accent_gold, 0.18);
    move |_theme| container::Style {
        background: Some(Background::Color(bg)),
        text_color: Some(p.ink_primary),
        border: Border {
            color: p.accent_gold,
            width: 1.5,
            radius: 16.0.into(),
        },
        shadow: Shadow {
            color: shadow_tint_for_material(mat, 0.10),
            offset: Vector::new(0.0, 1.0),
            blur_radius: 3.0,
        },
    }
}

/// Stamp / wax-seal badge pill for Workshop Stamps, stars, and unlocked materials.
pub fn stamp_badge_style(mode: ThemeMode) -> impl Fn(&Theme) -> container::Style {
    stamp_badge_style_mat(material_for_theme_mode(mode))
}

/// Flat recessed non-interactive status badge (zero drop shadow — avoids false
/// clickable-button affordances on read-only status indicators, P5).
pub fn flat_status_badge_style_mat(mat: DesktopMaterial) -> impl Fn(&Theme) -> container::Style {
    let p = palette_for_material(mat);
    let bg = blend_color(p.cell_slot, p.card_surface, 0.35);
    move |_theme| container::Style {
        background: Some(Background::Color(bg)),
        text_color: Some(p.ink_primary),
        border: Border {
            color: with_alpha(p.board_frame_edge, 0.55),
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: Shadow::default(),
    }
}

/// Translucent scrim backdrop parameterized by `DesktopMaterial`.
pub fn scrim_overlay_style_mat(mat: DesktopMaterial) -> impl Fn(&Theme) -> container::Style {
    let p = palette_for_material(mat);
    move |_theme| container::Style {
        background: Some(Background::Color(p.overlay_scrim)),
        text_color: Some(p.ink_primary),
        ..Default::default()
    }
}

/// Translucent scrim backdrop behind modals and victory overlays.
pub fn scrim_overlay_style(mode: ThemeMode) -> impl Fn(&Theme) -> container::Style {
    scrim_overlay_style_mat(material_for_theme_mode(mode))
}

/// Gentle terracotta alert strip parameterized by `DesktopMaterial`.
pub fn alert_banner_style_mat(mat: DesktopMaterial) -> impl Fn(&Theme) -> container::Style {
    let p = palette_for_material(mat);
    let bg = blend_color(p.card_surface, p.accent_alert, 0.14);
    move |_theme| container::Style {
        background: Some(Background::Color(bg)),
        text_color: Some(p.ink_primary),
        border: Border {
            color: p.accent_alert,
            width: 1.5,
            radius: 10.0.into(),
        },
        shadow: Shadow {
            color: shadow_tint_for_material(mat, 0.10),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 5.0,
        },
    }
}

/// Gentle terracotta alert strip for deadlock warnings and dead-end hint notices.
pub fn alert_banner_style(mode: ThemeMode) -> impl Fn(&Theme) -> container::Style {
    alert_banner_style_mat(material_for_theme_mode(mode))
}

/// Custom warm wooden `text_input` style parameterized by `DesktopMaterial`
/// (zero default iced electric-blue focus outline).
pub fn text_input_style_mat(mat: DesktopMaterial) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    let p = palette_for_material(mat);
    let focused_bg = if mat.is_dark() {
        lighten(p.card_surface, 0.05)
    } else {
        p.card_surface
    };
    let placeholder_col = with_alpha(p.ink_secondary, 0.72);
    let selection_col = with_alpha(p.accent_gold, 0.35);
    move |_theme, status| match status {
        text_input::Status::Active => text_input::Style {
            background: Background::Color(p.card_surface),
            border: Border {
                color: p.card_border,
                width: 1.5,
                radius: 10.0.into(),
            },
            icon: p.ink_secondary,
            placeholder: placeholder_col,
            value: p.ink_primary,
            selection: selection_col,
        },
        text_input::Status::Hovered => text_input::Style {
            background: Background::Color(p.card_surface),
            border: Border {
                color: p.board_frame_edge,
                width: 1.5,
                radius: 10.0.into(),
            },
            icon: p.ink_primary,
            placeholder: placeholder_col,
            value: p.ink_primary,
            selection: selection_col,
        },
        text_input::Status::Focused => text_input::Style {
            background: Background::Color(focused_bg),
            border: Border {
                color: p.accent_gold,
                width: 2.0,
                radius: 10.0.into(),
            },
            icon: p.accent_gold,
            placeholder: placeholder_col,
            value: p.ink_primary,
            selection: selection_col,
        },
        text_input::Status::Disabled => text_input::Style {
            background: Background::Color(p.btn_disabled_bg),
            border: Border {
                color: with_alpha(p.card_border, 0.50),
                width: 1.0,
                radius: 10.0.into(),
            },
            icon: p.btn_disabled_ink,
            placeholder: p.btn_disabled_ink,
            value: p.btn_disabled_ink,
            selection: selection_col,
        },
    }
}

/// Tactile wooden cell button for the interactive 6×11 Silhouette Blueprint Editor grid.
pub fn blueprint_cell_button_mat(
    mat: DesktopMaterial,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let p = palette_for_material(mat);
    let selected_bg = blend_color(p.btn_primary_bg, p.accent_gold, 0.32);
    let selected_hover = lighten(selected_bg, 0.10);
    let selected_pressed = darken(selected_bg, 0.10);
    let empty_hover = blend_color(p.cell_slot, p.accent_gold, 0.24);
    let empty_pressed = p.board_frame;
    move |_theme, status| {
        if selected {
            match status {
                button::Status::Active => button::Style {
                    background: Some(Background::Color(selected_bg)),
                    text_color: p.ink_on_accent,
                    border: Border {
                        color: darken(p.btn_primary_bg, 0.14),
                        width: 1.5,
                        radius: 6.0.into(),
                    },
                    shadow: Shadow {
                        color: shadow_tint_for_material(mat, 0.20),
                        offset: Vector::new(0.0, 1.5),
                        blur_radius: 3.0,
                    },
                },
                button::Status::Hovered => button::Style {
                    background: Some(Background::Color(selected_hover)),
                    text_color: p.ink_on_accent,
                    border: Border {
                        color: p.accent_gold,
                        width: 1.8,
                        radius: 6.0.into(),
                    },
                    shadow: Shadow {
                        color: shadow_tint_for_material(mat, 0.24),
                        offset: Vector::new(0.0, 2.0),
                        blur_radius: 4.0,
                    },
                },
                button::Status::Pressed => button::Style {
                    background: Some(Background::Color(selected_pressed)),
                    text_color: p.ink_on_accent,
                    border: Border {
                        color: darken(p.btn_primary_bg, 0.22),
                        width: 1.5,
                        radius: 6.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Disabled => button::Style {
                    background: Some(Background::Color(p.btn_disabled_bg)),
                    text_color: p.btn_disabled_ink,
                    border: Border {
                        color: with_alpha(p.card_border, 0.45),
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    shadow: Shadow::default(),
                },
            }
        } else {
            match status {
                button::Status::Active => button::Style {
                    background: Some(Background::Color(p.cell_slot)),
                    text_color: p.ink_secondary,
                    border: Border {
                        color: with_alpha(p.board_frame_edge, 0.55),
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Hovered => button::Style {
                    background: Some(Background::Color(empty_hover)),
                    text_color: p.ink_primary,
                    border: Border {
                        color: p.accent_gold,
                        width: 1.5,
                        radius: 6.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Pressed => button::Style {
                    background: Some(Background::Color(empty_pressed)),
                    text_color: p.ink_primary,
                    border: Border {
                        color: p.btn_primary_bg,
                        width: 1.5,
                        radius: 6.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Disabled => button::Style {
                    background: Some(Background::Color(p.btn_disabled_bg)),
                    text_color: p.btn_disabled_ink,
                    border: Border {
                        color: with_alpha(p.card_border, 0.40),
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    shadow: Shadow::default(),
                },
            }
        }
    }
}

/// Co-Play player turn pill container (`is_player_one`: true = warm caramel accent,
/// false = moss sage accent; bold border & soft fill when `active`, quiet muted frame when waiting).
pub fn coplay_player_pill_style(
    mat: DesktopMaterial,
    is_player_one: bool,
    active: bool,
) -> impl Fn(&Theme) -> container::Style {
    let p = palette_for_material(mat);
    let accent = coplay_player_accent(mat, is_player_one);
    move |_theme| {
        if active {
            let bg = blend_color(p.card_surface, accent, if mat.is_dark() { 0.24 } else { 0.16 });
            container::Style {
                background: Some(Background::Color(bg)),
                text_color: Some(p.ink_primary),
                border: Border {
                    color: accent,
                    width: 2.2,
                    radius: 14.0.into(),
                },
                shadow: Shadow {
                    color: with_alpha(accent, if mat.is_dark() { 0.34 } else { 0.22 }),
                    offset: Vector::new(0.0, 2.0),
                    blur_radius: 7.0,
                },
            }
        } else {
            let bg = blend_color(p.tabletop_bg, p.card_surface, 0.45);
            container::Style {
                background: Some(Background::Color(bg)),
                text_color: Some(p.ink_secondary),
                border: Border {
                    color: with_alpha(p.card_border, 0.75),
                    width: 1.2,
                    radius: 14.0.into(),
                },
                shadow: Shadow::default(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn color_distance(a: Color, b: Color) -> f32 {
        (a.r - b.r).abs() + (a.g - b.g).abs() + (a.b - b.b).abs() + (a.a - b.a).abs()
    }

    fn bg_color(bg: Option<Background>) -> Color {
        match bg {
            Some(Background::Color(c)) => c,
            _ => Color::TRANSPARENT,
        }
    }

    #[test]
    fn wcag_contrast_ratios_pass_for_both_themes() {
        for mode in [ThemeMode::Sunlit, ThemeMode::Walnut] {
            let p = palette(mode);

            let cr_primary_card = contrast_ratio(p.ink_primary, p.card_surface);
            let cr_primary_tabletop = contrast_ratio(p.ink_primary, p.tabletop_bg);
            assert!(
                cr_primary_card >= 7.0,
                "{mode:?}: ink_primary on card_surface contrast {cr_primary_card:.2} < 7.0"
            );
            assert!(
                cr_primary_tabletop >= 7.0,
                "{mode:?}: ink_primary on tabletop_bg contrast {cr_primary_tabletop:.2} < 7.0"
            );

            let cr_secondary_card = contrast_ratio(p.ink_secondary, p.card_surface);
            let cr_secondary_tabletop = contrast_ratio(p.ink_secondary, p.tabletop_bg);
            assert!(
                cr_secondary_card >= 4.5,
                "{mode:?}: ink_secondary on card_surface contrast {cr_secondary_card:.2} < 4.5"
            );
            assert!(
                cr_secondary_tabletop >= 4.5,
                "{mode:?}: ink_secondary on tabletop_bg contrast {cr_secondary_tabletop:.2} < 4.5"
            );

            let cr_secondary_btn = contrast_ratio(p.ink_primary, p.btn_secondary_bg);
            assert!(
                cr_secondary_btn >= 7.0,
                "{mode:?}: ink_primary on btn_secondary_bg contrast {cr_secondary_btn:.2} < 7.0"
            );

            let cr_cta = contrast_ratio(p.ink_on_accent, p.btn_primary_bg);
            assert!(
                cr_cta >= 3.5,
                "{mode:?}: ink_on_accent on btn_primary_bg contrast {cr_cta:.2} < 3.5"
            );
        }
    }

    #[test]
    fn wcag_contrast_ratios_pass_for_all_four_materials() {
        for mat in DesktopMaterial::all() {
            let p = palette_for_material(mat);

            let cr_primary_tabletop = contrast_ratio(p.ink_primary, p.tabletop_bg);
            let cr_primary_card = contrast_ratio(p.ink_primary, p.card_surface);
            let cr_primary_secondary_btn = contrast_ratio(p.ink_primary, p.btn_secondary_bg);
            assert!(
                cr_primary_tabletop >= 7.0,
                "{mat:?}: ink_primary on tabletop_bg contrast {cr_primary_tabletop:.2} < 7.0"
            );
            assert!(
                cr_primary_card >= 7.0,
                "{mat:?}: ink_primary on card_surface contrast {cr_primary_card:.2} < 7.0"
            );
            assert!(
                cr_primary_secondary_btn >= 7.0,
                "{mat:?}: ink_primary on btn_secondary_bg contrast {cr_primary_secondary_btn:.2} < 7.0"
            );

            let cr_secondary_tabletop = contrast_ratio(p.ink_secondary, p.tabletop_bg);
            let cr_secondary_card = contrast_ratio(p.ink_secondary, p.card_surface);
            assert!(
                cr_secondary_tabletop >= 4.5,
                "{mat:?}: ink_secondary on tabletop_bg contrast {cr_secondary_tabletop:.2} < 4.5"
            );
            assert!(
                cr_secondary_card >= 4.5,
                "{mat:?}: ink_secondary on card_surface contrast {cr_secondary_card:.2} < 4.5"
            );

            let cr_cta = contrast_ratio(p.ink_on_accent, p.btn_primary_bg);
            let min_cta = match mat {
                // SunlitBirch preserves v0.3 SUNLIT_PALETTE verbatim (AA Large / bold CTA >= 3.5).
                DesktopMaterial::SunlitBirch => 3.5,
                DesktopMaterial::WarmWalnut | DesktopMaterial::SageFelt | DesktopMaterial::HoneyCedar => 4.5,
            };
            assert!(
                cr_cta >= min_cta,
                "{mat:?}: ink_on_accent on btn_primary_bg contrast {cr_cta:.2} < {min_cta:.1}"
            );
        }
    }

    #[test]
    fn button_states_active_hovered_pressed_disabled_are_distinct() {
        type ButtonStyleFn = Box<dyn Fn(&Theme, button::Status) -> button::Style>;
        for mat in DesktopMaterial::all() {
            let theme = iced_theme_for_material(mat);
            let builders: [(&str, ButtonStyleFn); 7] = [
                ("primary", Box::new(primary_button_mat(mat))),
                ("secondary", Box::new(secondary_button_mat(mat))),
                ("ghost", Box::new(ghost_button_mat(mat))),
                ("card", Box::new(card_button_mat(mat))),
                ("active_pill", Box::new(active_pill_button_mat(mat))),
                ("alert", Box::new(alert_button_mat(mat))),
                (
                    "memory_facedown",
                    Box::new(memory_card_button_mat(mat, MemoryCardVisual::FaceDown)),
                ),
            ];
            for (name, style_fn) in &builders {
                let active = style_fn(&theme, button::Status::Active);
                let hovered = style_fn(&theme, button::Status::Hovered);
                let pressed = style_fn(&theme, button::Status::Pressed);
                let disabled = style_fn(&theme, button::Status::Disabled);

                let active_bg = bg_color(active.background);
                let hovered_bg = bg_color(hovered.background);
                let pressed_bg = bg_color(pressed.background);

                assert!(
                    color_distance(active_bg, hovered_bg) > 0.02
                        || color_distance(active.border.color, hovered.border.color) > 0.05,
                    "{mat:?}/{name}: Active and Hovered must be visually distinct"
                );
                assert!(
                    color_distance(active_bg, pressed_bg) > 0.02 || color_distance(hovered_bg, pressed_bg) > 0.02,
                    "{mat:?}/{name}: Pressed must differ from Active/Hovered"
                );
                assert!(
                    color_distance(active.text_color, disabled.text_color) > 0.05,
                    "{mat:?}/{name}: Disabled text must differ from Active text"
                );
            }
        }
    }

    #[test]
    fn iced_theme_matches_active_palette_and_avoids_default_blue() {
        for mat in DesktopMaterial::all() {
            let p = palette_for_material(mat);
            let t = iced_theme_for_material(mat);
            let tp = t.palette();
            assert_eq!(tp.background, p.tabletop_bg);
            assert_eq!(tp.text, p.ink_primary);
            assert_eq!(tp.primary, p.btn_primary_bg);
            assert_eq!(tp.success, p.accent_sage);
            assert_eq!(tp.danger, p.accent_alert);
            // Primary accent is warm terracotta/caramel (R > B), never default electric blue.
            assert!(tp.primary.r > tp.primary.b + 0.25);
        }
        assert_eq!(
            iced_theme(ThemeMode::Sunlit).palette(),
            iced_theme_for_material(DesktopMaterial::SunlitBirch).palette()
        );
        assert_eq!(
            iced_theme(ThemeMode::Walnut).palette(),
            iced_theme_for_material(DesktopMaterial::WarmWalnut).palette()
        );
    }

    #[test]
    fn material_swatches_are_distinct_and_match_palette() {
        let mats = DesktopMaterial::all();
        let swatches: Vec<(Color, Color, Color)> = mats.iter().map(|&m| material_swatch_colors(m)).collect();
        for (&mat, &(bg, frame, cta)) in mats.iter().zip(&swatches) {
            let p = palette_for_material(mat);
            assert_eq!(bg, p.tabletop_bg);
            assert_eq!(frame, p.board_frame);
            assert_eq!(cta, p.btn_primary_bg);
        }
        for i in 0..swatches.len() {
            for j in (i + 1)..swatches.len() {
                let d = color_distance(swatches[i].0, swatches[j].0)
                    + color_distance(swatches[i].1, swatches[j].1)
                    + color_distance(swatches[i].2, swatches[j].2);
                assert!(
                    d > 0.15,
                    "material swatches {:?} and {:?} are too close ({d:.3})",
                    mats[i],
                    mats[j]
                );
            }
        }
        // Verify material tabletop hue character via runtime swatch values.
        assert!(swatches[2].0.g > swatches[2].0.r); // SageFelt is green-dominant
        assert!(swatches[3].0.r > swatches[3].0.b + 0.12); // HoneyCedar is warm golden amber
        assert!(relative_luminance(swatches[1].0) < 0.05); // WarmWalnut is dark evening wood
    }

    #[test]
    fn morandi_wood_stains_are_all_11_distinct() {
        let all_types = [
            BlockType::A,
            BlockType::B,
            BlockType::C,
            BlockType::D,
            BlockType::E,
            BlockType::F,
            BlockType::G,
            BlockType::H,
            BlockType::I,
            BlockType::J,
            BlockType::Filler,
        ];
        let colors: Vec<Color> = all_types.iter().map(|&bt| morandi_block_color(bt)).collect();
        for i in 0..colors.len() {
            for j in (i + 1)..colors.len() {
                assert!(
                    color_distance(colors[i], colors[j]) > 0.08,
                    "Morandi wood stains {:?} and {:?} are too close",
                    all_types[i],
                    all_types[j]
                );
            }
        }
    }

    #[test]
    fn container_styles_coplay_pills_and_memory_visuals_build_cleanly() {
        for mat in DesktopMaterial::all() {
            let theme = iced_theme_for_material(mat);
            let p = palette_for_material(mat);

            let page = tabletop_page_style_mat(mat)(&theme);
            assert_eq!(bg_color(page.background), p.tabletop_bg);
            let card = wooden_card_style_mat(mat)(&theme);
            assert_eq!(bg_color(card.background), p.card_surface);
            let card_panel = card_panel_style_mat(mat)(&theme);
            assert_eq!(bg_color(card_panel.background), p.card_surface);
            let modal = wooden_modal_style_mat(mat)(&theme);
            assert_eq!(bg_color(modal.background), p.card_surface);
            let _toolbar = toolbar_strip_style_mat(mat)(&theme);
            let _badge = stamp_badge_style_mat(mat)(&theme);
            let scrim = scrim_overlay_style_mat(mat)(&theme);
            assert_eq!(bg_color(scrim.background), p.overlay_scrim);
            let _well = recessed_well_style_mat(mat)(&theme);
            let _alert = alert_banner_style_mat(mat)(&theme);

            // Co-Play player pills: P1 caramel vs P2 sage, active vs waiting.
            let p1_active = coplay_player_pill_style(mat, true, true)(&theme);
            let p1_wait = coplay_player_pill_style(mat, true, false)(&theme);
            let p2_active = coplay_player_pill_style(mat, false, true)(&theme);
            assert!(p1_active.border.width > p1_wait.border.width);
            assert!(
                color_distance(p1_active.border.color, p2_active.border.color) > 0.15,
                "{mat:?}: P1 and P2 active pill borders must be distinct"
            );
            assert!(
                color_distance(bg_color(p1_active.background), bg_color(p1_wait.background)) > 0.02,
                "{mat:?}: active vs waiting Co-Play pill backgrounds must differ"
            );

            // Memory card visuals including Co-Play MatchedByPlayer(P1 / P2).
            let p1_match =
                memory_card_button_mat(mat, MemoryCardVisual::MatchedByPlayer(true))(&theme, button::Status::Active);
            let p2_match =
                memory_card_button_mat(mat, MemoryCardVisual::MatchedByPlayer(false))(&theme, button::Status::Active);
            assert!(
                color_distance(p1_match.border.color, p2_match.border.color) > 0.15,
                "{mat:?}: MatchedByPlayer P1 vs P2 borders must be distinct"
            );

            for visual in [
                MemoryCardVisual::FaceDown,
                MemoryCardVisual::FaceUp(p.accent_sage),
                MemoryCardVisual::Matched,
                MemoryCardVisual::MatchedByPlayer(true),
                MemoryCardVisual::MatchedByPlayer(false),
                MemoryCardVisual::PeekGold,
                MemoryCardVisual::HintGlow,
                MemoryCardVisual::Mismatch,
            ] {
                let s = memory_card_button_mat(mat, visual)(&theme, button::Status::Active);
                assert!(s.background.is_some());
            }

            // Wooden text_input style avoids electric blue on focus across all 4 materials.
            let ti_style = text_input_style_mat(mat);
            let ti_active = ti_style(&theme, text_input::Status::Active);
            let ti_focused = ti_style(&theme, text_input::Status::Focused);
            let ti_disabled = ti_style(&theme, text_input::Status::Disabled);
            assert!(
                ti_focused.border.color.r > ti_focused.border.color.b + 0.25,
                "{mat:?}: focused text_input border must be warm gold, not electric blue"
            );
            assert!(ti_focused.border.width > ti_active.border.width);
            assert!(color_distance(ti_active.value, ti_disabled.value) > 0.05);

            // Blueprint cell buttons distinguish selected vs empty slots.
            let cell_on = blueprint_cell_button_mat(mat, true)(&theme, button::Status::Active);
            let cell_off = blueprint_cell_button_mat(mat, false)(&theme, button::Status::Active);
            assert!(
                color_distance(bg_color(cell_on.background), bg_color(cell_off.background)) > 0.12,
                "{mat:?}: blueprint selected vs unselected cells must be visually distinct"
            );
        }
    }
}
