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
    pub chip_bg: Color,
    pub chip_ink: Color,
    pub positive: Color,
    pub positive_bar_soft: Color,
    pub warning: Color,
    pub warning_soft: Color,
    pub info: Color,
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
            chip_bg: alpha(p.dark_accent, 38),
            chip_ink: c(p.dark_accent),
            positive: rgba(0x10, 0xb9, 0x81, 255),
            positive_bar_soft: alpha(p.dark_positive, 155),
            warning: rgba(0xfb, 0xbf, 0x24, 255),
            warning_soft: rgba(251, 191, 36, 36),
            info: rgba(0x60, 0xa5, 0xfa, 255),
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
            chip_bg: c(p.chip_bg),
            chip_ink: c(p.chip_ink),
            positive: rgba(0x05, 0x96, 0x69, 255),
            positive_bar_soft: alpha(p.positive, 155),
            warning: rgba(0xb4, 0x53, 0x09, 255),
            warning_soft: rgba(0xfe, 0xf3, 0xc7, 255),
            info: rgba(0x25, 0x63, 0xeb, 255),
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

// Typography scale matching DESIGN.md, web/src/lib/dashboard.tsx, and globals.css.
// Single-family Google Sans Flex variable font everywhere; money and percentage values
// enable tabular numerals ('tnum' 1).
pub const FONT: rune::tok::Family = rune::tok::Family::Named("Google Sans Flex");
pub const DISPLAY: rune::tok::Family = FONT;
pub const UI_SANS: rune::tok::Family = FONT;

pub const ADMIN_HEADING: TextStyle = TextStyle::new(20.0, 650.0).family(DISPLAY).tracking(-0.35);
pub const PAGE_TITLE: TextStyle = TextStyle::new(32.0, 700.0).family(DISPLAY).tracking(-0.5);
pub const BRAND_WORDMARK: TextStyle = TextStyle::new(17.0, 700.0).family(DISPLAY).tracking(-0.2);
pub const SUMMARY_LABEL: TextStyle = TextStyle::new(11.0, 600.0).family(UI_SANS).tracking(0.66);
pub const SUMMARY_SYMBOL: TextStyle = TextStyle::new(26.0, 600.0).family(DISPLAY).features("'tnum' 1");
pub const SUMMARY_WHOLE: TextStyle = TextStyle::new(44.0, 700.0).family(DISPLAY).tracking(-1.1).features("'tnum' 1");
pub const SUMMARY_CENTS: TextStyle = TextStyle::new(22.0, 600.0).family(DISPLAY).features("'tnum' 1");
pub const NAV_LABEL: TextStyle = TextStyle::new(14.0, 500.0).family(UI_SANS);
pub const NAV_LABEL_ACTIVE: TextStyle = TextStyle::new(14.0, 600.0).family(UI_SANS);
pub const ENTRY_NAME: TextStyle = TextStyle::new(15.0, 600.0).family(UI_SANS);
pub const ENTRY_AMOUNT: TextStyle = TextStyle::new(15.0, 700.0).family(UI_SANS).tracking(-0.2).features("'tnum' 1");
pub const ENTRY_META: TextStyle = TextStyle::new(12.0, 400.0).family(UI_SANS);
pub const LEGEND_LABEL: TextStyle = TextStyle::new(11.0, 500.0).family(UI_SANS);
pub const LEGEND_VALUE: TextStyle = TextStyle::new(12.5, 700.0).family(UI_SANS).features("'tnum' 1");
pub const FORM_LABEL: TextStyle = TextStyle::new(13.0, 500.0).family(UI_SANS);
pub const INPUT_TEXT: TextStyle = TextStyle::new(15.0, 400.0).family(UI_SANS);
pub const BUTTON_LABEL: TextStyle = TextStyle::new(14.0, 600.0).family(UI_SANS);
pub const SMALL_LABEL: TextStyle = TextStyle::new(12.0, 500.0).family(UI_SANS);
pub const CHIP_LABEL: TextStyle = TextStyle::new(11.5, 600.0).family(UI_SANS);
