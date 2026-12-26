//! Lucide SVG icons and brand resolver matching `web/` and `backend/src/icons/mod.rs`.
//! Rendered natively by Rune's analytic-AA monochrome icon rasterizer.

use crate::theme::KinsenaTheme;
use rune::{Color, El, Icon, col, text};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

const fn stroke(body: &'static str) -> &'static str {
    body
}

pub const PLUS: Icon = Icon {
    name: "plus",
    view: 24.0,
    body: stroke(r#"<path d="M5 12h14M12 5v14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#),
};

pub const CHECK_SQUARE: Icon = Icon {
    name: "check-square",
    view: 24.0,
    body: stroke(r#"<path d="M9 11l3 3L22 4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const GRIP_VERTICAL: Icon = Icon {
    name: "grip-vertical",
    view: 24.0,
    body: stroke(r#"<circle cx="9" cy="12" r="1.25" fill="currentColor"/><circle cx="9" cy="5" r="1.25" fill="currentColor"/><circle cx="9" cy="19" r="1.25" fill="currentColor"/><circle cx="15" cy="12" r="1.25" fill="currentColor"/><circle cx="15" cy="5" r="1.25" fill="currentColor"/><circle cx="15" cy="19" r="1.25" fill="currentColor"/>"#),
};

pub const SHIELD: Icon = Icon {
    name: "shield",
    view: 24.0,
    body: stroke(r#"<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const WALLET: Icon = Icon {
    name: "wallet",
    view: 24.0,
    body: stroke(r#"<path d="M19 7V4a1 1 0 0 0-1-1H5a2 2 0 0 0 0 4h15a1 1 0 0 1 1 1v4h-3a2 2 0 0 0 0 4h3a1 1 0 0 0 1-1v-2a1 1 0 0 0-1-1" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M3 5v14a2 2 0 0 0 2 2h15a1 1 0 0 0 1-1v-4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const CLOCK: Icon = Icon {
    name: "clock",
    view: 24.0,
    body: stroke(r#"<circle cx="12" cy="12" r="10" fill="none" stroke="currentColor" stroke-width="2"/><path d="M12 6v6l4 2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const BOOKMARK: Icon = Icon {
    name: "bookmark",
    view: 24.0,
    body: stroke(r#"<path d="m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const CALENDAR: Icon = Icon {
    name: "calendar",
    view: 24.0,
    body: stroke(r#"<rect x="3" y="4" width="18" height="18" rx="2" fill="none" stroke="currentColor" stroke-width="2"/><path d="M16 2v4M8 2v4M3 10h18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#),
};

pub const SETTINGS: Icon = Icon {
    name: "settings",
    view: 24.0,
    body: stroke(r#"<circle cx="12" cy="12" r="3" fill="none" stroke="currentColor" stroke-width="2"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h.01a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

#[allow(dead_code)]
pub const PLUG: Icon = Icon {
    name: "plug",
    view: 24.0,
    body: stroke(r#"<path d="M12 22v-5M9 8V2M15 8V2M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const LOG_OUT: Icon = Icon {
    name: "log-out",
    view: 24.0,
    body: stroke(r#"<path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const X: Icon = Icon {
    name: "x",
    view: 24.0,
    body: stroke(r#"<path d="M18 6 6 18M6 6l12 12" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/>"#),
};

pub const CHECK: Icon = Icon {
    name: "check",
    view: 24.0,
    body: stroke(r#"<path d="M20 6 9 17l-5-5" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const SUN: Icon = Icon {
    name: "sun",
    view: 24.0,
    body: stroke(r#"<circle cx="12" cy="12" r="4" fill="none" stroke="currentColor" stroke-width="2"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#),
};

pub const MOON: Icon = Icon {
    name: "moon",
    view: 24.0,
    body: stroke(r#"<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const CHEVRON_LEFT: Icon = Icon {
    name: "chevron-left",
    view: 24.0,
    body: stroke(r#"<path d="m15 18-6-6 6-6" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const CHEVRON_RIGHT: Icon = Icon {
    name: "chevron-right",
    view: 24.0,
    body: stroke(r#"<path d="m9 18 6-6-6-6" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const ARROW_RIGHT: Icon = Icon {
    name: "arrow-right",
    view: 24.0,
    body: stroke(r#"<path d="M5 12h14M12 5l7 7-7 7" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

// Category icons for Payday items, Defaults, and Spending rows.
pub const HOME: Icon = Icon {
    name: "home",
    view: 24.0,
    body: stroke(r#"<path d="M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const ZAP: Icon = Icon {
    name: "zap",
    view: 24.0,
    body: stroke(r#"<path d="M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const WIFI: Icon = Icon {
    name: "wifi",
    view: 24.0,
    body: stroke(r#"<path d="M12 20h.01M2 8.82a15 15 0 0 1 20 0M5 12.859a10 10 0 0 1 14 0M8.5 16.429a5 5 0 0 1 7 0" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const SMARTPHONE: Icon = Icon {
    name: "smartphone",
    view: 24.0,
    body: stroke(r#"<rect width="14" height="20" x="5" y="2" rx="2" ry="2" fill="none" stroke="currentColor" stroke-width="2"/><path d="M12 18h.01" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#),
};

pub const CREDIT_CARD: Icon = Icon {
    name: "credit-card",
    view: 24.0,
    body: stroke(r#"<rect width="20" height="14" x="2" y="5" rx="2" fill="none" stroke="currentColor" stroke-width="2"/><line x1="2" x2="22" y1="10" y2="10" stroke="currentColor" stroke-width="2"/>"#),
};

pub const PIGGY_BANK: Icon = Icon {
    name: "piggy-bank",
    view: 24.0,
    body: stroke(r#"<path d="M19 5c-1.5 0-2.8 1.4-3 2-3.5-1.5-11-.3-11 5 0 1.8 0 3 2 4.5V20h4v-2h3v2h4v-4c1-.5 1.7-1 2-2h2v-4h-2c0-1-.5-1.5-1-2V5z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M2 9v1c0 1.1.9 2 2 2h1" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><path d="M16 11h.01" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#),
};

pub const UTENSILS: Icon = Icon {
    name: "utensils",
    view: 24.0,
    body: stroke(r#"<path d="M3 2v7c0 1.1.9 2 2 2h4a2 2 0 0 0 2-2V2M7 2v20M21 15V2a5 5 0 0 0-5 5v6c0 1.1.9 2 2 2h3Zm0 0v7" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const CAR: Icon = Icon {
    name: "car",
    view: 24.0,
    body: stroke(r#"<path d="M19 17h2c.6 0 1-.4 1-1v-3c0-.9-.7-1.7-1.5-1.9C18.7 10.6 16 10 16 10s-1.3-1.4-2.2-2.3c-.5-.4-1.1-.7-1.8-.7H5c-.6 0-1.1.4-1.4.9l-1.4 2.9A3.7 3.7 0 0 0 2 12v4c0 .6.4 1 1 1h2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="7" cy="17" r="2" fill="none" stroke="currentColor" stroke-width="2"/><path d="M9 17h6" fill="none" stroke="currentColor" stroke-width="2"/><circle cx="17" cy="17" r="2" fill="none" stroke="currentColor" stroke-width="2"/>"#),
};

pub const SHOPPING_BAG: Icon = Icon {
    name: "shopping-bag",
    view: 24.0,
    body: stroke(r#"<path d="M6 2 3 6v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6l-3-4Z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M3 6h18M16 10a4 4 0 0 1-8 0" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const RECEIPT: Icon = Icon {
    name: "receipt",
    view: 24.0,
    body: stroke(r#"<path d="M4 2v20l2-1 2 1 2-1 2 1 2-1 2 1 2-1 2 1V2l-2 1-2-1-2 1-2-1-2 1-2-1-2 1Z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M16 8h-6a2 2 0 1 0 0 4h4a2 2 0 1 1 0 4H8M12 17.5v-11" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#),
};

pub const TAG: Icon = Icon {
    name: "tag",
    view: 24.0,
    body: stroke(r#"<path d="M12.586 2.586A2 2 0 0 0 11.172 2H4a2 2 0 0 0-2 2v7.172a2 2 0 0 0 .586 1.414l8.704 8.704a2.426 2.426 0 0 0 3.42 0l6.58-6.58a2.426 2.426 0 0 0 0-3.42z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="7.5" cy="7.5" r=".5" fill="currentColor"/>"#),
};

pub const SEARCH: Icon = Icon {
    name: "search",
    view: 24.0,
    body: stroke(r#"<circle cx="11" cy="11" r="8" fill="none" stroke="currentColor" stroke-width="2"/><path d="m21 21-4.3-4.3" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#),
};

pub const EYE: Icon = Icon {
    name: "eye",
    view: 24.0,
    body: stroke(r#"<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0" fill="none" stroke="currentColor" stroke-width="2"/><circle cx="12" cy="12" r="3" fill="none" stroke="currentColor" stroke-width="2"/>"#),
};

pub const EYE_OFF: Icon = Icon {
    name: "eye-off",
    view: 24.0,
    body: stroke(r#"<path d="M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49M14.084 14.158a3 3 0 0 1-4.242-4.242M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143M2 2l20 20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#),
};

pub const REFRESH: Icon = Icon {
    name: "refresh-cw",
    view: 24.0,
    body: stroke(r#"<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8M21 3v5h-5M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16M3 21v-5h5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const TRASH: Icon = Icon {
    name: "trash-2",
    view: 24.0,
    body: stroke(r#"<path d="M3 6h18M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const MONITOR: Icon = Icon {
    name: "monitor",
    view: 24.0,
    body: stroke(r#"<rect width="20" height="14" x="2" y="3" rx="2" fill="none" stroke="currentColor" stroke-width="2"/><line x1="8" x2="16" y1="21" y2="21" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><line x1="12" x2="12" y1="17" y2="21" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#),
};

pub fn render(i: &'static Icon, size: f32, color: Color) -> El {
    rune::icon(i, size).color(color)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LocalBrandEntry {
    label: String,
}

#[derive(Deserialize)]
struct SvgBrandEntry {
    path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrandCatalogFile {
    local_brands: HashMap<String, LocalBrandEntry>,
    aliases: HashMap<String, String>,
    stop_words: Vec<String>,
    svgs: HashMap<String, SvgBrandEntry>,
}

struct BrandCatalog {
    local_brands: HashMap<String, LocalBrandEntry>,
    aliases: HashMap<String, String>,
    stop_words: HashSet<String>,
    svgs: HashMap<String, &'static Icon>,
}

fn catalog() -> &'static BrandCatalog {
    static CAT: OnceLock<BrandCatalog> = OnceLock::new();
    CAT.get_or_init(|| {
        let raw = include_str!("../../backend/assets/brands.json");
        let parsed: BrandCatalogFile =
            serde_json::from_str(raw).expect("embedded brands.json must be valid");
        let stop_words: HashSet<String> = parsed.stop_words.into_iter().collect();
        let mut svgs = HashMap::with_capacity(parsed.svgs.len());
        for (key, entry) in parsed.svgs {
            let name: &'static str = Box::leak(key.clone().into_boxed_str());
            let body: &'static str =
                Box::leak(format!(r#"<path d="{}" fill="currentColor"/>"#, entry.path).into_boxed_str());
            let icon: &'static Icon = Box::leak(Box::new(Icon {
                name,
                view: 24.0,
                body,
            }));
            svgs.insert(key, icon);
        }
        BrandCatalog {
            local_brands: parsed.local_brands,
            aliases: parsed.aliases,
            stop_words,
            svgs,
        }
    })
}

enum ResolvedBadge {
    BrandSvg(&'static Icon),
    Monogram(&'static str),
    Category(&'static Icon),
}

fn resolve_brand_key(raw: &str) -> Option<ResolvedBadge> {
    let cat = catalog();
    let tokens: Vec<String> = raw
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty() && !cat.stop_words.contains(*t))
        .map(ToString::to_string)
        .collect();

    let mut candidates = Vec::new();
    if tokens.len() >= 2 {
        for i in 0..(tokens.len() - 1) {
            candidates.push(format!("{}{}", tokens[i], tokens[i + 1]));
        }
    }
    candidates.extend(tokens);

    for raw_tok in candidates {
        let key = cat.aliases.get(&raw_tok).cloned().unwrap_or(raw_tok);
        if let Some(brand) = cat.local_brands.get(&key) {
            return Some(ResolvedBadge::Monogram(&brand.label));
        }
        if let Some(&icon) = cat.svgs.get(&key) {
            return Some(ResolvedBadge::BrandSvg(icon));
        }
    }
    None
}

fn resolve_category_icon(key: &str) -> Option<&'static Icon> {
    match key {
        "home" | "rent" | "housing" | "hoa" => Some(&HOME),
        "zap" | "electricity" | "electric" | "power" | "utilities" => Some(&ZAP),
        "wifi" | "internet" | "fiber" | "broadband" => Some(&WIFI),
        "smartphone" | "mobile" | "phone" | "telco" => Some(&SMARTPHONE),
        "credit-card" | "card" | "cc" => Some(&CREDIT_CARD),
        "piggy-bank" | "savings" | "emergency" | "investment" => Some(&PIGGY_BANK),
        "utensils" | "food" | "groceries" | "lunch" | "coffee" => Some(&UTENSILS),
        "car" | "transport" | "grab" | "commute" | "fuel" => Some(&CAR),
        "shopping-bag" | "shopping" | "retail" => Some(&SHOPPING_BAG),
        "receipt" | "bill" | "bills" | "loan" => Some(&RECEIPT),
        "tag" | "other" => Some(&TAG),
        _ => None,
    }
}

fn resolve_item_badge(name: &str, subtitle: &str, icon_override: Option<&str>) -> ResolvedBadge {
    if let Some(ov) = icon_override.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(bk) = ov.strip_prefix("brand:") {
            let cat = catalog();
            if let Some(brand) = cat.local_brands.get(bk) {
                return ResolvedBadge::Monogram(&brand.label);
            }
            if let Some(&icon) = cat.svgs.get(bk) {
                return ResolvedBadge::BrandSvg(icon);
            }
        } else if let Some(icon) = resolve_category_icon(ov) {
            return ResolvedBadge::Category(icon);
        }
    }

    if let Some(b) = resolve_brand_key(name).or_else(|| resolve_brand_key(subtitle)) {
        return b;
    }

    let hay = format!("{} {}", name.to_lowercase(), subtitle.to_lowercase());
    if hay.contains("rent") || hay.contains("hoa") || hay.contains("home") || hay.contains("house") {
        ResolvedBadge::Category(&HOME)
    } else if hay.contains("electric") || hay.contains("power") || hay.contains("meralco") {
        ResolvedBadge::Category(&ZAP)
    } else if hay.contains("internet") || hay.contains("fiber") || hay.contains("wifi") {
        ResolvedBadge::Category(&WIFI)
    } else if hay.contains("mobile") || hay.contains("phone") || hay.contains("telco") {
        ResolvedBadge::Category(&SMARTPHONE)
    } else if hay.contains("card") || hay.contains("credit") || hay.contains("installment") {
        ResolvedBadge::Category(&CREDIT_CARD)
    } else if hay.contains("saving") || hay.contains("emergency") || hay.contains("invest") {
        ResolvedBadge::Category(&PIGGY_BANK)
    } else if hay.contains("food") || hay.contains("lunch") || hay.contains("coffee") || hay.contains("grocer") {
        ResolvedBadge::Category(&UTENSILS)
    } else if hay.contains("transport") || hay.contains("grab") || hay.contains("commute") {
        ResolvedBadge::Category(&CAR)
    } else if hay.contains("shop") {
        ResolvedBadge::Category(&SHOPPING_BAG)
    } else {
        ResolvedBadge::Category(&RECEIPT)
    }
}

/// Renders the rounded square icon chip matching web's Payday, Defaults, and Spending rows.
pub fn item_badge(name: &str, subtitle: &str, icon_override: Option<&str>, t: &KinsenaTheme) -> El {
    let chip = col()
        .size(34.0, 34.0)
        .center()
        .radius(10.0)
        .fill(t.subtle)
        .border(1.0, t.line);

    match resolve_item_badge(name, subtitle, icon_override) {
        ResolvedBadge::BrandSvg(icon) => chip.child(render(icon, 17.0, t.ink)),
        ResolvedBadge::Monogram(label) => {
            let short = if label.len() > 5 { &label[..5] } else { label };
            let size = if short.len() >= 4 { 8.5 } else { 10.0 };
            chip.child(
                text(short)
                    .font(rune::tok::TextStyle::new(size, 700.0))
                    .color(t.ink_secondary),
            )
        }
        ResolvedBadge::Category(icon) => chip.child(render(icon, 16.0, t.ink_secondary)),
    }
}

/// Renders a category icon chip for Spending entries and category totals.
pub fn category_badge(category: &str, t: &KinsenaTheme) -> El {
    let icon = resolve_category_icon(&category.to_lowercase()).unwrap_or(&TAG);
    col()
        .size(32.0, 32.0)
        .center()
        .radius(10.0)
        .fill(t.subtle)
        .border(1.0, t.line)
        .child(render(icon, 15.0, t.ink_secondary))
}
