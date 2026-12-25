use crate::palettes::{PaletteDef, palette_by_id};
use rune::Color;
use rune::tok::TextStyle;

/// Resolved runtime theme derived from any of the 42 palettes in `web/src/lib/palettes.ts`.
#[derive(Clone, Copy)]
pub struct KinsenaTheme {
    pub canvas: Color,
    pub surface: Color,
    pub subtle: Color,
    pub hover: Color,
    pub ink: Color,
    pub ink_secondary: Color,
    pub ink_muted: Color,
    pub line: Color,
    pub line_strong: Color,
    pub accent: Color,
    pub accent_ink: Color,
    pub hero_bg: Color,
    pub hero_ink: Color,
    pub hero_line: Color,
    pub brand_mint: Color,
    pub brand_accent_ink: Color,
    pub positive_bar_soft: Color,
    pub pastel_mint: Color,
    pub pastel_mint_ink: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub cta_bg: Color,
    pub cta_ink: Color,
}

fn c(arr: [u8; 4]) -> Color {
    Color::srgba_u8(arr[0], arr[1], arr[2], arr[3])
}

fn alpha(arr: [u8; 4], a: u8) -> Color {
    Color::srgba_u8(arr[0], arr[1], arr[2], a)
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color::srgba_u8(r, g, b, a)
}

pub fn from_palette(p: &PaletteDef, dark: bool) -> KinsenaTheme {
    if dark {
        KinsenaTheme {
            canvas: c(p.dark_canvas),
            surface: c(p.dark_surface),
            subtle: c(p.dark_subtle),
            hover: c(p.dark_hover),
            ink: rgba(0xf2, 0xf6, 0xf3, 255),
            ink_secondary: rgba(0xbd, 0xc9, 0xc2, 255),
            ink_muted: rgba(0x8a, 0x99, 0x90, 255),
            line: rgba(241, 245, 242, 20),
            line_strong: rgba(241, 245, 242, 41),
            accent: c(p.dark_accent),
            accent_ink: c(p.dark_accent_ink),
            hero_bg: c(p.dark_hero),
            hero_ink: rgba(0xf5, 0xf9, 0xf6, 255),
            hero_line: alpha(p.dark_accent, 36),
            brand_mint: c(p.dark_accent),
            brand_accent_ink: c(p.dark_accent_ink),
            positive_bar_soft: alpha(p.dark_positive, 155),
            pastel_mint: c(p.dark_subtle),
            pastel_mint_ink: c(p.dark_accent),
            danger: rgba(0xf8, 0x71, 0x71, 255),
            danger_soft: rgba(248, 113, 113, 36),
            cta_bg: rgba(0xf2, 0xf6, 0xf3, 255),
            cta_ink: c(p.dark_canvas),
        }
    } else {
        KinsenaTheme {
            canvas: c(p.canvas),
            surface: rgba(0xff, 0xff, 0xff, 255),
            subtle: c(p.subtle),
            hover: c(p.hover),
            ink: c(p.hero),
            ink_secondary: alpha(p.hero, 205),
            ink_muted: alpha(p.hero, 150),
            line: alpha(p.hero, 22),
            line_strong: alpha(p.hero, 44),
            accent: c(p.hero),
            accent_ink: c(p.hero_ink),
            hero_bg: c(p.hero),
            hero_ink: c(p.hero_ink),
            hero_line: alpha(p.hero_ink, 31),
            brand_mint: c(p.accent),
            brand_accent_ink: c(p.accent_ink),
            positive_bar_soft: alpha(p.positive, 155),
            pastel_mint: c(p.chip_bg),
            pastel_mint_ink: c(p.chip_ink),
            danger: rgba(0xdc, 0x26, 0x26, 255),
            danger_soft: rgba(0xfe, 0xe2, 0xe2, 255),
            cta_bg: c(p.hero),
            cta_ink: c(p.canvas),
        }
    }
}

pub fn theme(palette_id: &str, dark: bool) -> KinsenaTheme {
    from_palette(palette_by_id(palette_id), dark)
}

pub fn transparent() -> Color {
    rgba(0, 0, 0, 0)
}

// Typography scale matching DESIGN.md & globals.css
pub const PAGE_TITLE: TextStyle = TextStyle::new(28.0, 700.0);
pub const BRAND_WORDMARK: TextStyle = TextStyle::new(17.0, 700.0);
pub const SUMMARY_LABEL: TextStyle = TextStyle::new(11.0, 600.0);
pub const SUMMARY_SYMBOL: TextStyle = TextStyle::new(24.0, 600.0);
pub const SUMMARY_WHOLE: TextStyle = TextStyle::new(42.0, 700.0);
pub const SUMMARY_CENTS: TextStyle = TextStyle::new(21.0, 600.0);
pub const NAV_LABEL: TextStyle = TextStyle::new(14.0, 500.0);
pub const NAV_LABEL_ACTIVE: TextStyle = TextStyle::new(14.0, 600.0);
pub const ENTRY_NAME: TextStyle = TextStyle::new(15.0, 600.0);
pub const ENTRY_AMOUNT: TextStyle = TextStyle::new(15.0, 700.0);
pub const ENTRY_META: TextStyle = TextStyle::new(12.0, 400.0);
pub const LEGEND_LABEL: TextStyle = TextStyle::new(11.0, 500.0);
pub const LEGEND_VALUE: TextStyle = TextStyle::new(12.5, 700.0);
pub const FORM_LABEL: TextStyle = TextStyle::new(13.0, 500.0);
pub const INPUT_TEXT: TextStyle = TextStyle::new(15.0, 400.0);
pub const BUTTON_LABEL: TextStyle = TextStyle::new(14.0, 600.0);
pub const SMALL_LABEL: TextStyle = TextStyle::new(12.0, 500.0);
pub const CHIP_LABEL: TextStyle = TextStyle::new(11.5, 600.0);
