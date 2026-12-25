use rune::Color;
use rune::tok::TextStyle;

/// Exact Botanical Forest tokens mirrored from `web/src/app/globals.css`.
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

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color::srgba_u8(r, g, b, a)
}

pub fn theme(dark: bool) -> KinsenaTheme {
    if dark {
        KinsenaTheme {
            canvas: rgba(0x0c, 0x11, 0x0e, 255),        // #0c110e
            surface: rgba(0x15, 0x1d, 0x18, 255),       // #151d18
            subtle: rgba(0x1e, 0x28, 0x22, 255),        // #1e2822
            hover: rgba(0x27, 0x34, 0x2c, 255),         // #27342c
            ink: rgba(0xf2, 0xf6, 0xf3, 255),           // #f2f6f3
            ink_secondary: rgba(0xbd, 0xc9, 0xc2, 255), // #bdc9c2
            ink_muted: rgba(0x8a, 0x99, 0x90, 255),     // #8a9990
            line: rgba(241, 245, 242, 20),              // rgba(241,245,242,0.08)
            line_strong: rgba(241, 245, 242, 41),       // rgba(241,245,242,0.16)
            accent: rgba(0xbd, 0xe8, 0x98, 255),        // #bde898
            accent_ink: rgba(0x11, 0x22, 0x1b, 255),    // #11221b
            hero_bg: rgba(0x17, 0x27, 0x1e, 255),       // #17271e
            hero_ink: rgba(0xf5, 0xf9, 0xf6, 255),      // #f5f9f6
            hero_line: rgba(189, 232, 152, 36),         // rgba(189,232,152,0.14)
            brand_mint: rgba(0xbd, 0xe8, 0x98, 255),    // #bde898
            brand_accent_ink: rgba(0x11, 0x22, 0x1b, 255),
            positive_bar_soft: rgba(110, 231, 154, 150),
            pastel_mint: rgba(0x1a, 0x2d, 0x21, 255),   // #1a2d21
            pastel_mint_ink: rgba(0xee, 0xf7, 0xe8, 255),
            danger: rgba(0xf8, 0x71, 0x71, 255),        // #f87171
            danger_soft: rgba(248, 113, 113, 36),       // rgba(248,113,113,0.14)
            cta_bg: rgba(0xf2, 0xf6, 0xf3, 255),        // var(--ink)
            cta_ink: rgba(0x0c, 0x11, 0x0e, 255),       // var(--bg-canvas)
        }
    } else {
        KinsenaTheme {
            canvas: rgba(0xf7, 0xf8, 0xf3, 255),        // #f7f8f3
            surface: rgba(0xff, 0xff, 0xff, 255),       // #ffffff
            subtle: rgba(0xef, 0xf1, 0xea, 255),        // #eff1ea
            hover: rgba(0xe5, 0xe9, 0xde, 255),         // #e5e9de
            ink: rgba(0x11, 0x22, 0x1b, 255),           // #11221b
            ink_secondary: rgba(0x3e, 0x52, 0x48, 255), // #3e5248
            ink_muted: rgba(0x5b, 0x6c, 0x64, 255),     // #5b6c64
            line: rgba(17, 34, 27, 20),                 // rgba(17,34,27,0.08)
            line_strong: rgba(17, 34, 27, 41),          // rgba(17,34,27,0.16)
            accent: rgba(0x11, 0x22, 0x1b, 255),        // #11221b
            accent_ink: rgba(0xfa, 0xfb, 0xf6, 255),    // #fafbf6
            hero_bg: rgba(0x11, 0x22, 0x1b, 255),       // #11221b
            hero_ink: rgba(0xfa, 0xfb, 0xf6, 255),      // #fafbf6
            hero_line: rgba(250, 251, 246, 31),         // rgba(250,251,246,0.12)
            brand_mint: rgba(0xbd, 0xe8, 0x98, 255),    // #bde898
            brand_accent_ink: rgba(0x11, 0x22, 0x1b, 255),
            positive_bar_soft: rgba(35, 134, 79, 150),
            pastel_mint: rgba(0xe3, 0xf2, 0xd3, 255),   // #e3f2d3
            pastel_mint_ink: rgba(0x11, 0x22, 0x1b, 255),
            danger: rgba(0xdc, 0x26, 0x26, 255),        // #dc2626
            danger_soft: rgba(0xfe, 0xe2, 0xe2, 255),   // #fee2e2
            cta_bg: rgba(0x11, 0x22, 0x1b, 255),        // var(--ink)
            cta_ink: rgba(0xf7, 0xf8, 0xf3, 255),       // var(--bg-canvas)
        }
    }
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
